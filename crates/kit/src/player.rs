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
    /// Empty for a mono file: the right channel is the left one (kept once, not twice).
    r: Vec<f32>,
    /// Copies read at other speeds (playback ratio bits -> the copy), each made once on first use.
    at_ratio: std::sync::Mutex<Vec<(u64, Arc<std::sync::OnceLock<Arc<Resampled>>>)>>,
}

/// A sample read at a fixed speed: frame `i` is the sample at position `i * ratio`.
struct Resampled {
    l: Vec<f32>,
    /// Empty when the sample is mono.
    r: Vec<f32>,
}

impl Resampled {
    fn rr(&self) -> &[f32] {
        if self.r.is_empty() { &self.l } else { &self.r }
    }
}

impl Sample {
    fn new(rate: u32, l: Vec<f32>, r: Vec<f32>) -> Sample {
        Sample { rate, l, r, at_ratio: Default::default() }
    }

    /// The right channel (the left one for a mono file).
    fn rr(&self) -> &[f32] {
        if self.r.is_empty() { &self.l } else { &self.r }
    }

    /// The sample read at `ratio` with Hermite interpolation, `len / ratio` frames, made once
    /// and kept with the sample (a ratio of 1 is a plain copy). Threads asking for the same
    /// copy at once wait for the first one instead of making it again.
    fn resampled(&self, ratio: f64) -> Arc<Resampled> {
        let key = ratio.to_bits();
        let cell = {
            let mut g = self.at_ratio.lock().unwrap();
            match g.iter().find(|(k, _)| *k == key) {
                Some((_, c)) => c.clone(),
                None => {
                    let c: Arc<std::sync::OnceLock<Arc<Resampled>>> = Default::default();
                    g.push((key, c.clone()));
                    c
                }
            }
        };
        cell.get_or_init(|| {
            let n = ((self.l.len() as f64) / ratio) as usize;
            Arc::new(if (ratio - 1.0).abs() < 1e-9 {
                Resampled { l: self.l[..n.min(self.l.len())].to_vec(), r: self.r[..n.min(self.r.len())].to_vec() }
            } else {
                Resampled { l: (0..n).map(|i| hermite(&self.l, i as f64 * ratio)).collect(), r: if self.r.is_empty() { Vec::new() } else { (0..n).map(|i| hermite(&self.r, i as f64 * ratio)).collect() } }
            })
        })
        .clone()
    }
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

static LEAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Keeps a quarter of the decoded samples between renders, for a process that renders a few
/// times and ends (see `song::track_render::lean`). A render still holds every sample it plays.
pub fn lean() {
    LEAN.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn shared_cap() -> usize {
    if LEAN.load(std::sync::atomic::Ordering::Relaxed) { SHARED_CAP_BYTES / 4 } else { SHARED_CAP_BYTES }
}

type SampleCell = Arc<std::sync::OnceLock<std::result::Result<Arc<Sample>, String>>>;

/// A decoded sample, shared by every render in this process (decoding is most of the cost of
/// a short render). Keyed by path; bounded by `SHARED_CAP_BYTES`. Each file is decoded once:
/// threads that need it at the same moment wait for the first one, and other files are
/// decoded on other threads meanwhile.
fn shared_sample(path: &Path) -> Result<Arc<Sample>> {
    use std::sync::{Mutex, OnceLock};
    type Shared = (HashMap<PathBuf, (SampleCell, u64)>, usize, u64);
    static SHARED: OnceLock<Mutex<Shared>> = OnceLock::new();
    let shared = SHARED.get_or_init(Default::default);
    let cell = {
        let mut g = shared.lock().unwrap();
        let (map, _, tick) = &mut *g;
        *tick += 1;
        let t = *tick;
        let e = map.entry(path.to_path_buf()).or_insert_with(|| (Default::default(), t));
        e.1 = t;
        e.0.clone()
    };
    let mut fresh = false;
    let got = cell
        .get_or_init(|| {
            fresh = true;
            load_flac(path).map(Arc::new).map_err(|e| format!("{e:#}"))
        })
        .clone();
    let s = match got {
        Ok(s) => s,
        Err(e) => {
            // Not kept, so that a file put right is read again.
            shared.lock().unwrap().0.remove(path);
            anyhow::bail!("{e}");
        }
    };
    if fresh {
        // Counted twice: a sample is usually also kept at the output rate (`Sample::resampled`).
        let mut g = shared.lock().unwrap();
        let (map, total, _) = &mut *g;
        *total += (s.l.len() + s.r.len()) * 8;
        while *total > shared_cap() && map.len() > 1 {
            let oldest = map.iter().filter(|(_, (c, _))| c.get().is_some()).min_by_key(|(_, (_, t))| *t).map(|(k, _)| k.clone());
            let Some(oldest) = oldest else { break };
            if let Some((c, _)) = map.remove(&oldest) {
                if let Some(Ok(o)) = c.get() {
                    *total = total.saturating_sub((o.l.len() + o.r.len()) * 8);
                }
            }
        }
    }
    Ok(s)
}

fn load_flac(path: &Path) -> Result<Sample> {
    let mut reader = claxon::FlacReader::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let info = reader.streaminfo();
    let ch = info.channels as usize;
    let scale = 1.0 / (1u64 << (info.bits_per_sample - 1)) as f32;
    let n = info.samples.unwrap_or(0) as usize;
    let mut l = Vec::with_capacity(n);
    let mut r = Vec::with_capacity(if ch > 1 { n } else { 0 });
    // Block by block (much faster than sample by sample); the same values.
    let mut blocks = reader.blocks();
    let mut buf = Vec::new();
    while let Some(block) = blocks.read_next_or_eof(buf).with_context(|| format!("cannot decode {}", path.display()))? {
        l.extend(block.channel(0).iter().map(|&v| v as f32 * scale));
        if ch > 1 {
            r.extend(block.channel(1).iter().map(|&v| v as f32 * scale));
        }
        buf = block.into_buffer();
    }
    // A mono file keeps one channel; `Sample::rr` reads it for the right side too.
    Ok(Sample::new(info.sample_rate, l, r))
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
                    (v.sample.l[i], v.sample.rr()[i])
                } else {
                    let pos = i as f64 * v.ratio;
                    let i0 = pos as usize;
                    if i0 + 1 >= src_len {
                        break;
                    }
                    let t = (pos - i0 as f64) as f32;
                    (
                        v.sample.l[i0] + (v.sample.l[i0 + 1] - v.sample.l[i0]) * t,
                        { let r = v.sample.rr(); r[i0] + (r[i0 + 1] - r[i0]) * t },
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
        self.straight(hits, total_s, out_rate, seed, true)
    }

    /// Like `render_straight`, but each stem ends where its last sound ends (at most `total_s`;
    /// empty when the bus is silent). The same samples; much less memory to fill and add up
    /// when `total_s` leaves room for a long ring that most hits do not have.
    pub fn render_straight_short(&self, hits: &[TimedHit], total_s: f64, out_rate: u32, seed: u64) -> Result<BTreeMap<String, Stem>> {
        self.straight(hits, total_s, out_rate, seed, false)
    }

    fn straight(&self, hits: &[TimedHit], total_s: f64, out_rate: u32, seed: u64, pad: bool) -> Result<BTreeMap<String, Stem>> {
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

        // How many frames each voice plays: to the end of the sample or of the render, and when
        // it is cut, to the end of its fade (the sample at its playing speed is made once per
        // process: the same Hermite values at the same positions, so the sound is identical).
        let plays: Vec<(Arc<Resampled>, usize, usize)> = voices
            .iter()
            .map(|v| {
                let rs = v.sample.resampled(v.ratio);
                let out_len = (((v.sample.l.len() as f64) / v.ratio) as usize).min(len.saturating_sub(v.start)).min(rs.l.len()).min(rs.rr().len());
                // Played in full up to the cut, then faded out.
                let full = match v.cut {
                    Some((at, _)) => at.saturating_sub(v.start).min(out_len),
                    None => out_len,
                };
                let heard = match v.cut {
                    Some((_, fade)) => (full + fade).min(out_len),
                    None => out_len,
                };
                (rs, full, heard)
            })
            .collect();
        let mut stems: BTreeMap<String, Stem> = BTreeMap::new();
        for b in self.buses() {
            let n = if pad { len } else { voices.iter().zip(&plays).filter(|(v, _)| self.mics[v.mic].bus == b).map(|(v, p)| v.start + p.2).max().unwrap_or(0) };
            stems.insert(b, Stem { l: vec![0.0; n], r: vec![0.0; n] });
        }
        for (v, (rs, full, heard)) in voices.iter().zip(&plays) {
            let stem = stems.get_mut(&self.mics[v.mic].bus).unwrap();
            #[cfg(test)]
            if tests::REFERENCE.with(|r| r.get()) {
                let out_len = (((v.sample.l.len() as f64) / v.ratio) as usize).min(len.saturating_sub(v.start));
                tests::mix_reference(v, out_len, &mut stem.l, &mut stem.r);
                continue;
            }
            let (full, out_len) = (*full, *heard);
            let fade = v.cut.map(|c| c.1).unwrap_or(0);
            let (dl, dr) = (&mut stem.l[v.start..v.start + out_len], &mut stem.r[v.start..v.start + out_len]);
            let (gl, gr) = (v.gain_l, v.gain_r);
            dl[..full].iter_mut().zip(&rs.l[..full]).for_each(|(o, s)| *o += s * gl);
            dr[..full].iter_mut().zip(&rs.rr()[..full]).for_each(|(o, s)| *o += s * gr);
            if v.cut.is_some() {
                for i in full..out_len {
                    let g = 1.0 - (i - full) as f32 / fade as f32;
                    dl[i] += rs.l[i] * gl * g;
                    dr[i] += rs.rr()[i] * gr * g;
                }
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        /// Makes `render_straight` mix with the old per-frame loop, to compare against.
        pub(crate) static REFERENCE: Cell<bool> = const { Cell::new(false) };
    }

    /// How `render_straight` mixed a voice before samples were kept at the output rate.
    pub(super) fn mix_reference(v: &Voice, out_len: usize, l: &mut [f32], r: &mut [f32]) {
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
                (v.sample.l[i], v.sample.rr()[i])
            } else {
                let pos = i as f64 * v.ratio;
                (hermite(&v.sample.l, pos), hermite(v.sample.rr(), pos))
            };
            let o = v.start + i;
            l[o] += sl * v.gain_l * g;
            r[o] += sr * v.gain_r * g;
        }
    }

    /// Decoding block by block gives the same samples as reading them one by one.
    #[test]
    fn block_decode_matches_sample_decode() {
        let Some(kit) = kit() else {
            eprintln!("no drum kit here; skipped");
            return;
        };
        let paths: Vec<&PathBuf> = kit.mics.iter().flat_map(|m| m.sfz.regions.iter().filter_map(|r| r.sample.as_ref()).step_by(97)).take(12).collect();
        assert!(paths.len() >= 6);
        for p in paths {
            let a = load_flac(p).unwrap();
            let mut reader = claxon::FlacReader::open(p).unwrap();
            let info = reader.streaminfo();
            let ch = info.channels as usize;
            let scale = 1.0 / (1u64 << (info.bits_per_sample - 1)) as f32;
            let (mut l, mut r) = (Vec::new(), Vec::new());
            for (i, s) in reader.samples().enumerate() {
                let v = s.unwrap() as f32 * scale;
                match i % ch {
                    0 => l.push(v),
                    1 => r.push(v),
                    _ => {}
                }
            }
            if ch == 1 {
                r = l.clone();
            }
            assert!(a.l == l && a.rr() == &r[..], "{} decodes differently", p.display());
            assert!(ch > 1 || a.r.is_empty(), "a mono file keeps one channel");
            assert_eq!(a.rate, info.sample_rate);
        }
    }

    fn kit() -> Option<Kit> {
        let data = std::env::var_os("SJ_DATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap()).join("Library/Application Support/superjam"));
        Kit::naked_drums(&data.join("kits/naked-drums/Wilkinson Audio/Naked Drums")).ok()
    }

    /// The faster mix (samples kept at the output rate, no per-frame branches) gives the same
    /// samples as the old loop, bit for bit, including choked hi-hats and a cut-off tail.
    #[test]
    fn straight_render_matches_the_reference_mix() {
        let Some(kit) = kit() else {
            eprintln!("no drum kit here; skipped");
            return;
        };
        let mut hits = Vec::new();
        for k in 0..32 {
            let t = k as f64 * 0.125;
            hits.push(TimedHit { time_s: t, key: [36, 38, 42, 46, 44, 51, 49, 45][k % 8], vel: (40 + k * 3) as u8 });
            if k % 4 == 0 {
                // Open hat choked by a closed one a moment later.
                hits.push(TimedHit { time_s: t + 0.05, key: 46, vel: 100 });
                hits.push(TimedHit { time_s: t + 0.09, key: 42, vel: 90 });
            }
        }
        for rate in [48_000u32, 44_100] {
            let a = kit.render_straight(&hits, 6.0, rate, 7).unwrap();
            REFERENCE.with(|r| r.set(true));
            let b = kit.render_straight(&hits, 6.0, rate, 7).unwrap();
            REFERENCE.with(|r| r.set(false));
            assert_eq!(a.len(), b.len());
            let mut loud = 0.0f32;
            for (bus, s) in &a {
                let t = &b[bus];
                assert_eq!(s.l.len(), t.l.len());
                assert!(s.l == t.l && s.r == t.r, "{bus} at {rate} differs");
                loud = loud.max(s.l.iter().fold(0.0, |m, v| m.max(v.abs())));
            }
            assert!(loud > 0.01, "the kit made no sound");
            // The short render is the same sound, ending where it falls silent.
            let c = kit.render_straight_short(&hits, 6.0, rate, 7).unwrap();
            for (bus, s) in &a {
                let t = &c[bus];
                assert!(t.l.len() <= s.l.len() && t.l.len() == t.r.len());
                assert!(s.l[..t.l.len()] == t.l[..] && s.r[..t.r.len()] == t.r[..], "{bus} short differs");
                assert!(s.l[t.l.len()..].iter().chain(&s.r[t.r.len()..]).all(|v| *v == 0.0), "{bus} short cut off sound");
            }
            assert!(c.values().any(|t| t.l.len() < a.values().next().unwrap().l.len()), "nothing was shorter");
        }
    }
}
