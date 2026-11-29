//! Rough selection: the player marks "about here"; snap it to phrase edges, then to bar lines when
//! a tempo exists.

use crate::phrase::Phrase;
use analyze::BeatGrid;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Selection {
    /// Snapped range, seconds (same time base as the phrases).
    pub start: f64,
    pub end: f64,
    /// Indices of the phrases covered.
    pub phrases: Vec<usize>,
    /// When a grid exists: the selection is `bars` whole bars starting at bar line `bar_start`
    /// (bar index on the grid, 0 = bar one); `start`/`end` are then the bar-line times.
    pub bar_start: Option<i64>,
    pub bars: Option<u32>,
}

/// Snaps a rough range. A phrase is included when the rough range covers its middle or at least
/// a third of it. Returns `None` if no phrase is touched.
pub fn snap(rough_start: f64, rough_end: f64, phrases: &[Phrase], grid: Option<&BeatGrid>) -> Option<Selection> {
    let (a, b) = if rough_start <= rough_end { (rough_start, rough_end) } else { (rough_end, rough_start) };
    let idx: Vec<usize> = phrases
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            let ov = (b.min(p.end) - a.max(p.start)).max(0.0);
            let mid = 0.5 * (p.start + p.end);
            (mid >= a && mid <= b) || ov >= p.len() / 3.0
        })
        .map(|(i, _)| i)
        .collect();
    let (first, last) = if idx.is_empty() {
        // nothing covered: take the nearest phrase to the middle of the rough range
        let m = 0.5 * (a + b);
        let i = (0..phrases.len()).min_by(|&i, &j| {
            let d = |p: &Phrase| if m < p.start { p.start - m } else if m > p.end { m - p.end } else { 0.0 };
            d(&phrases[i]).partial_cmp(&d(&phrases[j])).unwrap()
        })?;
        (i, i)
    } else {
        (idx[0], *idx.last().unwrap())
    };
    let ps = &phrases[first..=last];
    let mut sel = Selection {
        start: ps[0].start,
        end: ps[ps.len() - 1].end,
        phrases: (first..=last).collect(),
        bar_start: None,
        bars: None,
    };
    if let Some(g) = grid {
        let bpb = g.beats_per_bar as f64;
        // first attack may be up to half a beat early (a push) and still belong to the bar
        let fb = g.beat_of(ps[0].first_onset);
        let bar0 = ((fb + 0.5) / bpb).floor() as i64;
        // last attack: the bar that contains it (half a beat late still counts as that bar)
        let lb = g.beat_of(ps[ps.len() - 1].last_onset);
        let bar1 = ((lb - 0.5) / bpb).floor() as i64 + 1;
        let bars = (bar1 - bar0).max(1) as u32;
        sel.bar_start = Some(bar0);
        sel.bars = Some(bars);
        sel.start = g.time_of(bar0 as f64 * bpb);
        sel.end = g.time_of((bar0 + bars as i64) as f64 * bpb);
    }
    Some(sel)
}
