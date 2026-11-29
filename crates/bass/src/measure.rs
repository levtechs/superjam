//! Measurements: is it on the right octave, does it warble, and how close is it to a real bass.

use crate::dsp::{Biquad, db, rms};
use analyze::notes::{PitchParams, pitch_track};
use serde::Serialize;

/// A note the output should play: start, length, bass MIDI pitch.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Target {
    pub start: f64,
    pub dur: f64,
    pub midi: u8,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct PitchReport {
    /// Shares of the measured time (the note's steady part, 60 ms after the start to 30 ms before
    /// the end) that sit on the target, an octave above it, elsewhere, or have no clear pitch.
    pub right: f64,
    pub octave_up: f64,
    pub other: f64,
    pub unclear: f64,
    /// Mean of each note's pitch spread (cents, standard deviation) over its right frames.
    pub warble_cents: f64,
    /// Median time from the note start to three right frames in a row (ms); notes that never get
    /// there are counted in `never_locked`.
    pub lock_ms: f64,
    pub never_locked: usize,
    pub notes: usize,
}

/// Pitch frames of a bass-range signal: (time, midi or 0).
pub fn bass_track(x: &[f32], sr: u32) -> (Vec<f64>, Vec<f32>) {
    let p = PitchParams { min_hz: 33.0, max_hz: 700.0, threshold: 0.2, window_s: 0.06, hop_s: 0.005, gate_db: -55.0 };
    let tr = pitch_track(x, sr, &p);
    let m = tr.f0.iter().zip(&tr.clarity).map(|(&f, &c)| if f > 0.0 && c > 0.5 { analyze::dsp::hz_to_midi(f) } else { 0.0 }).collect();
    (tr.times, m)
}

pub fn pitch_report(x: &[f32], sr: u32, targets: &[Target]) -> PitchReport {
    let (times, m) = bass_track(x, sr);
    let hop = if times.len() > 1 { times[1] - times[0] } else { 0.005 };
    let t0 = times.first().copied().unwrap_or(0.0);
    let idx = |t: f64| (((t - t0) / hop).round().max(0.0) as usize).min(m.len().saturating_sub(1));
    let (mut right, mut up, mut other, mut unclear, mut total) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut warble = vec![];
    let mut locks = vec![];
    let mut never = 0;
    let mut notes = 0;
    for tg in targets {
        if m.is_empty() || tg.dur < 0.12 {
            continue;
        }
        notes += 1;
        let tm = tg.midi as f32;
        let (a, b) = (idx(tg.start + 0.06), idx(tg.start + tg.dur - 0.03));
        let mut cents = vec![];
        for &v in &m[a..b.max(a)] {
            total += 1;
            if v == 0.0 {
                unclear += 1;
            } else if (v - tm).abs() < 0.5 {
                right += 1;
                cents.push(((v - tm) * 100.0) as f64);
            } else if (v - tm - 12.0).abs() < 0.5 {
                up += 1;
            } else {
                other += 1;
            }
        }
        if cents.len() > 3 {
            let mean = cents.iter().sum::<f64>() / cents.len() as f64;
            warble.push((cents.iter().map(|c| (c - mean).powi(2)).sum::<f64>() / cents.len() as f64).sqrt());
        }
        let (s, e) = (idx(tg.start), idx(tg.start + tg.dur));
        let mut run = 0;
        let mut lock = None;
        for (k, &v) in m[s..e.max(s)].iter().enumerate() {
            if v != 0.0 && (v - tm).abs() < 0.5 {
                run += 1;
                if run == 3 {
                    lock = Some((k + 1 - 3) as f64 * hop * 1000.0);
                    break;
                }
            } else {
                run = 0;
            }
        }
        match lock {
            Some(l) => locks.push(l),
            None => never += 1,
        }
    }
    let tot = total.max(1) as f64;
    locks.sort_by(f64::total_cmp);
    PitchReport {
        right: right as f64 / tot,
        octave_up: up as f64 / tot,
        other: other as f64 / tot,
        unclear: unclear as f64 / tot,
        warble_cents: if warble.is_empty() { 0.0 } else { warble.iter().sum::<f64>() / warble.len() as f64 },
        lock_ms: if locks.is_empty() { f64::NAN } else { locks[locks.len() / 2] },
        never_locked: never,
        notes,
    }
}

