//! Electric bass: the sampled Growlybass through the kit's SFZ reader, and a
//! synth bass for when the samples are missing.

use crate::util::{Biquad, Rng, Svf, humanize, mono_ends, stem};
use crate::{Instrument, Note, midi_hz};
use anyhow::{Context, Result, bail};
use kit::{Region, Sfz, hermite};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The samples are mapped one octave above the sounding pitch (a bass is
/// written an octave up); notes come in at sounding pitch.
const WRITTEN_UP: u8 = 12;

struct Sample {
    rate: u32,
    x: Vec<f32>,
    /// Correction (cents) for a sample recorded out of tune.
    fix_cents: f64,
}

/// Samples whose fundamental, measured over 0.1-1.0 s, is more than 10 cents
/// off: the open E string (all layers) and the hardest-hit D flat. The open
/// string goes sharper the harder it is hit. Values are the measured offset.
const OUT_OF_TUNE: &[(&str, f64)] = &[
    ("e2_f_rr1", 18.0), ("e2_f_rr2", 18.0), ("e2_f_rr3", 19.0), ("e2_f_rr4", 19.0),
    ("e2_ff_rr1", 37.0), ("e2_ff_rr2", 45.0), ("e2_ff_rr3", 44.0), ("e2_ff_rr4", 35.0),
    ("e2_p_rr1", 19.0), ("e2_p_rr2", 18.0), ("e2_p_rr3", 15.0), ("e2_p_rr4", 15.0),
    ("e2_pp_rr1", 12.0), ("e2_pp_rr2", 13.0), ("e2_pp_rr3", 13.0), ("e2_pp_rr4", 13.0),
    ("db2_ff_rr1", 15.0), ("db2_ff_rr2", 20.0), ("db2_ff_rr3", 30.0), ("db2_ff_rr4", 25.0),
];

fn fix_cents(path: &Path) -> f64 {
    let p = path.to_string_lossy().replace('\\', "/");
    let mut parts = p.rsplit('/');
    let file = parts.next().unwrap_or("");
    if parts.next() != Some("sustain") {
        return 0.0;
    }
    let stem = file.strip_suffix(".wav").unwrap_or(file);
    OUT_OF_TUNE.iter().find(|(n, _)| *n == stem).map_or(0.0, |(_, c)| -c)
}

pub struct Sampled {
    sfz: Sfz,
    cache: Mutex<HashMap<PathBuf, Arc<Sample>>>,
}

fn load_wav(path: &Path) -> Result<Sample> {
    let mut r = hound::WavReader::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let spec = r.spec();
    let ch = spec.channels.max(1) as usize;
    let raw: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<std::result::Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>().map(|s| s.map(|v| v as f32 * scale)).collect::<std::result::Result<_, _>>()?
        }
    };
    let x = raw.chunks(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect();
    Ok(Sample { rate: spec.sample_rate, x, fix_cents: fix_cents(path) })
}

impl Sampled {
    /// Opens the Growlybass folder (the "dirty" mapping: sustained notes in four
    /// loudness layers and four round robins, plus finger-release noises).
    pub fn open(dir: &Path) -> Result<Self> {
        let path = dir.join("growlybass_dirty.sfz");
        if !path.exists() {
            bail!("no Growlybass at {}", dir.display());
        }
        let sfz = Sfz::load(&path)?;
        if sfz.regions.is_empty() {
            bail!("{} has no regions", path.display());
        }
        // Check that one sample can be read.
        let first = sfz.regions.iter().find_map(|r| r.sample.clone()).context("no samples")?;
        load_wav(&first)?;
        Ok(Sampled { sfz, cache: Mutex::new(HashMap::new()) })
    }

    fn sample(&self, p: &Path) -> Option<Arc<Sample>> {
        let mut c = self.cache.lock().unwrap();
        if let Some(s) = c.get(p) {
            return Some(s.clone());
        }
        let s = Arc::new(load_wav(p).ok()?);
        c.insert(p.to_path_buf(), s.clone());
        Some(s)
    }

