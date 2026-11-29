//! Way 2: the recorded line one octave lower, offline, pitch-synchronously.
//!
//! Two steps. (1) Play the take at half speed (a clean 2x band-limited upsampling read as the
//! original rate): every frequency halves, including the guitar's pickup resonance and pick
//! comb, which lands them about where a bass's sit; the performance is twice as long. (2) Put
//! the timing back with pitch-synchronous overlap-add (PSOLA): grains two periods long, centred
//! on the waveform's peaks, are laid out at the slowed period while the read position runs at
//! double speed. Grains always overlap by half and are peak-aligned, so the pitch is steady with
//! no grain warble, and note starts, lengths and loudness follow the player exactly.

use crate::dsp::Biquad;
use analyze::notes::{PitchParams, PitchTrack, pitch_track};

/// Pitch track tuned for a guitar line that is about to be shifted.
pub fn track(x: &[f32], sr: u32) -> PitchTrack {
    let p = PitchParams { min_hz: 60.0, max_hz: 1000.0, threshold: 0.2, window_s: 0.035, hop_s: 0.005, gate_db: -55.0 };
    pitch_track(x, sr, &p)
}

/// Half-speed copy: 2x upsampling with a windowed-sinc half-band filter.
fn half_speed(x: &[f32]) -> Vec<f32> {
    const TAPS: i32 = 24;
    let h: Vec<f32> = (0..2 * TAPS)
        .map(|k| {
            let t = (k - TAPS) as f32 + 0.5;
            let w = 0.5 + 0.5 * (std::f32::consts::PI * t / (TAPS as f32 + 0.5)).cos();
            (std::f32::consts::PI * t).sin() / (std::f32::consts::PI * t) * w
        })
        .collect();
    let n = x.len();
    let mut y = vec![0.0f32; 2 * n];
    for i in 0..n {
        y[2 * i] = x[i];
        let mut acc = 0.0;
        for (k, hk) in h.iter().enumerate() {
            let j = i as i64 + k as i64 - TAPS as i64 + 1;
            if j >= 0 && (j as usize) < n {
                acc += hk * x[j as usize];
            }
        }
        y[2 * i + 1] = acc;
    }
    y
}

/// Period in samples of the slowed signal at slowed sample `k`, or 0 when unvoiced.
fn period_at(tr: &PitchTrack, sr: u32, k: usize) -> f32 {
    if tr.f0.is_empty() {
        return 0.0;
    }
    let t = k as f64 / 2.0 / sr as f64;
    let t0 = tr.times[0];
    let i = (((t - t0) / tr.hop_s).round().max(0.0) as usize).min(tr.f0.len() - 1);
    let f = tr.f0[i];
    if f > 0.0 && tr.clarity[i] > 0.5 { 2.0 * sr as f32 / f } else { 0.0 }
}

/// Pitch marks on the slowed signal: peaks a period apart where voiced, a fixed step elsewhere.
fn marks(y: &[f32], tr: &PitchTrack, sr: u32) -> (Vec<usize>, Vec<f32>) {
    let mut lp1 = Biquad::lowpass(sr as f32, 260.0, 0.6);
    let mut lp2 = Biquad::lowpass(sr as f32, 260.0, 0.6);
    let yl: Vec<f32> = y.iter().map(|&v| lp2.tick(lp1.tick(v))).collect();
    let unvoiced = (0.004 * sr as f32) * 2.0;
    let mut m = vec![];
    let mut per = vec![];
    let last = y.len().saturating_sub(1);
    let mut k = 0usize;
    let mut prev_voiced = false;
    while k < y.len() {
        let p = period_at(tr, sr, k);
        if p > 0.0 {
            let (lo, hi) = match (prev_voiced, m.last()) {
                // continue the chain: the next peak about one period on
                (true, Some(&prev)) => ((prev as f32 + 0.8 * p) as usize, (prev as f32 + 1.2 * p) as usize),
                // first mark of a voiced stretch: the biggest peak within one period
                _ => (k, (k as f32 + p) as usize),
            };
            let (lo, hi) = (lo.min(last), hi.min(last));
            let best = (lo..=hi.max(lo)).max_by(|&a, &b| yl[a].total_cmp(&yl[b])).unwrap_or(lo);
            if m.last().is_some_and(|&l| best <= l) {
                break;
            }
            m.push(best);
            per.push(p);
            prev_voiced = true;
            k = best + 1;
        } else {
            let next = m.last().map(|&l| l + unvoiced as usize).unwrap_or(k).max(k);
            m.push(next);
            per.push(unvoiced);
            prev_voiced = false;
            k = next + 1;
        }
    }
    (m, per)
}

/// One octave down, same length and timing as the input.
pub fn octave_down(x: &[f32], sr: u32) -> Vec<f32> {
    let tr = track(x, sr);
    octave_down_with(x, sr, &tr)
}

pub fn octave_down_with(x: &[f32], sr: u32, tr: &PitchTrack) -> Vec<f32> {
    let y = half_speed(x);
    let (m, per) = marks(&y, tr, sr);
    let n = x.len();
    let mut out = vec![0.0f32; n];
    let mut wsum = vec![0.0f32; n];
    if m.is_empty() {
        return out;
    }
    let mut t_o = 0.0f64;
    let mut ki = 0usize;
    while (t_o as usize) < n {
        let t_i = 2.0 * t_o;
        while ki + 1 < m.len() && (m[ki + 1] as f64) <= t_i {
            ki += 1;
        }
        // nearest mark
        let k = if ki + 1 < m.len() && (m[ki + 1] as f64 - t_i) < (t_i - m[ki] as f64) { ki + 1 } else { ki };
        let p = per[k].max(16.0);
        let half = p as i64;
        let c = m[k] as i64;
        let o = t_o as i64;
        for j in -half..=half {
            let src = c + j;
            let dst = o + j;
            if src < 0 || src as usize >= y.len() || dst < 0 || dst as usize >= n {
                continue;
            }
            let w = 0.5 + 0.5 * (std::f32::consts::PI * j as f32 / p).cos();
            out[dst as usize] += w * y[src as usize];
            wsum[dst as usize] += w;
        }
        t_o += p as f64;
    }
    for (o, w) in out.iter_mut().zip(&wsum) {
        *o /= w.max(0.5);
    }
    out
}