/// How a sound behaves note by note (medians over the notes).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Profile {
    /// Onset to the peak of the 2 ms envelope (ms).
    pub attack_ms: f64,
    /// Level 100 ms and 300 ms after the peak, relative to it (dB).
    pub drop100_db: f64,
    pub drop300_db: f64,
    /// Share of the note's level in its fundamental (dB, 0 = all of it).
    pub fundamental_db: f64,
    /// Spectral centroid in the first 60 ms and from 150 to 400 ms (Hz).
    pub centroid_early_hz: f64,
    pub centroid_late_hz: f64,
    /// Harmonics 2..8 relative to the fundamental, 50..300 ms into the note (dB).
    pub harmonics_db: Vec<f64>,
    /// Long-term level per third octave, 40 Hz to 5 kHz, relative to the total (dB).
    pub thirds_db: Vec<f64>,
}

pub fn median(mut v: Vec<f64>) -> f64 {
    v.retain(|x| x.is_finite());
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// Level of one frequency in a Hann-windowed segment (Goertzel-style DFT at an exact frequency).
fn tone_level(x: &[f32], sr: f32, f: f32) -> f32 {
    let n = x.len();
    if n < 8 {
        return 0.0;
    }
    let (mut re, mut im, mut wsum) = (0.0f64, 0.0f64, 0.0f64);
    let w0 = 2.0 * std::f64::consts::PI * f as f64 / sr as f64;
    for (k, &v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * k as f64 / (n - 1) as f64).cos();
        re += w * v as f64 * (w0 * k as f64).cos();
        im += w * v as f64 * (w0 * k as f64).sin();
        wsum += w;
    }
    (2.0 * (re * re + im * im).sqrt() / wsum) as f32
}

fn centroid(x: &[f32], sr: u32) -> f64 {
    if x.len() < 64 {
        return f64::NAN;
    }
    let sp = render::measure::spectrum(x, sr);
    sp.centroid() as f64
}

pub const THIRDS: [f32; 22] = [40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0];

pub fn thirds(x: &[f32], sr: u32) -> Vec<f64> {
    let tot = rms(x).max(1e-9);
    THIRDS
        .iter()
        .map(|&f| {
            let mut a = Biquad::bandpass(sr as f32, f, 4.3);
            let mut b = Biquad::bandpass(sr as f32, f, 4.3);
            let y: Vec<f32> = x.iter().map(|&v| b.tick(a.tick(v))).collect();
            db(rms(&y) / tot) as f64
        })
        .collect()
}

pub fn profile(x: &[f32], sr: u32, targets: &[Target]) -> Profile {
    let srf = sr as f32;
    let at = |t: f64| ((t * sr as f64).max(0.0) as usize).min(x.len());
    let w2 = (0.002 * srf) as usize;
    let (mut att, mut d100, mut d300, mut fund, mut ce, mut cl) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    let mut harm: Vec<Vec<f64>> = vec![vec![]; 7];
    for tg in targets {
        if tg.dur < 0.15 {
            continue;
        }
        let (s, e) = (at(tg.start - 0.005), at(tg.start + tg.dur));
        if e <= s + w2 * 4 {
            continue;
        }
        let seg = &x[s..e];
        let env: Vec<f32> = seg.chunks(w2).map(rms).collect();
        let search = env.len().min((0.12 / 0.002) as usize);
        let (pi, pv) = env[..search].iter().enumerate().fold((0, 0.0f32), |b, (i, &v)| if v > b.1 { (i, v) } else { b });
        if pv <= 1e-6 {
            continue;
        }
        att.push(pi as f64 * 2.0 - 5.0);
        for (ms, out) in [(100usize, &mut d100), (300usize, &mut d300)] {
            let k = pi + ms / 2;
            if k + 5 < env.len() {
                out.push(db(rms(&env[k..k + 5]) / pv) as f64);
            }
        }
        let f0 = analyze::dsp::midi_to_hz(tg.midi as f32);
        let body = &x[at(tg.start + 0.05)..at(tg.start + tg.dur.min(0.3))];
        if body.len() > (4.0 * srf / f0) as usize {
            let h1 = tone_level(body, srf, f0).max(1e-9);
            let total = rms(body) * 2f32.sqrt();
            fund.push(db(h1 / total.max(1e-9)) as f64);
            for (h, slot) in harm.iter_mut().enumerate() {
                let f = f0 * (h + 2) as f32;
                if f < 0.45 * srf {
                    slot.push(db(tone_level(body, srf, f) / h1) as f64);
                }
            }
        }
        ce.push(centroid(&x[at(tg.start)..at(tg.start + 0.06)], sr));
        if tg.dur > 0.4 {
            cl.push(centroid(&x[at(tg.start + 0.15)..at(tg.start + 0.4)], sr));
        }
    }
    Profile {
        attack_ms: median(att),
        drop100_db: median(d100),
        drop300_db: median(d300),
        fundamental_db: median(fund),
        centroid_early_hz: median(ce),
        centroid_late_hz: median(cl),
        harmonics_db: harm.into_iter().map(median).collect(),
        thirds_db: thirds(x, sr),
    }
}