    /// Regions for a written key and velocity, grouped by random range (one
    /// group = one round robin), in a stable order.
    fn choices<'a>(regions: &'a [Region], key: u8, vel: u8) -> Vec<&'a Region> {
        let mut v: Vec<&Region> = regions
            .iter()
            .filter(|r| r.sample.is_some() && r.lokey <= key && key <= r.hikey && r.lovel <= vel && vel <= r.hivel)
            .collect();
        v.sort_by(|a, b| a.lorand.partial_cmp(&b.lorand).unwrap());
        v
    }
}

/// Renders one sampled voice into a mono buffer.
#[allow(clippy::too_many_arguments)]
fn play(out: &mut [f32], s: &Sample, reg: &Region, key: u8, start: usize, hold: usize, release_s: f32, gain: f32, rate: f32) {
    let center = reg.pitch_keycenter.unwrap_or(key) as f64;
    let ratio = 2f64.powf((key as f64 - center) / 12.0 + (reg.tune_cents as f64 + s.fix_cents) / 1200.0) * s.rate as f64 / rate as f64;
    let rel = (release_s * rate).max(1.0) as usize;
    let fade_in = (0.0006 * rate) as usize + 1;
    let k = 6.9 / rel as f32;
    let n = out.len();
    let src_len = s.x.len() as f64;
    for i in 0..hold + rel {
        let o = start + i;
        if o >= n {
            break;
        }
        let pos = i as f64 * ratio;
        if pos + 2.0 >= src_len {
            break;
        }
        let mut g = gain;
        if i < fade_in {
            g *= i as f32 / fade_in as f32;
        }
        if i >= hold {
            g *= (-(k * (i - hold) as f32)).exp() * (1.0 - (i - hold) as f32 / rel as f32);
        }
        out[o] += hermite(&s.x, pos) * g;
    }
}

/// How much the fundamental of a sounding key is lifted (dB). The samples are
/// recorded direct with both pickups and the tone knob open, so on the lowest
/// notes most of the energy sits on the 2nd to 4th harmonics. Measured with no
/// lift (fundamental against 2nd harmonic, 0.05-1.95 s of a held note): C1 to
/// D1 -13 dB, E flat 1 and E1 -21 dB, F1 to G1 -2 dB, A flat 1 to C sharp 2
/// about +1 dB, D2 and up +6 to +13 dB. The lift brings the lowest notes up to
/// a fundamental that leads, and leaves D2 and up as recorded.
pub fn bottom_db(key: u8) -> f32 {
    match key {
        0..=26 => 17.0,
        27..=28 => 24.0,
        29..=31 => 8.0,
        32..=37 => 5.0,
        _ => 0.0,
    }
}

/// Lifts one note's own fundamental: the note through a narrow band-pass at
/// its pitch (two stages, no phase shift at the centre) added back under it.
/// Being the note's own signal, the layer has its pitch, its envelope and its
/// ends, so it cannot drift, beat or click.
fn full_bottom(x: &mut [f32], key: u8, rate: f32) {
    let db = bottom_db(key);
    if db <= 0.0 {
        return;
    }
    let f0 = midi_hz(key as f64) as f32;
    let add = 10f32.powf(db / 20.0) - 1.0;
    let mut a = Biquad::bandpass(rate, f0, 1.6);
    let mut b = Biquad::bandpass(rate, f0, 1.6);
    for v in x.iter_mut() {
        let y = b.run(a.run(*v));
        *v += add * y;
    }
}

