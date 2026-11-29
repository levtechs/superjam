//! Plays hits through a multi-microphone kit into one stem per bus.
//!
//! All microphones of one hit come from the same recorded strike (same
//! round-robin number, same loudness layer), because the microphones were
//! recorded together and only stay in phase that way.

use crate::sfz::Sfz;
use anyhow::{Context, Result};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    /// Position in beats from the start of the loop. May be slightly negative
    /// (a drummer rushing beat one); it then wraps to the end of the loop.
    pub beat: f64,
    pub key: u8,
    pub vel: u8,
}

#[derive(Clone, Default)]
pub struct Stem {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

struct Sample {
    rate: u32,
    l: Vec<f32>,
    r: Vec<f32>,
}

pub struct Mic {
    pub bus: String,
    pub name: String,
    pub sfz: Sfz,
}

pub struct Kit {
    pub mics: Vec<Mic>,
    pub rate: u32,
}

struct Voice {
    mic: usize,
    sample: Arc<Sample>,
    start: usize,
    gain_l: f32,
    gain_r: f32,
    ratio: f64,
    off_by: i64,
    /// (frame at which it is cut, fade length in frames)
    cut: Option<(usize, usize)>,
}

/// Most decoded samples kept between renders, in bytes; past it the oldest decoded go first.
const SHARED_CAP_BYTES: usize = 1 << 30;

/// A decoded sample, shared by every render in this process (decoding is most of the cost of
/// a short render). Keyed by path; bounded by `SHARED_CAP_BYTES`.
fn shared_sample(path: &Path) -> Result<Arc<Sample>> {
    use std::sync::{Mutex, OnceLock};
    type Shared = (HashMap<PathBuf, (Arc<Sample>, u64)>, usize, u64);
    static SHARED: OnceLock<Mutex<Shared>> = OnceLock::new();
    let shared = SHARED.get_or_init(Default::default);
    if let Some((s, _)) = shared.lock().unwrap().0.get(path) {
        return Ok(s.clone());
    }
    // Decoded outside the lock, so that renders on other threads are not held up.
    let s = Arc::new(load_flac(path)?);
    let bytes = (s.l.len() + s.r.len()) * 4;
    let mut g = shared.lock().unwrap();
    let (map, total, tick) = &mut *g;
    if let Some((old, _)) = map.get(path) {
        return Ok(old.clone());
    }
    *tick += 1;
    map.insert(path.to_path_buf(), (s.clone(), *tick));
    *total += bytes;
    while *total > SHARED_CAP_BYTES && map.len() > 1 {
        let oldest = map.iter().min_by_key(|(_, (_, t))| *t).map(|(k, _)| k.clone()).unwrap();
        if let Some((o, _)) = map.remove(&oldest) {
            *total -= (o.l.len() + o.r.len()) * 4;
        }
    }
    Ok(s)
}

fn load_flac(path: &Path) -> Result<Sample> {
    let mut reader = claxon::FlacReader::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let info = reader.streaminfo();
    let ch = info.channels as usize;
    let scale = 1.0 / (1u64 << (info.bits_per_sample - 1)) as f32;
    let mut l = Vec::with_capacity(info.samples.unwrap_or(0) as usize);
    let mut r = Vec::new();
    let mut i = 0usize;
    for s in reader.samples() {
        let v = s? as f32 * scale;
        match i % ch {
            0 => l.push(v),
            1 => r.push(v),
            _ => {}
        }
        i += 1;
    }
    if ch == 1 {
        r = l.clone();
    }
    Ok(Sample { rate: info.sample_rate, l, r })
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

impl Kit {
    /// The Naked Drums kit, one bus per kind of microphone.
    pub fn naked_drums(root: &Path) -> Result<Self> {
        let files = [
            ("kick", "Kick In"),
            ("kick", "Kick Sub"),
            ("snare", "Snare Tops"),
            ("snare", "Snare Bottom"),
            ("hats", "Hats"),
            ("toms", "Tom 1"),
            ("toms", "Tom 2"),
            ("toms", "Tom 3"),
            ("toms", "Tom 4"),
            ("toms", "Tom 5"),
            ("overheads", "Ride"),
            ("overheads", "Overheads"),
            ("room", "Close Room"),
        ];
        let mut mics = Vec::new();
        for (bus, name) in files {
            let path = root.join("Multi").join(format!("{name}.sfz"));
            let sfz = Sfz::load(&path).with_context(|| format!("cannot read {}", path.display()))?;
            mics.push(Mic { bus: bus.to_string(), name: name.to_string(), sfz });
        }
        Ok(Self { mics, rate: 44100 })
    }

    pub fn buses(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for m in &self.mics {
            if !v.contains(&m.bus) {
                v.push(m.bus.clone());
            }
        }
        v
    }

    /// Renders a seamless loop of `beats` beats at the kit's own sample rate.
    /// Tails that run past the end wrap round to the start.
    pub fn render_loop(&self, hits: &[Hit], bpm: f64, beats: f64, seed: u64) -> Result<BTreeMap<String, Stem>> {
        let rate = self.rate as f64;
        let len = (beats * 60.0 / bpm * rate).round() as usize;
        let mut hits: Vec<Hit> = hits.to_vec();
        for h in &mut hits {
            h.beat = h.beat.rem_euclid(beats);
        }
        hits.sort_by(|a, b| a.beat.partial_cmp(&b.beat).unwrap());

        let mut rng = Rng(seed | 1);
        let mut recent: HashMap<u8, VecDeque<u32>> = HashMap::new();
        let mut cache: HashMap<PathBuf, Arc<Sample>> = HashMap::new();
        let mut voices: Vec<Voice> = Vec::new();

        for h in &hits {
            let start = ((h.beat * 60.0 / bpm) * rate).round() as usize % len.max(1);
            // Round-robin choices that exist for this key and loudness.
            let mut seqs: Vec<u32> = Vec::new();
            for m in &self.mics {
                for reg in &m.sfz.regions {
                    if reg.sample.is_some() && reg.lokey <= h.key && h.key <= reg.hikey && reg.lovel <= h.vel && h.vel <= reg.hivel {
                        if !seqs.contains(&reg.seq_position) {
                            seqs.push(reg.seq_position);
                        }
                    }
                }
                if !seqs.is_empty() {
                    break;
                }
            }
            if seqs.is_empty() {
                continue;
            }
            seqs.sort();
            // Not the same strike as any of the last few on this drum.
            let hist = recent.entry(h.key).or_default();
            let fresh: Vec<u32> = seqs.iter().copied().filter(|s| !hist.contains(s)).collect();
            let pool = if fresh.is_empty() { &seqs } else { &fresh };
            let seq = pool[(rng.next() % pool.len() as u64) as usize];
            hist.push_back(seq);
            while hist.len() > (seqs.len() / 2).clamp(1, 4) {
                hist.pop_front();
            }

            for (mi, m) in self.mics.iter().enumerate() {
                let mut groups: Vec<i64> = Vec::new();
                let mut new_voices: Vec<Voice> = Vec::new();
                for reg in &m.sfz.regions {
                    if !(reg.lokey <= h.key && h.key <= reg.hikey && reg.lovel <= h.vel && h.vel <= reg.hivel) {
                        continue;
                    }
                    let Some(path) = &reg.sample else {
                        // Silent region: exists only to cut other groups.
                        if reg.group != 0 {
                            groups.push(reg.group);
                        }
                        continue;
                    };
                    if reg.seq_length > 1 && reg.seq_position != seq.min(reg.seq_length) {
                        continue;
                    }
                    if reg.group != 0 {
                        groups.push(reg.group);
                    }
                    let sample = match cache.get(path) {
                        Some(s) => s.clone(),
                        None => {
                            let s = shared_sample(path)?;
                            cache.insert(path.clone(), s.clone());
                            s
                        }
                    };
                    let v = h.vel as f32 / 127.0;
                    let vel_gain = 1.0 - reg.veltrack + reg.veltrack * v * v;
                    let g = 10f32.powf(reg.volume_db / 20.0) * vel_gain;
                    let p = (reg.pan / 100.0).clamp(-1.0, 1.0);
                    let ratio = 2f64.powf(reg.tune_cents as f64 / 1200.0) * sample.rate as f64 / rate;
                    new_voices.push(Voice {
                        mic: mi,
                        sample,
                        start,
                        gain_l: g * (1.0 - p.max(0.0)),
                        gain_r: g * (1.0 + p.min(0.0)),
                        ratio,
                        off_by: reg.off_by,
                        cut: None,
                    });
                }
                if !groups.is_empty() {
                    for v in voices.iter_mut() {
                        if v.mic == mi && v.cut.is_none() && v.off_by != 0 && groups.contains(&v.off_by) && v.start < start {
                            let fade = self.mics[mi]
                                .sfz
                                .regions
                                .iter()
                                .find(|r| r.off_by == v.off_by)
                                .map(|r| r.off_time)
                                .unwrap_or(0.006);
                            v.cut = Some((start, (fade as f64 * rate) as usize + 1));
                        }
                    }
                }
                voices.extend(new_voices);
            }
        }

        let mut stems: BTreeMap<String, Stem> = BTreeMap::new();
        for b in self.buses() {
            stems.insert(b, Stem { l: vec![0.0; len], r: vec![0.0; len] });
        }
        for v in &voices {
            let stem = stems.get_mut(&self.mics[v.mic].bus).unwrap();
            let src_len = v.sample.l.len();
            let out_len = ((src_len as f64) / v.ratio) as usize;
            let exact = (v.ratio - 1.0).abs() < 1e-9;
            for i in 0..out_len {
                let mut g = 1.0f32;
                if let Some((at, fade)) = v.cut {
                    let abs = v.start + i;
                    if abs >= at {
                        let k = abs - at;
                        if k >= fade {
                            break;
                        }
                        g = 1.0 - k as f32 / fade as f32;
                    }
                }
                let (sl, sr) = if exact {
                    (v.sample.l[i], v.sample.r[i])
                } else {
                    let pos = i as f64 * v.ratio;
                    let i0 = pos as usize;
                    if i0 + 1 >= src_len {
                        break;
                    }
                    let t = (pos - i0 as f64) as f32;
                    (
                        v.sample.l[i0] + (v.sample.l[i0 + 1] - v.sample.l[i0]) * t,
                        v.sample.r[i0] + (v.sample.r[i0 + 1] - v.sample.r[i0]) * t,
                    )
                };
                let o = (v.start + i) % len;
                stem.l[o] += sl * v.gain_l * g;
                stem.r[o] += sr * v.gain_r * g;
            }
        }
        Ok(stems)
    }
}

/// A hit placed in seconds from the start of a straight (non-looping) render.
#[derive(Clone, Copy, Debug)]
pub struct TimedHit {
    pub time_s: f64,
    pub key: u8,
    pub vel: u8,
}

/// Four-point Hermite interpolation of `x` at `pos` (0 outside the buffer).
#[inline]
pub fn hermite(x: &[f32], pos: f64) -> f32 {
    let i = pos.floor() as isize;
    let t = (pos - i as f64) as f32;
    let at = |k: isize| -> f32 { if k < 0 || k as usize >= x.len() { 0.0 } else { x[k as usize] } };
    let (y0, y1, y2, y3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + y1
}

impl Kit {
    /// Renders hits straight through, without wrapping, at any output rate:
    /// one stem per bus, `total_s` seconds long. Tails that run past the end
    /// are cut. Same strike choice, choke groups and microphone phase rules
    /// as `render_loop`; the samples are resampled with Hermite interpolation.
    pub fn render_straight(&self, hits: &[TimedHit], total_s: f64, out_rate: u32, seed: u64) -> Result<BTreeMap<String, Stem>> {
        let rate = out_rate as f64;
        let len = (total_s * rate).round().max(0.0) as usize;
        let mut hits: Vec<TimedHit> = hits.iter().copied().filter(|h| h.time_s.is_finite()).collect();
        hits.sort_by(|a, b| a.time_s.partial_cmp(&b.time_s).unwrap());

        let mut rng = Rng(seed | 1);
        let mut recent: HashMap<u8, VecDeque<u32>> = HashMap::new();
        let mut cache: HashMap<PathBuf, Arc<Sample>> = HashMap::new();
        let mut voices: Vec<Voice> = Vec::new();

        for h in &hits {
            let start = (h.time_s.max(0.0) * rate).round() as usize;
            if start >= len {
                continue;
            }
            let mut seqs: Vec<u32> = Vec::new();
            for m in &self.mics {
                for reg in &m.sfz.regions {
                    if reg.sample.is_some() && reg.lokey <= h.key && h.key <= reg.hikey && reg.lovel <= h.vel && h.vel <= reg.hivel && !seqs.contains(&reg.seq_position) {
                        seqs.push(reg.seq_position);
                    }
                }
                if !seqs.is_empty() {
                    break;
                }
            }
            if seqs.is_empty() {
                continue;
            }
            seqs.sort();
            let hist = recent.entry(h.key).or_default();
            let fresh: Vec<u32> = seqs.iter().copied().filter(|s| !hist.contains(s)).collect();
            let pool = if fresh.is_empty() { &seqs } else { &fresh };
            let seq = pool[(rng.next() % pool.len() as u64) as usize];
            hist.push_back(seq);
            while hist.len() > (seqs.len() / 2).clamp(1, 4) {
                hist.pop_front();
            }
            for (mi, m) in self.mics.iter().enumerate() {
                let mut groups: Vec<i64> = Vec::new();
                let mut new_voices: Vec<Voice> = Vec::new();
                for reg in &m.sfz.regions {
                    if !(reg.lokey <= h.key && h.key <= reg.hikey && reg.lovel <= h.vel && h.vel <= reg.hivel) {
                        continue;
                    }
                    let Some(path) = &reg.sample else {
                        if reg.group != 0 {
                            groups.push(reg.group);
                        }
                        continue;
                    };
                    if reg.seq_length > 1 && reg.seq_position != seq.min(reg.seq_length) {
                        continue;
                    }
                    if reg.group != 0 {
                        groups.push(reg.group);
                    }
                    let sample = match cache.get(path) {
                        Some(s) => s.clone(),
                        None => {
                            let s = shared_sample(path)?;
                            cache.insert(path.clone(), s.clone());
                            s
                        }
                    };
                    let v = h.vel as f32 / 127.0;
                    let vel_gain = 1.0 - reg.veltrack + reg.veltrack * v * v;
                    let g = 10f32.powf(reg.volume_db / 20.0) * vel_gain;
                    let p = (reg.pan / 100.0).clamp(-1.0, 1.0);
                    let ratio = 2f64.powf(reg.tune_cents as f64 / 1200.0) * sample.rate as f64 / rate;
                    new_voices.push(Voice { mic: mi, sample, start, gain_l: g * (1.0 - p.max(0.0)), gain_r: g * (1.0 + p.min(0.0)), ratio, off_by: reg.off_by, cut: None });
                }
                if !groups.is_empty() {
                    for v in voices.iter_mut() {
                        if v.mic == mi && v.cut.is_none() && v.off_by != 0 && groups.contains(&v.off_by) && v.start < start {
                            let fade = self.mics[mi].sfz.regions.iter().find(|r| r.off_by == v.off_by).map(|r| r.off_time).unwrap_or(0.006);
                            v.cut = Some((start, (fade as f64 * rate) as usize + 1));
                        }
                    }
                }
                voices.extend(new_voices);
            }
        }

        let mut stems: BTreeMap<String, Stem> = BTreeMap::new();
        for b in self.buses() {
            stems.insert(b, Stem { l: vec![0.0; len], r: vec![0.0; len] });
        }
        for v in &voices {
            let stem = stems.get_mut(&self.mics[v.mic].bus).unwrap();
            let src_len = v.sample.l.len();
            let out_len = (((src_len as f64) / v.ratio) as usize).min(len.saturating_sub(v.start));
            let exact = (v.ratio - 1.0).abs() < 1e-9;
            for i in 0..out_len {
                let mut g = 1.0f32;
                if let Some((at, fade)) = v.cut {
                    let abs = v.start + i;
                    if abs >= at {
                        let k = abs - at;
                        if k >= fade {
                            break;
                        }
                        g = 1.0 - k as f32 / fade as f32;
                    }
                }
                let (sl, sr) = if exact {
                    (v.sample.l[i], v.sample.r[i])
                } else {
                    let pos = i as f64 * v.ratio;
                    (hermite(&v.sample.l, pos), hermite(&v.sample.r, pos))
                };
                let o = v.start + i;
                stem.l[o] += sl * v.gain_l * g;
                stem.r[o] += sr * v.gain_r * g;
            }
        }
        Ok(stems)
    }
}

/// Resamples a loop to exactly `out_len` frames, treating it as circular so
/// the result still loops without a seam. Windowed-sinc, 24 taps a side.
pub fn resample_loop(input: &[f32], out_len: usize) -> Vec<f32> {
    let n = input.len();
    if n == 0 || out_len == 0 {
        return vec![0.0; out_len];
    }
    if n == out_len {
        return input.to_vec();
    }
    const HALF: i64 = 24;
    let step = n as f64 / out_len as f64;
    // When going down in rate, lower the cutoff to avoid aliasing.
    let cutoff = (1.0 / step).min(1.0);
    let mut out = vec![0.0f32; out_len];
    for (o, y) in out.iter_mut().enumerate() {
        let pos = o as f64 * step;
        let base = pos.floor() as i64;
        let frac = pos - base as f64;
        let mut acc = 0.0f64;
        for k in (-HALF + 1)..=HALF {
            let x = (k as f64 - frac) * cutoff;
            let w = {
                let t = (k as f64 - frac) / HALF as f64;
                if t.abs() >= 1.0 { 0.0 } else { 0.5 + 0.5 * (std::f64::consts::PI * t).cos() }
            };
            let s = if x.abs() < 1e-9 { 1.0 } else { (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x) };
            let idx = (base + k).rem_euclid(n as i64) as usize;
            acc += input[idx] as f64 * s * w * cutoff;
        }
        *y = acc as f32;
    }
    out
}
