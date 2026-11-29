//! Repeats in continuous playing: when a riff is played round and round without stopping, find the
//! repeat length in bars (from per-bar pitch-class profiles and onset counts) and cut the passes.

use analyze::BeatGrid;
use analyze::chroma::{self, cosine};
use analyze::onset::Onset;

/// Returns (bars per pass, pass ranges in seconds) when at least two repeats are found.
pub fn split_repeats(x: &[f32], sr: u32, grid: &BeatGrid, onsets: &[Onset], start: f64, end: f64, max_bars: u32) -> Option<(u32, Vec<(f64, f64)>)> {
    let ch = chroma::chroma(x, sr);
    let bars = grid.bar_lines(start, end);
    let bars: Vec<f64> = bars.into_iter().filter(|&b| b >= start - grid.period * 0.5 && b <= end + grid.period * 0.5).collect();
    if bars.len() < 3 {
        return None;
    }
    let nb = bars.len() - 1;
    let prof: Vec<[f32; 12]> = (0..nb).map(|i| ch.mean(bars[i], bars[i + 1]).0).collect();
    let cnt: Vec<f32> = (0..nb).map(|i| onsets.iter().filter(|o| o.time >= bars[i] - 0.03 && o.time < bars[i + 1] - 0.03).count() as f32).collect();
    let mut best: Option<(u32, f32)> = None;
    for l in 1..=(max_bars as usize).min(nb / 2) {
        let mut s = 0.0;
        let mut k = 0.0;
        for i in 0..nb - l {
            let c = cosine(&prof[i], &prof[i + l]);
            let r = 1.0 - (cnt[i] - cnt[i + l]).abs() / cnt[i].max(cnt[i + l]).max(1.0);
            s += 0.7 * c + 0.3 * r;
            k += 1.0;
        }
        let score = s / k;
        // prefer the shortest period that is (nearly) as good as the best
        match best {
            None => best = Some((l as u32, score)),
            Some((_, bs)) if score > bs + 0.03 => best = Some((l as u32, score)),
            _ => {}
        }
    }
    let (l, score) = best?;
    if score < 0.85 {
        return None;
    }
    let l = l as usize;
    let ranges: Vec<(f64, f64)> = (0..nb / l).map(|p| (bars[p * l], bars[(p + 1) * l])).collect();
    if ranges.len() < 2 {
        return None;
    }
    Some((l as u32, ranges))
}
