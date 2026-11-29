//! Single-line notes: YIN pitch tracking (FFT-based difference function) turned into notes,
//! split at pitch changes, gaps and re-plucks (onsets on the same pitch).

use crate::dsp;
use crate::onset::Onset;
use rustfft::{FftPlanner, num_complex::Complex32};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct PitchTrack {
    pub times: Vec<f64>,
    /// Hz; 0 when unvoiced.
    pub f0: Vec<f32>,
    /// 0..1 periodicity (1 - YIN dip).
    pub clarity: Vec<f32>,
    pub level_db: Vec<f32>,
    pub hop_s: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct PitchParams {
    pub min_hz: f32,
    pub max_hz: f32,
    pub threshold: f32,
    pub window_s: f32,
    pub hop_s: f32,
    pub gate_db: f32,
}

impl Default for PitchParams {
    fn default() -> Self {
        PitchParams { min_hz: 70.0, max_hz: 1300.0, threshold: 0.15, window_s: 0.04, hop_s: 0.01, gate_db: -50.0 }
    }
}

pub fn pitch_track(x: &[f32], sr: u32, p: &PitchParams) -> PitchTrack {
    let srf = sr as f32;
    let max_lag = (srf / p.min_hz).ceil() as usize;
    let min_lag = (srf / p.max_hz).floor().max(2.0) as usize;
    let w = ((srf * p.window_s) as usize).max(max_lag + 16);
    let n = w + max_lag;
    let nfft = (2 * n).next_power_of_two();
    let hop = ((srf * p.hop_s) as usize).max(1);
    let mut planner = FftPlanner::<f32>::new();
    let fwd = planner.plan_fft_forward(nfft);
    let inv = planner.plan_fft_inverse(nfft);
    let mut times = vec![];
    let mut f0 = vec![];
    let mut clarity = vec![];
    let mut level_db = vec![];
    let mut a = vec![Complex32::new(0.0, 0.0); nfft];
    let mut b = vec![Complex32::new(0.0, 0.0); nfft];
    let mut d = vec![0.0f32; max_lag + 1];
    let mut start = 0usize;
    // global level reference for the relative gate
    let peak_db = dsp::db(x.iter().fold(0.0f32, |m, v| m.max(v.abs())));
    while start + n <= x.len() {
        let frame = &x[start..start + n];
        let lvl = dsp::db(dsp::rms(&frame[..w]));
        times.push((start + w / 2) as f64 / sr as f64);
        level_db.push(lvl);
        if lvl < p.gate_db || lvl < peak_db - 45.0 {
            f0.push(0.0);
            clarity.push(0.0);
            start += hop;
            continue;
        }
        // r(tau) = sum_{j<w} x[j] x[j+tau]  via FFT cross-correlation of x[0..w] and x[0..n]
        for i in 0..nfft {
            a[i] = Complex32::new(if i < w { frame[i] } else { 0.0 }, 0.0);
            b[i] = Complex32::new(if i < n { frame[i] } else { 0.0 }, 0.0);
        }
        fwd.process(&mut a);
        fwd.process(&mut b);
        for i in 0..nfft {
            a[i] = a[i].conj() * b[i];
        }
        inv.process(&mut a);
        let scale = 1.0 / nfft as f32;
        // energies of windows starting at tau
        let mut e = vec![0.0f32; max_lag + 1];
        let mut s: f32 = frame[..w].iter().map(|v| v * v).sum();
        e[0] = s;
        for tau in 1..=max_lag {
            s += frame[tau + w - 1] * frame[tau + w - 1] - frame[tau - 1] * frame[tau - 1];
            e[tau] = s;
        }
        d[0] = 0.0;
        let mut cum = 0.0f32;
        let mut dn = vec![1.0f32; max_lag + 1];
        for tau in 1..=max_lag {
            d[tau] = (e[0] + e[tau] - 2.0 * a[tau].re * scale).max(0.0);
            cum += d[tau];
            dn[tau] = if cum > 0.0 { d[tau] * tau as f32 / cum } else { 1.0 };
        }
        let mut tau_sel = None;
        let mut tau = min_lag;
        while tau < max_lag {
            if dn[tau] < p.threshold {
                while tau + 1 < max_lag && dn[tau + 1] < dn[tau] {
                    tau += 1;
                }
                tau_sel = Some(tau);
                break;
            }
            tau += 1;
        }
        if tau_sel.is_none() {
            let (mi, mv) = (min_lag..max_lag).fold((min_lag, f32::MAX), |acc, t| if dn[t] < acc.1 { (t, dn[t]) } else { acc });
            if mv < 0.3 {
                tau_sel = Some(mi);
            }
        }
        match tau_sel {
            Some(t) if t > min_lag && t < max_lag => {
                let off = dsp::parabolic(dn[t - 1], dn[t], dn[t + 1]);
                f0.push(srf / (t as f32 + off));
                clarity.push((1.0 - dn[t]).clamp(0.0, 1.0));
            }
            _ => {
                f0.push(0.0);
                clarity.push(0.0);
            }
        }
        start += hop;
    }
    PitchTrack { times, f0, clarity, level_db, hop_s: hop as f64 / sr as f64 }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub start: f64,
    pub length: f64,
    pub midi: u8,
    /// Mean deviation from the equal-tempered pitch, cents.
    pub cents: f32,
    /// Peak level of the note, dBFS.
    pub level_db: f32,
}

/// Notes of a single-line part. `onsets` (optional) splits repeated notes of the same pitch.
pub fn notes(x: &[f32], sr: u32, onsets: &[Onset]) -> Vec<Note> {
    let tr = pitch_track(x, sr, &PitchParams::default());
    notes_from_track(&tr, onsets)
}

pub fn notes_from_track(tr: &PitchTrack, onsets: &[Onset]) -> Vec<Note> {
    let n = tr.f0.len();
    let midi: Vec<f32> = tr.f0.iter().map(|&f| if f > 0.0 { dsp::hz_to_midi(f) } else { 0.0 }).collect();
    // 5-frame median on voiced frames
    let sm: Vec<f32> = (0..n)
        .map(|i| {
            if midi[i] == 0.0 {
                return 0.0;
            }
            let mut v: Vec<f32> = (i.saturating_sub(2)..(i + 3).min(n)).filter(|&j| midi[j] > 0.0).map(|j| midi[j]).collect();
            dsp::median(&mut v)
        })
        .collect();
    let onset_frames: Vec<usize> =
        onsets.iter().map(|o| ((o.time - tr.times.first().copied().unwrap_or(0.0)) / tr.hop_s).round().max(0.0) as usize).collect();
    let mut out = vec![];
    let mut cur: Option<(usize, Vec<f32>)> = None;
    let mut unvoiced_run = 0;
    let mut dev_run = 0;
    let min_frames = (0.05 / tr.hop_s).ceil() as usize;
    let finish = |start: usize, vals: &Vec<f32>, end: usize, out: &mut Vec<Note>| {
        if end <= start || end - start < min_frames || vals.is_empty() {
            return;
        }
        let mut v = vals.clone();
        let m = dsp::median(&mut v);
        let r = m.round();
        let lvl = tr.level_db[start..end].iter().cloned().fold(-200.0f32, f32::max);
        out.push(Note {
            start: tr.times[start] - tr.hop_s * 2.0,
            length: (end - start) as f64 * tr.hop_s,
            midi: r.clamp(0.0, 127.0) as u8,
            cents: (m - r) * 100.0,
            level_db: lvl,
        });
    };
    for i in 0..n {
        let v = sm[i];
        let is_onset = onset_frames.iter().any(|&f| f + 1 >= i && f <= i + 1);
        match &mut cur {
            None => {
                if v > 0.0 {
                    cur = Some((i, vec![v]));
                    unvoiced_run = 0;
                    dev_run = 0;
                }
            }
            Some((start, vals)) => {
                if v == 0.0 {
                    unvoiced_run += 1;
                    if unvoiced_run >= 3 {
                        let (s, vv) = cur.take().unwrap();
                        finish(s, &vv, i + 1 - unvoiced_run, &mut out);
                    }
                    continue;
                }
                unvoiced_run = 0;
                let mut tmp = vals.clone();
                let med = dsp::median(&mut tmp);
                let start_v = *start;
                if (v - med).abs() > 0.7 {
                    dev_run += 1;
                    if dev_run >= 3 {
                        let split = i + 1 - dev_run;
                        let keep: Vec<f32> = vals[..vals.len().saturating_sub(dev_run - 1)].to_vec();
                        finish(start_v, &keep, split, &mut out);
                        cur = Some((split, sm[split..=i].iter().cloned().filter(|&x| x > 0.0).collect()));
                        dev_run = 0;
                    } else {
                        vals.push(v);
                    }
                } else {
                    dev_run = 0;
                    if is_onset && i - start_v >= min_frames + 2 {
                        let vv = vals.clone();
                        finish(start_v, &vv, i.saturating_sub(1), &mut out);
                        cur = Some((i, vec![v]));
                    } else {
                        vals.push(v);
                    }
                }
            }
        }
    }
    if let Some((s, vv)) = cur {
        finish(s, &vv, n, &mut out);
    }
    // de-duplicate onset-split fragments that start within one frame of each other
    out.dedup_by(|b, a| (b.start - a.start).abs() < 0.015);
    out
}

/// Standard-tuning guitar position (string 6 = low E, fret) with the lowest fret, frets 0..=15.
pub fn guitar_position(midi: u8) -> Option<(u8, u8)> {
    const OPEN: [(u8, u8); 6] = [(6, 40), (5, 45), (4, 50), (3, 55), (2, 59), (1, 64)];
    let mut best: Option<(u8, u8)> = None;
    for (s, open) in OPEN {
        if midi >= open && midi - open <= 15 {
            let fret = midi - open;
            if best.is_none_or(|b| fret < b.1) {
                best = Some((s, fret));
            }
        }
    }
    best
}
