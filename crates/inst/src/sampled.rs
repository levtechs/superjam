//! A sampled instrument from an SFZ file: velocity layers, round robins and a
//! release, read through the kit's SFZ parser. Samples are WAV or FLAC, mixed
//! to mono, and kept only as long as a note can need (`max_s`) to save memory.

use anyhow::{Context, Result, bail};
use kit::{Region, Sfz, hermite};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct Sample {
    pub rate: u32,
    pub x: Vec<f32>,
    /// Tuning correction in cents, measured when the sample is first used.
    pub fix_cents: f64,
}

/// How far (cents) a sample's pitch over 0.15-0.85 s is from `want` Hz, found
/// by autocorrelation near the expected period. `None` when the sample is too
/// short or the reading is unsure.
pub fn measure_cents(x: &[f32], rate: u32, want: f64) -> Option<f64> {
    let r = rate as f64;
    let (a, b) = ((0.15 * r) as usize, (0.85 * r) as usize);
    if x.len() < b {
        return None;
    }
    let seg = &x[a..b];
    let lo = (r / (want * 1.06)).floor() as usize;
    let hi = (r / (want / 1.06)).ceil() as usize;
    if lo < 2 || hi + 1 >= seg.len() {
        return None;
    }
    let corr = |lag: usize| -> f64 { seg.iter().zip(&seg[lag..]).map(|(p, q)| (*p as f64) * (*q as f64)).sum() };
    let c: Vec<f64> = (lo - 1..=hi + 1).map(corr).collect();
    let (i, _) = c[1..c.len() - 1].iter().enumerate().max_by(|p, q| p.1.partial_cmp(q.1).unwrap())?;
    let i = i + 1;
    let (y0, y1, y2) = (c[i - 1], c[i], c[i + 1]);
    // A peak at the edge of the search is not a reading.
    if i == 1 || i == c.len() - 2 || y1 <= 0.0 {
        return None;
    }
    let den = y0 - 2.0 * y1 + y2;
    let shift = if den.abs() > 1e-12 { 0.5 * (y0 - y2) / den } else { 0.0 };
    let f = r / ((lo - 1 + i) as f64 + shift);
    Some(1200.0 * (f / want).log2())
}

/// Reads a WAV or FLAC file to mono, keeping at most `max_s` seconds; the last
/// 0.25 s of a cut sample fades out so it never ends in a click.
pub fn load_audio(path: &Path, max_s: f32) -> Result<Sample> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let (rate, ch, raw) = if ext == "flac" {
        let mut r = claxon::FlacReader::open(path).with_context(|| format!("cannot open {}", path.display()))?;
        let info = r.streaminfo();
        let ch = info.channels.max(1) as usize;
        let keep = (max_s as f64 * info.sample_rate as f64) as usize * ch;
        let scale = 1.0 / (1u64 << (info.bits_per_sample - 1)) as f32;
        let mut raw = Vec::with_capacity(keep.min(info.samples.unwrap_or(0) as usize * ch).max(1024));
        for s in r.samples().take(keep) {
            raw.push(s? as f32 * scale);
        }
        (info.sample_rate, ch, raw)
    } else {
        let mut r = hound::WavReader::open(path).with_context(|| format!("cannot open {}", path.display()))?;
        let spec = r.spec();
        let ch = spec.channels.max(1) as usize;
        let keep = (max_s as f64 * spec.sample_rate as f64) as usize * ch;
        let raw: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => r.samples::<f32>().take(keep).collect::<std::result::Result<_, _>>()?,
            hound::SampleFormat::Int => {
                let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
                r.samples::<i32>().take(keep).map(|s| s.map(|v| v as f32 * scale)).collect::<std::result::Result<_, _>>()?
            }
        };
        (spec.sample_rate, ch, raw)
    };
    let mut x: Vec<f32> = raw.chunks(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect();
    let cut = (max_s as f64 * rate as f64) as usize;
    if x.len() >= cut {
        let f = ((0.25 * rate as f32) as usize).min(x.len());
        let n = x.len();
        for (i, v) in x[n - f..].iter_mut().enumerate() {
            *v *= 1.0 - i as f32 / f as f32;
        }
    }
    Ok(Sample { rate, x, fix_cents: 0.0 })
}

pub struct Bank {
    pub sfz: Sfz,
    max_s: f32,
    cache: Mutex<HashMap<PathBuf, Arc<Sample>>>,
}

