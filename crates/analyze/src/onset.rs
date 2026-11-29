//! Onset detection: spectral change peaks (log-magnitude "superflux" with a frequency max filter,
//! which suppresses vibrato and slow pitch glides), then adaptive peak picking.

use crate::dsp::{self, Spectrogram};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Onset {
    /// Seconds from the start of the buffer.
    pub time: f64,
    /// 0..1, relative to the strongest onset in the buffer.
    pub strength: f32,
}

/// The onset novelty curve (spectral change per frame). Tempo analysis works on this.
#[derive(Debug, Clone)]
pub struct Novelty {
    pub values: Vec<f32>,
    /// Frames per second.
    pub fps: f64,
    /// Per-frame signal level in dBFS (for gating).
    pub level_db: Vec<f32>,
}

#[derive(Debug, Clone, Copy)]
pub struct OnsetParams {
    /// Analysis window in seconds.
    pub window_s: f32,
    /// Hop in seconds.
    pub hop_s: f32,
    /// Frame lag for the difference (frames).
    pub lag: usize,
    /// Threshold above the local mean, in units of the curve's standard deviation.
    pub delta: f32,
    /// Minimum time between onsets.
    pub min_gap_s: f32,
    /// Frames quieter than this (dBFS) cannot hold an onset.
    pub gate_db: f32,
    /// Constant subtracted from peak times to correct the detector's latency.
    pub latency_s: f32,
}

impl OnsetParams {
    /// Plucked / strummed guitar (sharp attacks).
    pub fn guitar() -> Self {
        OnsetParams {
            window_s: 0.02,
            hop_s: 0.005,
            lag: 2,
            delta: 0.35,
            min_gap_s: 0.045,
            gate_db: -55.0,
            latency_s: 0.0,
        }
    }
    /// Voice and hummed lines (soft attacks, longer gaps).
    pub fn voice() -> Self {
        OnsetParams {
            window_s: 0.04,
            hop_s: 0.005,
            lag: 4,
            delta: 0.5,
            min_gap_s: 0.09,
            gate_db: -50.0,
            latency_s: 0.0,
        }
    }
}

impl Default for OnsetParams {
    fn default() -> Self {
        Self::guitar()
    }
}

pub fn novelty(x: &[f32], sr: u32, p: &OnsetParams) -> Novelty {
    let hop = ((sr as f32 * p.hop_s).round() as usize).max(1);
    let n_fft = dsp::fft_size(sr, p.window_s);
    let spec = Spectrogram::new(x, sr, n_fft, hop);
    let max_bin = ((16000.0 / spec.sr * n_fft as f32) as usize).min(n_fft / 2);
    let min_bin = ((30.0 / spec.sr * n_fft as f32) as usize).max(1);
    let logs: Vec<Vec<f32>> = spec
        .frames
        .iter()
        .map(|f| f[min_bin..max_bin].iter().map(|m| (1.0 + 100.0 * m).ln()).collect())
        .collect();
    let nb = max_bin - min_bin;
    let mut values = vec![0.0f32; logs.len()];
    for f in p.lag..logs.len() {
        let prev = &logs[f - p.lag];
        let cur = &logs[f];
        let mut s = 0.0;
        for k in 0..nb {
            let a = if k > 0 { prev[k - 1] } else { prev[k] };
            let c = if k + 1 < nb { prev[k + 1] } else { prev[k] };
            let m = prev[k].max(a).max(c);
            let d = cur[k] - m;
            if d > 0.0 {
                s += d;
            }
        }
        values[f] = s / nb as f32;
    }
    let level_db = (0..logs.len())
        .map(|f| {
            let a = (f * hop).saturating_sub(n_fft / 2);
            let b = (f * hop + n_fft / 2).min(x.len());
            if a >= b { -120.0 } else { dsp::db(dsp::rms(&x[a..b])) }
        })
        .collect();
    Novelty { values, fps: sr as f64 / hop as f64, level_db }
}

pub fn pick(nov: &Novelty, p: &OnsetParams) -> Vec<Onset> {
    let v = &nov.values;
    let n = v.len();
    if n < 3 {
        return vec![];
    }
    let mean = v.iter().sum::<f32>() / n as f32;
    let std = (v.iter().map(|a| (a - mean) * (a - mean)).sum::<f32>() / n as f32).sqrt().max(1e-9);
    let fps = nov.fps as f32;
    let w = ((0.03 * fps) as usize).max(1);
    let pre = (0.1 * fps) as usize;
    let post = (0.05 * fps) as usize;
    let mut pre_sum = vec![0.0f64; n + 1];
    for i in 0..n {
        pre_sum[i + 1] = pre_sum[i] + v[i] as f64;
    }
    let min_gap = (p.min_gap_s * fps) as usize;
    let mut out: Vec<(usize, f32)> = Vec::new();
    for f in 1..n - 1 {
        if nov.level_db[f] < p.gate_db {
            continue;
        }
        let a = f.saturating_sub(w);
        let b = (f + w + 1).min(n);
        if v[a..b].iter().any(|&o| o > v[f]) {
            continue;
        }
        let la = f.saturating_sub(pre);
        let lb = (f + post + 1).min(n);
        let local = ((pre_sum[lb] - pre_sum[la]) / (lb - la) as f64) as f32;
        if v[f] < local + p.delta * std {
            continue;
        }
        if let Some(last) = out.last_mut() {
            if f - last.0 < min_gap {
                if v[f] > last.1 {
                    *last = (f, v[f]);
                }
                continue;
            }
        }
        out.push((f, v[f]));
    }
    let maxv = out.iter().map(|o| o.1).fold(1e-9f32, f32::max);
    out.iter()
        .map(|&(f, s)| {
            let off = dsp::parabolic(v[f - 1], v[f], v[(f + 1).min(n - 1)]);
            Onset {
                time: ((f as f32 + off) / fps - p.latency_s).max(0.0) as f64,
                strength: s / maxv,
            }
        })
        .collect()
}

/// Onsets with the guitar defaults.
pub fn onsets(x: &[f32], sr: u32) -> Vec<Onset> {
    onsets_with(x, sr, &OnsetParams::guitar())
}

pub fn onsets_with(x: &[f32], sr: u32, p: &OnsetParams) -> Vec<Onset> {
    pick(&novelty(x, sr, p), p)
}

/// Precision/recall/F of detected onset times against reference times within `window` seconds
/// (one-to-one greedy matching). Returns (precision, recall, f, mean signed error of matches).
pub fn evaluate(detected: &[f64], reference: &[f64], window: f64) -> (f64, f64, f64, f64) {
    let mut used = vec![false; detected.len()];
    let mut hits = 0usize;
    let mut err = 0.0;
    for &r in reference {
        let mut best: Option<(usize, f64)> = None;
        for (i, &d) in detected.iter().enumerate() {
            if used[i] {
                continue;
            }
            let e = (d - r).abs();
            if e <= window && best.is_none_or(|b| e < b.1) {
                best = Some((i, e));
            }
        }
        if let Some((i, _)) = best {
            used[i] = true;
            hits += 1;
            err += detected[i] - r;
        }
    }
    let p = if detected.is_empty() { 0.0 } else { hits as f64 / detected.len() as f64 };
    let r = if reference.is_empty() { 1.0 } else { hits as f64 / reference.len() as f64 };
    let f = if p + r > 0.0 { 2.0 * p * r / (p + r) } else { 0.0 };
    (p, r, f, if hits > 0 { err / hits as f64 } else { 0.0 })
}