/// The tone knob rolled back and the string left to ring. The samples are
/// recorded with every knob open, so each note's attack is far brighter than a
/// bass in a band (the brightness falls by up to 6 times over the first second;
/// FreePats finger bass YR, played with the tone knob halfway, falls by 1 to 1.5)
/// and the note fades 6 to 8 dB a second against 0.5 to 4.5 on the reference.
/// A low-pass near 1.3 kHz (higher for higher notes) takes the edge off the attack, and while the note is
/// held its level is lifted by 4 dB a second (at most 7 dB), so a held note
/// sustains like a real bass; the release keeps the level it reached.
fn tone(x: &mut [f32], key: u8, hold: usize, rate: f32) {
    // Higher notes have less body to lose; open the filter a little for them.
    // Two gentle stages: the top is rounded off, but the 1-2 kHz the bass
    // needs to be heard in a band stays.
    let fc = 2500.0 + 20.0 * key.saturating_sub(28) as f32;
    let mut a = Biquad::lowpass(rate, fc, 0.7);
    let mut b = Biquad::lowpass(rate, fc * 1.8, 0.6);
    let per_sample = 4.0 / 20.0 / rate;
    let cap = 7.0 / 20.0;
    for (i, v) in x.iter_mut().enumerate() {
        let lift = (i.min(hold) as f32 * per_sample).min(cap);
        // 2 dB down overall: the lift raises held notes, and hard lines must not clip.
        *v = b.run(a.run(*v)) * 0.8 * 10f32.powf(lift);
    }
}

impl Instrument for Sampled {
    fn name(&self) -> &str {
        "bass"
    }
    fn range(&self) -> (u8, u8) {
        (24, 67)
    }
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
        let r = rate as f32;
        let len = (total_s * rate as f64).round() as usize;
        let mut rng = Rng::new(seed ^ 0xBA55_0001);
        let mut notes = humanize(notes, 0.0025, 4.0, &mut rng);
        mono_ends(&mut notes, 0.006);
        let mut out = vec![0.0f32; len];
        let mut last_rr: HashMap<u8, usize> = HashMap::new();
        for (i, n) in notes.iter().enumerate() {
            let (lo, hi) = self.range();
            let key = n.key.clamp(lo, hi) + WRITTEN_UP;
            let start = (n.start_s * rate as f64).round() as usize;
            if start >= len {
                continue;
            }
            let hold = (n.dur_s * rate as f64).round() as usize;
            let next_gap = notes.get(i + 1).map(|m| m.start_s - (n.start_s + n.dur_s)).unwrap_or(10.0);
            let cut = next_gap < 0.05;
            let ch = Self::choices(&self.sfz.regions, key, n.vel);
            if ch.is_empty() {
                continue;
            }
            // Never the same round robin twice in a row on one key.
            let last = last_rr.get(&key).copied();
            let mut pick = (rng.u64() % ch.len() as u64) as usize;
            if Some(pick) == last && ch.len() > 1 {
                pick = (pick + 1 + (rng.u64() % (ch.len() as u64 - 1)) as usize) % ch.len();
            }
            last_rr.insert(key, pick);
            let reg = ch[pick];
            let Some(s) = self.sample(reg.sample.as_ref().unwrap()) else { continue };
            let rnd_db = (rng.f() as f32 - 0.5) * reg.amp_random;
            let gain = 10f32.powf((reg.volume_db + rnd_db) / 20.0) * reg.vel_gain(n.vel);
            let release = if cut { 0.035 } else { reg.ampeg_release.max(0.02) };
            // Each note is played alone first, so its own fundamental can be
            // brought up before it joins the line.
            let tail = (0.08 * r) as usize;
            let mut one = vec![0.0f32; (hold + (release * r) as usize + 1 + tail).min(len - start)];
            play(&mut one, &s, reg, key, 0, hold, release, gain, r);
            tone(&mut one, n.key.clamp(lo, hi), hold, r);
            full_bottom(&mut one, n.key.clamp(lo, hi), r);
            out[start..start + one.len()].iter_mut().zip(&one).for_each(|(o, v)| *o += v);
            // The finger leaving the string, when there is room to hear it.
            if !cut {
                let rel = Self::choices(&self.sfz.release, key, n.vel);
                if !rel.is_empty() {
                    let reg = rel[(rng.u64() % rel.len() as u64) as usize];
                    if let Some(s) = self.sample(reg.sample.as_ref().unwrap()) {
                        let rnd_db = (rng.f() as f32 - 0.5) * reg.amp_random;
                        let db = reg.volume_db + rnd_db - reg.rt_decay * n.dur_s as f32;
                        let gain = 10f32.powf(db / 20.0) * (0.4 + 0.6 * n.vel as f32 / 127.0);
                        let at = start + hold;
                        let l = (s.x.len() as f64 * rate as f64 / s.rate as f64) as usize;
                        play(&mut out, &s, reg, key, at, l, 0.05, gain, r);
                    }
                }
            }
        }
        let mut st = stem(len);
        st.l.copy_from_slice(&out);
        st.r.copy_from_slice(&out);
        st
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The added layer is smooth: its biggest step from one sample to the
    /// next is what a sine at its pitch would have, nothing that clicks.
    #[test]
    fn bottom_layer_has_no_clicks() {
        let Ok(b) = Sampled::open(&crate::instruments_dir().join("growlybass")) else { return };
        let r = 48_000.0;
        for key in [24u8, 28, 31, 35] {
            let reg = Sampled::choices(&b.sfz.regions, key + WRITTEN_UP, 100)[0];
            let s = b.sample(reg.sample.as_ref().unwrap()).unwrap();
            // A short note cut quickly, the hardest case.
            let mut x = vec![0.0f32; 12_000];
            play(&mut x, &s, reg, key + WRITTEN_UP, 0, 4_000, 0.035, 1.0, r);
            let mut y = x.clone();
            full_bottom(&mut y, key, r);
            let layer: Vec<f32> = y.iter().zip(&x).map(|(a, b)| a - b).collect();
            let peak = layer.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            let step = layer.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
            let sine = std::f32::consts::TAU * midi_hz(key as f64) as f32 / r;
            assert!(peak > 0.0);
            assert!(step < 3.0 * sine * peak, "key {key}: step {step} against peak {peak}");
            // And it ends: nothing left at the end of the buffer.
            assert!(layer[11_000..].iter().all(|v| v.abs() < 1e-3 * peak), "key {key}: layer rings on");
        }
    }
}

