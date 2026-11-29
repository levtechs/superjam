//! "Keep": from a rough selection on the tape to a loop-ready clip.
//!
//! snap to phrases -> read the audio (tempo, key, chords, onsets) -> snap to bar lines ->
//! tighten markers -> offline render -> loop clip.  All of it is timed.

use crate::loopclip::{LoopClip, LoopParams, make_loop};
use crate::phrase::Phrase;
use crate::select::{Selection, snap};
use crate::tighten::{self, Rendered, TightenParams, TightenPlan};
use analyze::{AnalyzeOptions, Analysis, Tracker};
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct KeepOptions {
    pub analyze: AnalyzeOptions,
    pub tighten: TightenParams,
    /// Skip tightening (keep as played).
    pub tighten_on: bool,
    pub loop_params: LoopParams,
    /// Audio kept after the selection end (ringing) for the loop tail.
    pub tail_s: f64,
    /// A moment (seconds into `x`) known to be a bar line, when a beat was
    /// sounding while this was played. Bar one is then the beat nearest to a
    /// whole number of bars from it, and not guessed from the playing.
    pub bar_line_hint: Option<f64>,
    /// A moment (seconds into `x`) that is beat one of a bar, exactly: the
    /// beats are moved so that one falls on it. For a phrase played alone,
    /// whose first note is taken as bar one when the beat was found half a
    /// beat off.
    pub bar_one_at: Option<f64>,
}

impl Default for KeepOptions {
    fn default() -> Self {
        KeepOptions {
            analyze: AnalyzeOptions::default(),
            tighten: TightenParams::default(),
            tighten_on: true,
            loop_params: LoopParams::default(),
            tail_s: 2.0,
            bar_line_hint: None,
            bar_one_at: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KeepTimings {
    pub analyze_ms: f64,
    pub plan_ms: f64,
    pub render_ms: f64,
    pub loop_ms: f64,
    pub total_ms: f64,
}

pub struct Kept {
    /// Where the kept audio starts in the caller's buffer (seconds).
    pub offset: f64,
    /// The as-played slice (selection plus tail), untouched.
    pub audio: Vec<f32>,
    /// Selection in slice time.
    pub selection: Selection,
    pub analysis: Analysis,
    pub plan: Option<TightenPlan>,
    pub rendered: Option<Rendered>,
    pub loop_clip: Option<LoopClip>,
    pub timings: KeepTimings,
}

/// `x` is a tape snapshot (or any buffer), `phrases` its phrases, `rough` the player's rough range
/// in the same time base.
pub fn keep(x: &[f32], sr: u32, rough: (f64, f64), phrases: &[Phrase], opts: &KeepOptions, tracker: Option<&mut Tracker>) -> anyhow::Result<Kept> {
    let t_all = Instant::now();
    let sel0 = snap(rough.0, rough.1, phrases, None).ok_or_else(|| anyhow::anyhow!("no phrase in the selection"))?;
    let srf = sr as f64;
    // slice: from a beat before the phrase (for a pickup or an early downbeat) to the tail
    let a = (sel0.start - 0.5).max(0.0);
    let b = (sel0.end + opts.tail_s).min(x.len() as f64 / srf);
    let (ia, ib) = ((a * srf) as usize, (b * srf) as usize);
    let audio = x[ia..ib].to_vec();
    let offset = ia as f64 / srf;
    let local: Vec<Phrase> = sel0
        .phrases
        .iter()
        .map(|&i| {
            let mut p = phrases[i];
            p.start -= offset;
            p.end -= offset;
            p.first_onset -= offset;
            p.last_onset -= offset;
            p
        })
        .collect();
    let t = Instant::now();
    let mut analysis = analyze::analyze_full(&audio, sr, &opts.analyze, tracker);
    if let (Some(g), Some(hint)) = (analysis.grid.as_mut(), opts.bar_line_hint) {
        // Beats from the grid's present bar one to the known bar line; the
        // nearest whole beat becomes a bar line.
        let k = g.beat_of(hint - offset).round() as i64;
        let bpb = g.beats_per_bar.max(1) as i64;
        g.downbeat = (g.downbeat as i64 + k).rem_euclid(bpb) as usize;
    }
    if let (Some(g), Some(at)) = (analysis.grid.as_mut(), opts.bar_one_at) {
        let kf = g.beat_of(at - offset);
        let k = kf.round();
        let shift = (kf - k) * g.period;
        for b in g.beats.iter_mut() {
            *b += shift;
        }
        g.t0 += shift;
        let bpb = g.beats_per_bar.max(1) as i64;
        g.downbeat = (g.downbeat as i64 + k as i64).rem_euclid(bpb) as usize;
    }
    let analyze_ms = t.elapsed().as_secs_f64() * 1e3;
    let mut sel = snap(local[0].start, local[local.len() - 1].end, &local, analysis.grid.as_ref()).unwrap();
    sel.phrases = sel0.phrases.clone();
    let mut timings = KeepTimings { analyze_ms, ..Default::default() };
    let (mut plan, mut rendered, mut lp) = (None, None, None);
    if let Some(g) = &analysis.grid {
        let t = Instant::now();
        let ons: Vec<_> = analysis.onsets.iter().copied().filter(|o| o.time >= sel.start - 0.25 * g.period).collect();
        let pl = tighten::plan(&ons, g, sr, audio.len(), &opts.tighten);
        timings.plan_ms = t.elapsed().as_secs_f64() * 1e3;
        let t = Instant::now();
        let r = if opts.tighten_on { tighten::render(&audio, &pl) } else { Rendered { audio: audio.clone(), joins: vec![], knots: vec![(0.0, 0.0), (audio.len() as f64, audio.len() as f64)] } };
        timings.render_ms = t.elapsed().as_secs_f64() * 1e3;
        let t = Instant::now();
        let attacks: Vec<f64> = if opts.tighten_on { pl.markers.iter().map(|m| m.target).collect() } else { analysis.onsets.iter().map(|o| o.time).collect() };
        lp = Some(make_loop(&r.audio, sr, g, sel.bar_start.unwrap_or(0), sel.bars.unwrap_or(1), &attacks, &opts.loop_params));
        timings.loop_ms = t.elapsed().as_secs_f64() * 1e3;
        plan = Some(pl);
        rendered = Some(r);
    }
    timings.total_ms = t_all.elapsed().as_secs_f64() * 1e3;
    Ok(Kept { offset, audio, selection: sel, analysis, plan, rendered, loop_clip: lp, timings })
}