/// One note to play from a bank.
pub struct Voice {
    /// Sounding pitch as a fractional MIDI key.
    pub key: f64,
    pub vel: u8,
    pub hold_s: f32,
    /// Release time; `None` uses the region's own.
    pub release_s: Option<f32>,
    /// Picks the round robin; neighbouring values give different takes.
    pub rr: u64,
    /// Extra gain in dB.
    pub gain_db: f32,
}

impl Bank {
    pub fn open(sfz: &Path, max_s: f32) -> Result<Self> {
        if !sfz.exists() {
            bail!("no samples at {}", sfz.display());
        }
        let s = Sfz::load(sfz)?;
        if s.regions.is_empty() {
            bail!("{} has no regions", sfz.display());
        }
        let first = s.regions.iter().find_map(|r| r.sample.clone()).context("no samples")?;
        if !first.exists() {
            bail!("missing sample {}", first.display());
        }
        Ok(Bank { sfz: s, max_s, cache: Mutex::new(HashMap::new()) })
    }

    /// A sample, decoded once. With `center` (the key it is recorded at) its
    /// tuning is measured and anything more than 5 cents off is corrected:
    /// several FreePats takes are 8 to 21 cents out.
    pub fn sample(&self, p: &Path, center: Option<u8>) -> Option<Arc<Sample>> {
        if let Some(s) = self.cache.lock().unwrap().get(p) {
            return Some(s.clone());
        }
        // Decode outside the lock; two threads may decode the same file once each.
        let mut s = load_audio(p, self.max_s).ok()?;
        if let Some(k) = center {
            if let Some(c) = measure_cents(&s.x, s.rate, crate::midi_hz(k as f64)) {
                if c.abs() > 5.0 && c.abs() < 60.0 {
                    s.fix_cents = -c;
                }
            }
        }
        let s = Arc::new(s);
        self.cache.lock().unwrap().entry(p.to_path_buf()).or_insert(s.clone());
        Some(s)
    }

    /// Regions for a key and velocity, round robins in a stable order. A key
    /// outside every region borrows the nearest one.
    pub fn choices(&self, key: u8, vel: u8) -> Vec<&Region> {
        let ok = |r: &&Region| r.sample.is_some();
        let mut v: Vec<&Region> =
            self.sfz.regions.iter().filter(ok).filter(|r| r.lokey <= key && key <= r.hikey && r.lovel <= vel && vel <= r.hivel).collect();
        if v.is_empty() {
            v = self.sfz.regions.iter().filter(ok).filter(|r| r.lokey <= key && key <= r.hikey).collect();
        }
        if v.is_empty() {
            let dist = |r: &Region| if key < r.lokey { r.lokey - key } else { key.saturating_sub(r.hikey) };
            if let Some(best) = self.sfz.regions.iter().filter(ok).map(dist).min() {
                let near: Vec<&Region> = self.sfz.regions.iter().filter(ok).filter(|r| dist(r) == best).collect();
                let k = if near[0].lokey > key { near[0].lokey } else { near[0].hikey };
                return self.choices(k, vel).into_iter().filter(|r| dist(r) == best).collect();
            }
        }
        v.sort_by(|a, b| a.lorand.partial_cmp(&b.lorand).unwrap().then(a.lovel.cmp(&b.lovel)));
        v
    }

    /// The regions a bank with a single take per key can borrow from: its own,
    /// then the sample one region below and one above, played at this pitch.
    fn borrowed(&self, key: u8, vel: u8) -> Vec<&Region> {
        let own = self.choices(key, vel);
        if own.len() != 1 {
            return own;
        }
        let mut v = own.clone();
        let c = own[0].pitch_keycenter.unwrap_or(key);
        for k in [own[0].lokey.saturating_sub(1), own[0].hikey.saturating_add(1)] {
            if let Some(r) = self.choices(k, vel).first() {
                let rc = r.pitch_keycenter.unwrap_or(k);
                if !std::ptr::eq(*r, own[0]) && (rc as i32 - c as i32).abs() <= 3 {
                    v.push(r);
                }
            }
        }
        v
    }