/// Differences from the reference bass. Smaller is closer.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Distance {
    /// RMS difference of the third-octave spectra (dB).
    pub spectrum_db: f64,
    /// RMS difference of harmonics 2..8 relative to the fundamental (dB).
    pub harmonics_db: f64,
    /// Difference in fundamental share (dB, signed: positive = more fundamental than the bass).
    pub fundamental_db: f64,
    /// Brightness change over the note: late centroid / early centroid, candidate minus reference.
    pub brightness_fall: f64,
    /// Attack time difference (ms, signed).
    pub attack_ms: f64,
    /// Decay difference at 300 ms (dB, signed: positive = rings more than the bass).
    pub decay300_db: f64,
}

fn rms_diff(a: &[f64], b: &[f64]) -> f64 {
    let v: Vec<f64> = a.iter().zip(b).filter(|(x, y)| x.is_finite() && y.is_finite()).map(|(x, y)| (x - y).powi(2)).collect();
    if v.is_empty() { f64::NAN } else { (v.iter().sum::<f64>() / v.len() as f64).sqrt() }
}

pub fn distance(c: &Profile, r: &Profile) -> Distance {
    // spectra compared after removing the mean offset
    let off = {
        let d: Vec<f64> = c.thirds_db.iter().zip(&r.thirds_db).map(|(a, b)| a - b).collect();
        d.iter().sum::<f64>() / d.len().max(1) as f64
    };
    let ct: Vec<f64> = c.thirds_db.iter().map(|v| v - off).collect();
    Distance {
        spectrum_db: rms_diff(&ct, &r.thirds_db),
        harmonics_db: rms_diff(&c.harmonics_db, &r.harmonics_db),
        fundamental_db: c.fundamental_db - r.fundamental_db,
        brightness_fall: c.centroid_late_hz / c.centroid_early_hz - r.centroid_late_hz / r.centroid_early_hz,
        attack_ms: c.attack_ms - r.attack_ms,
        decay300_db: c.drop300_db - r.drop300_db,
    }
}

/// Like [`onset_delay_ms`] but to the first audible sound: 20 dB below the note's peak.
pub fn first_sound_ms(dry: &[f32], wet: &[f32], sr: u32, starts: &[f64]) -> f64 {
    rise_delay(dry, wet, sr, starts, 0.1)
}

/// Delay of a block's onsets: median time from each truth start to the output envelope (2 ms
/// RMS) first reaching half of the note's peak, minus the same for the dry input.
pub fn onset_delay_ms(dry: &[f32], wet: &[f32], sr: u32, starts: &[f64]) -> f64 {
    rise_delay(dry, wet, sr, starts, 0.5)
}

fn rise_delay(dry: &[f32], wet: &[f32], sr: u32, starts: &[f64], frac: f32) -> f64 {
    let rise = |x: &[f32], t: f64| -> Option<f64> {
        let w = (0.001 * sr as f64) as usize;
        let s = ((t - 0.01) * sr as f64).max(0.0) as usize;
        let e = ((t + 0.08) * sr as f64) as usize;
        if e + w >= x.len() {
            return None;
        }
        let env: Vec<f32> = (s..e).step_by(w).map(|k| rms(&x[k..k + w])).collect();
        let pk = env.iter().cloned().fold(0.0f32, f32::max);
        let i = env.iter().position(|&v| v >= frac * pk)?;
        Some(i as f64 * w as f64 / sr as f64 * 1000.0)
    };
    let v: Vec<f64> = starts.iter().filter_map(|&t| Some(rise(wet, t)? - rise(dry, t)?)).collect();
    median(v)
}
