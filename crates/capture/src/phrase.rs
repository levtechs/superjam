//! Phrases: the tape cut where the playing stops.
//!
//! A phrase is a run of onsets with no gap longer than `max_gap_s`, where in addition the level in
//! the gap fell well below the phrase (a held chord ringing through a long gap does not split).
//! The phrase end is where the last note has decayed into the floor (capped at `max_tail_s`).

use analyze::onset::{self, Onset, OnsetParams};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Phrase {
    /// Seconds from the start of the analysed buffer (a little before the first attack).
    pub start: f64,
    /// Seconds; where the last note has decayed (or the next phrase starts).
    pub end: f64,
    /// First and last onset times.
    pub first_onset: f64,
    pub last_onset: f64,
    pub onsets: usize,
    /// RMS loudness over the phrase, dBFS.
    pub loudness_db: f32,
    /// Peak sample level, dBFS.
    pub peak_db: f32,
}

impl Phrase {
    pub fn len(&self) -> f64 {
        self.end - self.start
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PhraseParams {
    /// Silence (no onsets) longer than this ends a phrase...
    pub max_gap_s: f64,
    /// ...if the level in the gap dropped this far below the phrase's attack level.
    pub gap_drop_db: f32,
    /// Seconds kept before the first attack.
    pub pre_roll_s: f64,
    /// The release ends where the level falls below max(floor + 10 dB, peak - this).
    pub release_db: f32,
    pub max_tail_s: f64,
    /// Phrases with fewer onsets than this are dropped (a stray knock).
    pub min_onsets: usize,
    pub onset: OnsetParams,
}

impl Default for PhraseParams {
    fn default() -> Self {
        PhraseParams {
            max_gap_s: 1.0,
            gap_drop_db: 18.0,
            pre_roll_s: 0.03,
            release_db: 40.0,
            max_tail_s: 2.5,
            min_onsets: 2,
            onset: OnsetParams::guitar(),
        }
    }
}

/// 10 ms RMS envelope in dBFS.
pub fn envelope_db(x: &[f32], sr: u32, frame_s: f64) -> Vec<f32> {
    let n = ((sr as f64 * frame_s) as usize).max(1);
    x.chunks(n)
        .map(|c| {
            let e = c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32;
            10.0 * (e + 1e-12).log10()
        })
        .collect()
}

pub fn phrases(x: &[f32], sr: u32, p: &PhraseParams) -> Vec<Phrase> {
    let ons = onset::onsets_with(x, sr, &p.onset);
    phrases_from(x, sr, &ons, p)
}

pub fn phrases_from(x: &[f32], sr: u32, ons: &[Onset], p: &PhraseParams) -> Vec<Phrase> {
    if ons.is_empty() || x.is_empty() {
        return vec![];
    }
    let fs = 0.01;
    let env = envelope_db(x, sr, fs);
    let at = |t: f64| env[((t / fs) as usize).min(env.len() - 1)];
    let mut sorted = env.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let floor = sorted[sorted.len() / 10];
    // level just after an onset (attack level)
    let attack = |t: f64| {
        let i0 = (t / fs) as usize;
        (i0..(i0 + 8).min(env.len())).map(|i| env[i]).fold(-200.0f32, f32::max)
    };
    // group onsets
    let mut groups: Vec<Vec<Onset>> = vec![vec![ons[0]]];
    for w in ons.windows(2) {
        let (a, b) = (w[0], w[1]);
        let split = if b.time - a.time > p.max_gap_s {
            let g = groups.last().unwrap();
            let peak = g.iter().map(|o| attack(o.time)).fold(-200.0f32, f32::max);
            // minimum level in the gap
            let i0 = (a.time / fs) as usize + 1;
            let i1 = ((b.time / fs) as usize).min(env.len());
            let min_gap = (i0..i1).map(|i| env[i]).fold(0.0f32, f32::min);
            min_gap < peak - p.gap_drop_db || min_gap < floor + 6.0
        } else {
            false
        };
        if split {
            groups.push(vec![b]);
        } else {
            groups.last_mut().unwrap().push(b);
        }
    }
    let dur = x.len() as f64 / sr as f64;
    let mut out = vec![];
    for (gi, g) in groups.iter().enumerate() {
        if g.len() < p.min_onsets {
            continue;
        }
        let first = g[0].time;
        let last = g[g.len() - 1].time;
        let next_start = groups.get(gi + 1).map(|n| n[0].time - p.pre_roll_s).unwrap_or(dur);
        let peak = g.iter().map(|o| attack(o.time)).fold(-200.0f32, f32::max);
        let thr = (floor + 10.0).max(peak - p.release_db);
        let mut end = last;
        let lim = (last + p.max_tail_s).min(next_start).min(dur);
        // walk forward from the last attack until the level stays under the threshold
        let mut t = last + 0.05;
        end = end.max(t.min(lim));
        while t < lim {
            if at(t) > thr {
                end = t + fs;
            } else if t - end > 0.1 {
                break;
            }
            t += fs;
        }
        let end = end.min(lim).max(last + 0.05).min(dur);
        let start = (first - p.pre_roll_s).max(0.0);
        let s0 = (start * sr as f64) as usize;
        let s1 = ((end * sr as f64) as usize).min(x.len());
        let seg = &x[s0..s1];
        let rms = (seg.iter().map(|v| v * v).sum::<f32>() / seg.len().max(1) as f32).sqrt();
        let pk = seg.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        out.push(Phrase {
            start,
            end,
            first_onset: first,
            last_onset: last,
            onsets: g.len(),
            loudness_db: 20.0 * (rms + 1e-9).log10(),
            peak_db: 20.0 * (pk + 1e-9).log10(),
        });
    }
    out
}
