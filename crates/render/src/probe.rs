//! A test bench for one block: known signals in, hard facts out.

use crate::measure::{db, pdb, rms, spectrum};
use crate::mix::run_block;
use anyhow::Result;
use kit::Stem;
use pedal::block::BlockDef;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize, Clone, Debug)]
pub struct Tone {
    pub hz: f32,
    pub level_db: f32,
    /// All added harmonics together, relative to the tone.
    pub harmonics_db: f32,
    pub second_db: f32,
    pub third_db: f32,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Probe {
    /// Gain per octave on steady noise at -24 dB: (Hz, dB).
    pub response_db: Vec<(f32, f32)>,
    /// Gain against input level on steady noise: (input dB, gain dB). A slope
    /// here means compression, expansion or gating.
    pub level_curve_db: Vec<(f32, f32)>,
    pub tones: Vec<Tone>,
    /// Strongest harmonics figure among the -12 dB tones.
    pub harmonics_db: f32,
    pub latency_ms: f32,
    /// Time for the output to fall 60 dB after a short burst ends.
    pub tail_ms: f32,
    pub fault: Option<String>,
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }
}

pub fn white(n: usize, level_db: f32, seed: u64) -> Vec<f32> {
    let mut r = Rng(seed | 1);
    let mut x: Vec<f32> = (0..n).map(|_| r.next()).collect();
    set_level(&mut x, level_db);
    x
}

/// Noise with equal energy per octave, closer to music than white noise.
pub fn pink(n: usize, level_db: f32, seed: u64) -> Vec<f32> {
    let mut r = Rng(seed | 1);
    let (mut b0, mut b1, mut b2, mut b3, mut b4, mut b5, mut b6) = (0f32, 0f32, 0f32, 0f32, 0f32, 0f32, 0f32);
    let mut x: Vec<f32> = (0..n)
        .map(|_| {
            let w = r.next();
            b0 = 0.99886 * b0 + w * 0.0555179;
            b1 = 0.99332 * b1 + w * 0.0750759;
            b2 = 0.96900 * b2 + w * 0.1538520;
            b3 = 0.86650 * b3 + w * 0.3104856;
            b4 = 0.55000 * b4 + w * 0.5329522;
            b5 = -0.7616 * b5 - w * 0.0168980;
            let p = b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362;
            b6 = w * 0.115926;
            p
        })
        .collect();
    set_level(&mut x, level_db);
    x
}

fn set_level(x: &mut [f32], level_db: f32) {
    let r = rms(x);
    if r > 0.0 {
        let g = pedal::db_to_lin(level_db) / r;
        for v in x.iter_mut() {
            *v *= g;
        }
    }
}

fn stem(x: Vec<f32>) -> Stem {
    Stem { l: x.clone(), r: x }
}

