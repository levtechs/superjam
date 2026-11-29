//! A loop-ready clip: exactly N bars at the grid tempo, starting just before bar one, with the
//! ringing after the last bar wrapped into the start so the loop does not cut notes off.

use analyze::BeatGrid;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct LoopParams {
    /// The loop starts this long before the bar line (keeps the pick noise of a downbeat).
    pub pre_s: f64,
    /// Fade-in of the first samples (they also hold the end of whatever rang before bar one).
    pub fade_in_s: f64,
    /// Longest ringing tail wrapped into the start.
    pub max_tail_s: f64,
    /// Fade at the end of the wrapped tail.
    pub tail_fade_s: f64,
}

impl Default for LoopParams {
    fn default() -> Self {
        LoopParams { pre_s: 0.01, fade_in_s: 0.004, max_tail_s: 2.0, tail_fade_s: 0.05 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoopClip {
    #[serde(skip)]
    pub audio: Vec<f32>,
    pub sr: u32,
    pub bpm: f64,
    pub beats_per_bar: u32,
    pub bars: u32,
    /// Length in samples: exactly `bars` bars at `bpm` (rounded to a sample).
    pub length: usize,
    /// Where bar one lies in the clip (samples).
    pub bar_one_offset: usize,
    /// Seconds of tail wrapped into the start.
    pub tail_s: f64,
}

/// Cuts `bars` bars starting at bar `bar_start` (grid bar index) out of `x`. `attacks` are onset
/// times in `x` (seconds); the wrapped tail stops before the next attack after the loop.
pub fn make_loop(x: &[f32], sr: u32, grid: &BeatGrid, bar_start: i64, bars: u32, attacks: &[f64], p: &LoopParams) -> LoopClip {
    let srf = sr as f64;
    let bpb = grid.beats_per_bar;
    let bpm = 60.0 / grid.period;
    let len = (bars as f64 * bpb as f64 * grid.period * srf).round() as usize;
    let bar_t = grid.time_of(bar_start as f64 * bpb as f64);
    let pre = (p.pre_s * srf).round() as usize;
    let s = (bar_t * srf).round() as i64 - pre as i64;
    let get = |i: i64| if i >= 0 && (i as usize) < x.len() { x[i as usize] } else { 0.0 };
    let fin = ((p.fade_in_s * srf) as usize).max(1);
    let mut audio: Vec<f32> = (0..len as i64)
        .map(|n| {
            let g = if (n as usize) < fin { n as f32 / fin as f32 } else { 1.0 };
            g * get(s + n)
        })
        .collect();
    // tail: from the loop end until just before the next attack (or decay / max)
    let end_t = (s + len as i64) as f64 / srf;
    let next = attacks.iter().copied().find(|&a| a > end_t + 0.001).unwrap_or(f64::INFINITY);
    let tail_t = (next - 0.002 - end_t).min(p.max_tail_s).min((x.len() as f64 / srf - end_t).max(0.0)).max(0.0);
    let tn = (tail_t * srf) as usize;
    let fade = ((p.tail_fade_s * srf) as usize).min(tn).max(1);
    for n in 0..tn {
        let g = if n + fade >= tn { (tn - n) as f32 / fade as f32 } else { 1.0 };
        audio[n % len.max(1)] += g * get(s + len as i64 + n as i64);
    }
    LoopClip { audio, sr, bpm, beats_per_bar: bpb, bars, length: len, bar_one_offset: pre, tail_s: tail_t }
}