    /// Plays one note into a new buffer at `rate`: the hold, then the release.
    pub fn play(&self, v: &Voice, rate: u32) -> Vec<f32> {
        let ikey = v.key.round().clamp(0.0, 127.0) as u8;
        let ch = self.borrowed(ikey, v.vel);
        if ch.is_empty() {
            return Vec::new();
        }
        let reg = ch[(v.rr % ch.len() as u64) as usize];
        let center = reg.pitch_keycenter.unwrap_or(reg.lokey);
        let Some(s) = self.sample(reg.sample.as_ref().unwrap(), Some(center)) else { return Vec::new() };
        let ratio = 2f64.powf((v.key - center as f64) / 12.0 + (reg.tune_cents as f64 + s.fix_cents) / 1200.0) * s.rate as f64 / rate as f64;
        let r = rate as f32;
        let release = v.release_s.unwrap_or(reg.ampeg_release).max(0.01);
        let hold = (v.hold_s.max(0.0) * r) as usize;
        let rel = (release * r) as usize + 1;
        let avail = ((s.x.len() as f64 - 3.0) / ratio).max(0.0) as usize;
        let n = (hold + rel).min(avail);
        let gain = 10f32.powf((reg.volume_db + v.gain_db) / 20.0) * reg.vel_gain(v.vel);
        let k = 6.9 / rel as f32;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let mut g = gain;
            if i >= hold {
                let t = (i - hold) as f32;
                g *= (-k * t).exp() * (1.0 - t / rel as f32);
            }
            out.push(hermite(&s.x, i as f64 * ratio) * g);
        }
        out
    }
}

/// A guitar played from samples: chords strummed as the synthesized guitars
/// are (`guitar::strum`), every string a sample at its pitch.
pub struct Guitar {
    bank: Bank,
    name: &'static str,
    /// Fret hand letting go: how long a held string takes to stop.
    damp_s: f32,
    gain: f32,
    seed_xor: u64,
    /// Played in a band, the electric needs less low end and more bite than
    /// its samples carry alone: a low cut, then peaks (centre, width Q, gain).
    eq: Option<(f32, &'static [(f32, f32, f32)])>,
}

/// The FreePats clean electric guitar (Fender, bridge pickup, CC0).
pub const ELECTRIC: (&str, &str) = ("freepats-electric-guitar-FSBS-clean", "EGuitarFSBS-clean bridge 20260807.sfz");
/// The FreePats Spanish classical guitar (nylon strings, CC0).
pub const NYLON: (&str, &str) = ("freepats-spanish-classical-guitar", "SpanishClassicalGuitar-20190618.sfz");

impl Guitar {
    pub fn electric(dir: &Path) -> Result<Self> {
        let bank = Bank::open(&dir.join(ELECTRIC.0).join(ELECTRIC.1), 7.0)?;
        Ok(Guitar { bank, name: "guitar", damp_s: 0.14, gain: 0.6, seed_xor: 0, eq: Some((100.0, &[(160.0, 0.9, -10.0), (700.0, 0.8, 4.0), (4800.0, 1.0, 16.0)])) })
    }
    pub fn nylon(dir: &Path) -> Result<Self> {
        let bank = Bank::open(&dir.join(NYLON.0).join(NYLON.1), 7.0)?;
        Ok(Guitar { bank, name: "nylon-guitar", damp_s: 0.22, gain: 0.36, seed_xor: 0xAC00, eq: None })
    }
}

impl crate::Instrument for Guitar {
    fn name(&self) -> &str {
        self.name
    }
    fn range(&self) -> (u8, u8) {
        (40, 88)
    }
    fn render(&self, notes: &[crate::Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
        let len = (total_s * rate as f64).round() as usize;
        let mono = crate::guitar::strum(notes, rate, total_s, seed ^ self.seed_xor, self.range(), &|f, hold, v, _pick, rng| {
            let key = 69.0 + 12.0 * (f as f64 / 440.0).log2();
            let vel = (v * 127.0).round().clamp(1.0, 127.0) as u8;
            // A little loudness scatter, as no two strokes are the same.
            let gain_db = 0.8 * rng.s();
            let voice = Voice { key, vel, hold_s: hold, release_s: Some(self.damp_s), rr: rng.u64(), gain_db };
            self.bank.play(&voice, rate)
        });
        // A soft knee above 0.8, so the hardest six-string strokes round off
        // instead of clipping; everything below it is untouched.
        let knee = |x: f32| {
            let a = x.abs();
            if a <= 0.8 { x } else { x.signum() * (0.8 + 0.18 * ((a - 0.8) / 0.18).tanh()) }
        };
        let mut mono = mono;
        if let Some((cut, peaks)) = self.eq {
            let r = rate as f32;
            crate::util::Biquad::highpass(r, cut, 0.7).process(&mut mono);
            for &(f, q, db) in peaks {
                crate::util::Biquad::peak(r, f, q, db).process(&mut mono);
            }
        }
        let mono: Vec<f32> = mono.iter().map(|x| knee(x * self.gain)).collect();
        let mut st = crate::util::stem(len);
        crate::util::add_mono(&mut st, 0, &mono, 1.0, 0.0);
        st
    }
}