fn goertzel(x: &[f32], hz: f32, rate: f32) -> f32 {
    let w = 2.0 * std::f32::consts::PI * hz / rate;
    let c = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    for v in x {
        let s0 = *v as f64 + c as f64 * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    ((s1 * s1 + s2 * s2 - c as f64 * s1 * s2) / (x.len() as f64 * x.len() as f64 / 4.0)) as f32
}

pub fn probe(def: &BlockDef, rate: u32, slider: f32, options: &BTreeMap<String, f32>, quick: bool) -> Result<Probe> {
    let r = rate as usize;
    let mut out = Probe::default();
    let run = |x: Vec<f32>, tail: usize| -> Result<(Vec<f32>, Option<String>)> {
        let res = run_block(def, rate, slider, options, &stem(x), true, tail, true, None, false)?;
        Ok((res.out.l, res.fault.map(|f| f.text().to_string())))
    };

    // Harmonics on clean tones.
    let mut worst = f32::MIN;
    let tone_set: &[(f32, f32)] = if quick { &[(100.0, -12.0), (1000.0, -12.0)] } else { &[(100.0, -30.0), (100.0, -12.0), (1000.0, -30.0), (1000.0, -12.0)] };
    for &(hz, level) in tone_set {
        let n = r * 3 / 4;
        let a = pedal::db_to_lin(level);
        let x: Vec<f32> = (0..n).map(|i| a * (2.0 * std::f32::consts::PI * hz * i as f32 / rate as f32).sin()).collect();
        let (y, fault) = run(x, 0)?;
        if fault.is_some() {
            out.fault = fault;
        }
        let seg = &y[n - r / 4..n];
        let p1 = goertzel(seg, hz, rate as f32).max(1e-20);
        let mut sum = 0.0f32;
        let (mut h2, mut h3) = (0.0f32, 0.0f32);
        for k in 2..=10 {
            let f = hz * k as f32;
            if f > rate as f32 * 0.45 {
                break;
            }
            let p = goertzel(seg, f, rate as f32);
            sum += p;
            if k == 2 {
                h2 = p;
            }
            if k == 3 {
                h3 = p;
            }
        }
        let t = Tone { hz, level_db: level, harmonics_db: pdb(sum / p1).max(-120.0), second_db: pdb(h2 / p1).max(-120.0), third_db: pdb(h3 / p1).max(-120.0) };
        if level > -13.0 {
            worst = worst.max(t.harmonics_db);
        }
        out.tones.push(t);
    }
    out.harmonics_db = worst;
    if quick {
        return Ok(out);
    }

    // Frequency response on steady noise.
    let n = r * 2;
    let x = pink(n, -24.0, 11);
    let (y, fault) = run(x.clone(), 0)?;
    if fault.is_some() {
        out.fault = fault;
    }
    let skip = r * 3 / 10;
    let si = spectrum(&x[skip..], rate).thirds();
    let so = spectrum(&y[skip..n], rate).thirds();
    let gains: Vec<(f32, f32)> = si.iter().zip(&so).map(|(a, b)| (a.0, pdb(b.1) - pdb(a.1))).collect();
    for k in (1..gains.len()).step_by(3) {
        let lo = k.saturating_sub(1);
        let hi = (k + 1).min(gains.len() - 1);
        let avg = gains[lo..=hi].iter().map(|g| g.1).sum::<f32>() / (hi - lo + 1) as f32;
        out.response_db.push((gains[k].0.round(), (avg * 10.0).round() / 10.0));
    }

    // Gain against level.
    for level in [-54.0f32, -42.0, -30.0, -18.0, -6.0] {
        let n = r;
        let x = pink(n, level, 23);
        let (y, _) = run(x.clone(), 0)?;
        let g = db(rms(&y[n / 2..n])) - db(rms(&x[n / 2..]));
        out.level_curve_db.push((level, (g * 10.0).round() / 10.0));
    }

    // Delay and tail from a short burst.
    let burst = r / 10;
    let x = white(burst, -12.0, 37);
    let tail = r * 3;
    let (y, _) = run(x.clone(), tail)?;
    let max_lag = r / 10;
    let mut best = (0usize, 0.0f64);
    for lag in 0..max_lag {
        let mut acc = 0.0f64;
        for i in 0..burst {
            acc += x[i] as f64 * y[i + lag] as f64;
        }
        if acc.abs() > best.1 {
            best = (lag, acc.abs());
        }
    }
    out.latency_ms = (best.0 as f32 / rate as f32 * 1000.0 * 100.0).round() / 100.0;
    let win = r / 200;
    let levels: Vec<f32> = y.chunks(win).map(rms).collect();
    let top = levels.iter().fold(0f32, |m, v| m.max(*v));
    let from = burst / win;
    let mut last_loud = from;
    for (i, l) in levels.iter().enumerate().skip(from) {
        if *l > top * 0.001 {
            last_loud = i;
        }
    }
    out.tail_ms = ((last_loud - from) * win) as f32 / rate as f32 * 1000.0;
    Ok(out)
}