/// A plucked synth bass: a saw and a sine through a low-pass that closes after
/// the pluck. Used when the sampled bass is not there.
pub struct Synth;

impl Instrument for Synth {
    fn name(&self) -> &str {
        "synth-bass"
    }
    fn range(&self) -> (u8, u8) {
        (24, 67)
    }
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
        let r = rate as f32;
        let len = (total_s * rate as f64).round() as usize;
        let mut rng = Rng::new(seed ^ 0xBA55_0002);
        let mut notes = humanize(notes, 0.0025, 4.0, &mut rng);
        mono_ends(&mut notes, 0.004);
        let mut out = vec![0.0f32; len];
        for n in &notes {
            let f = midi_hz(n.key as f64) as f32;
            let start = (n.start_s * rate as f64) as usize;
            let hold = (n.dur_s * rate as f64) as usize;
            let rel = (0.05 * r) as usize;
            let v = n.vel as f32 / 127.0;
            let mut filt = Svf::default();
            let mut ph = 0.0f32;
            for i in 0..hold + rel {
                let o = start + i;
                if o >= len {
                    break;
                }
                let t = i as f32 / r;
                ph = (ph + f / r).fract();
                let saw = 2.0 * ph - 1.0;
                let sine = (ph * std::f32::consts::TAU).sin();
                let fc = 180.0 + 2200.0 * v * (-t / 0.12).exp();
                let y = filt.lowpass(0.5 * saw + 0.8 * sine, fc, 0.8, r);
                let mut env = (1.0 - (-t / 0.002).exp()) * (0.55 + 0.45 * (-t / 0.4).exp());
                if i >= hold {
                    env *= 1.0 - (i - hold) as f32 / rel as f32;
                }
                out[o] += y * env * (0.25 + 0.5 * v);
            }
        }
        let mut hp = Biquad::highpass(r, 30.0, 0.7);
        hp.process(&mut out);
        let mut st = stem(len);
        st.l.copy_from_slice(&out);
        st.r.copy_from_slice(&out);
        st
    }
}
