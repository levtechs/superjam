//! `analyze`: audio in, facts out. Everything here runs offline (never on the audio thread) on mono
//! `&[f32]` plus a sample rate.
//!
//! - [`onset`]: note onsets (time, strength), tuned for plucked guitar and voice.
//! - [`tempo`] / [`beat_grid`]: ranked tempo candidates, beats and bar one (in-house tracker, plus the
//!   `beat-this` model behind the `beat-this` feature).
//! - [`key`]: key with confidence. [`chords`]: one chord per beat or half bar, smoothed.
//! - [`notes`]: single-line notes from a pitch track.
//! - [`summary`]: compact plain text of all of the above, for an AI agent.
//! - [`sim`]: the simulated guitarist used by the tests (plucked-string synthesis with ground truth).

pub mod chords;
pub mod chroma;
pub mod dsp;
pub mod key;
pub mod notes;
pub mod onset;
pub mod sim;
pub mod summary;
pub mod tempo;
pub mod wav;

#[cfg(feature = "beat-this")]
pub mod beatthis;

/// The loaded pretrained beat tracker (uninhabited when the `beat-this` feature is off).
#[cfg(feature = "beat-this")]
pub type Tracker = beatthis::BeatThisTracker;
#[cfg(not(feature = "beat-this"))]
pub enum Tracker {}

use chords::{ChordParams, ChordSpan};
use key::KeyEstimate;
use notes::Note;
use onset::{Onset, OnsetParams};
use serde::{Deserialize, Serialize};
use tempo::{TempoCandidate, TempoParams};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeatMethod {
    /// Onset autocorrelation + dynamic-programming tracker (always available).
    InHouse,
    /// The `beat-this` model (needs the feature and the model files); falls back to in-house.
    BeatThis,
    /// The best measured combination (see docs/test-b-results.md).
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChordRate {
    Beat,
    HalfBar,
}

#[derive(Debug, Clone, Copy)]
pub struct AnalyzeOptions {
    pub beats_per_bar: u32,
    pub method: BeatMethod,
    pub chord_rate: ChordRate,
    pub onset: OnsetParams,
    pub tempo: TempoParams,
    pub chord: ChordParams,
    /// Force (Some) or auto-detect (None) whether the part is a single line.
    pub single_line: Option<bool>,
    /// A tempo already known (for example the transport's); the grid is then fitted to it.
    pub known_bpm: Option<f64>,
}

impl Default for AnalyzeOptions {
    fn default() -> Self {
        AnalyzeOptions {
            beats_per_bar: 4,
            method: BeatMethod::Auto,
            chord_rate: ChordRate::Beat,
            onset: OnsetParams::guitar(),
            tempo: TempoParams::default(),
            chord: ChordParams::default(),
            single_line: None,
            known_bpm: None,
        }
    }
}

/// Tempo, beats and bars.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeatGrid {
    pub bpm: f64,
    /// Ranked alternatives (the first is `bpm`); half and double time are always included.
    pub candidates: Vec<TempoCandidate>,
    /// Beat times as tracked (they follow the player's drift).
    pub beats: Vec<f64>,
    pub beats_per_bar: u32,
    /// Index into `beats` of the first downbeat ("bar one").
    pub downbeat: usize,
    /// Straight-line fit of the beats: beat k (counted from `beats[0]`) is at `t0 + k * period`.
    pub t0: f64,
    pub period: f64,
    pub method: String,
}

impl BeatGrid {
    /// A steady grid from a tempo and the time of bar one.
    pub fn steady(bpm: f64, bar_one: f64, beats_per_bar: u32, start: f64, end: f64) -> BeatGrid {
        let period = 60.0 / bpm;
        let k0 = ((start - bar_one) / period).floor() as i64;
        let k0 = k0 - k0.rem_euclid(beats_per_bar as i64);
        let k1 = ((end - bar_one) / period).ceil() as i64;
        let beats: Vec<f64> = (k0..=k1).map(|k| bar_one + k as f64 * period).collect();
        let downbeat = (-k0) as usize % beats_per_bar as usize;
        BeatGrid {
            bpm,
            candidates: vec![TempoCandidate { bpm, score: 1.0 }],
            t0: beats[0],
            period,
            beats,
            beats_per_bar,
            downbeat,
            method: "given".into(),
        }
    }
    pub fn bar_one(&self) -> f64 {
        self.beats.get(self.downbeat).copied().unwrap_or(self.t0)
    }
    /// Steady-grid time of a (fractional) beat position, where 0 = bar one.
    pub fn time_of(&self, beat: f64) -> f64 {
        self.t0 + (beat + self.downbeat as f64) * self.period
    }
    /// Fractional beat position of a time on the steady grid (0 = bar one).
    pub fn beat_of(&self, t: f64) -> f64 {
        (t - self.t0) / self.period - self.downbeat as f64
    }
    pub fn bar_seconds(&self) -> f64 {
        self.period * self.beats_per_bar as f64
    }
    /// Bar-line times on the steady grid covering [start, end].
    pub fn bar_lines(&self, start: f64, end: f64) -> Vec<f64> {
        let bpb = self.beats_per_bar as f64;
        let b0 = (self.beat_of(start) / bpb).floor() as i64;
        let b1 = (self.beat_of(end) / bpb).ceil() as i64;
        (b0..=b1).map(|b| self.time_of(b as f64 * bpb)).collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Analysis {
    pub duration: f64,
    pub sample_rate: u32,
    pub onsets: Vec<Onset>,
    pub grid: Option<BeatGrid>,
    pub key: KeyEstimate,
    pub chords: Vec<ChordSpan>,
    pub single_line: bool,
    pub notes: Vec<Note>,
}

/// Choose bar one: chords tend to change and accents tend to fall on downbeats, and a phrase usually
/// starts on bar one. Returns the phase (0..beats_per_bar) of the first downbeat in `beats`.
pub fn bar_one_phase(beats: &[f64], ch: &chroma::Chroma, onsets: &[Onset], bpb: u32) -> usize {
    let bpb = bpb.max(1) as usize;
    if beats.len() < 2 || bpb == 1 {
        return 0;
    }
    let period = (beats[beats.len() - 1] - beats[0]) / (beats.len() - 1) as f64;
    let mut seg: Vec<[f32; 12]> = vec![];
    for i in 0..beats.len() {
        let end = beats.get(i + 1).copied().unwrap_or(beats[i] + period);
        seg.push(ch.mean(beats[i], end).0);
    }
    let change: Vec<f32> =
        (0..beats.len()).map(|i| if i == 0 { 0.0 } else { 1.0 - chroma::cosine(&seg[i - 1], &seg[i]) }).collect();
    let accent: Vec<f32> = beats
        .iter()
        .map(|&b| onsets.iter().filter(|o| (o.time - b).abs() < 0.07).map(|o| o.strength).fold(0.0, f32::max))
        .collect();
    let first_onset = onsets.iter().find(|o| o.strength > 0.2).map(|o| o.time);
    let first_phase = first_onset.map(|t| {
        let i = (0..beats.len())
            .min_by(|&a, &b| (beats[a] - t).abs().partial_cmp(&(beats[b] - t).abs()).unwrap())
            .unwrap();
        i % bpb
    });
    let cmax = change.iter().cloned().fold(1e-6, f32::max);
    let mut best = (0, f32::MIN);
    for p in 0..bpb {
        let idx: Vec<usize> = (p..beats.len()).step_by(bpb).collect();
        let idx_c: Vec<usize> = idx.iter().copied().filter(|&i| i > 0).collect();
        let c = if idx_c.is_empty() { 0.0 } else { idx_c.iter().map(|&i| change[i] / cmax).sum::<f32>() / idx_c.len() as f32 };
        let a = idx.iter().map(|&i| accent[i]).sum::<f32>() / idx.len().max(1) as f32;
        let f = if first_phase == Some(p) { 0.35 } else { 0.0 };
        let s = c + 0.5 * a + f;
        if s > best.1 {
            best = (p, s);
        }
    }
    best.0
}

/// In-house tempo + beats.
pub fn beats_in_house(nov: &onset::Novelty, p: &TempoParams, known_bpm: Option<f64>) -> (Vec<TempoCandidate>, Vec<f64>) {
    match known_bpm {
        Some(b) => {
            let beats = tempo::track(nov, b, &TempoParams { tightness: 400.0, ..*p });
            (vec![TempoCandidate { bpm: b, score: 1.0 }], beats)
        }
        None => tempo::estimate(nov, p),
    }
}

fn grid_from(candidates: Vec<TempoCandidate>, beats: Vec<f64>, bpb: u32, phase: usize, method: &str) -> Option<BeatGrid> {
    if beats.len() < 2 {
        return None;
    }
    let (t0, period) = tempo::fit_grid(&beats)?;
    let mut candidates = candidates;
    let bpm = candidates.first().map(|c| c.bpm).unwrap_or(60.0 / period);
    if candidates.is_empty() {
        candidates.push(TempoCandidate { bpm, score: 1.0 });
    }
    Some(BeatGrid { bpm, candidates, beats, beats_per_bar: bpb, downbeat: phase, t0, period, method: method.into() })
}

/// Tempo, beats and bar one. `tracker` is the loaded beat-this model, if any.
pub fn beat_grid(
    x: &[f32],
    sr: u32,
    nov: &onset::Novelty,
    onsets: &[Onset],
    ch: &chroma::Chroma,
    opts: &AnalyzeOptions,
    mut tracker: Option<&mut Tracker>,
) -> Option<BeatGrid> {
    let _ = (x, sr, &tracker);
    let bpb = opts.beats_per_bar;
    #[cfg(feature = "beat-this")]
    {
        let use_bt = matches!(opts.method, BeatMethod::BeatThis);
        if use_bt {
            if let Some(t) = tracker.as_deref_mut() {
                if let Ok(r) = t.track(x, sr) {
                    if r.beats.len() >= 4 {
                        let bpm = opts.known_bpm.or_else(|| tempo::bpm_from_beats(&r.beats))?;
                        let sc = tempo::TempoScorer::new(nov, &opts.tempo);
                        let mut cands: Vec<TempoCandidate> = [1.0, 0.5, 2.0]
                            .iter()
                            .map(|&m| {
                                let b = bpm * m;
                                let s = sc.raw(b).max(1e-3) as f64 * tempo::prior(b, &opts.tempo);
                                TempoCandidate { bpm: b, score: s as f32 }
                            })
                            .collect();
                        // the model's choice stays first; alternatives are ranked by periodicity
                        let first = cands.remove(0);
                        cands.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
                        cands.insert(0, TempoCandidate { bpm: first.bpm, score: first.score.max(cands[0].score * 1.01) });
                        let total: f32 = cands.iter().map(|c| c.score).sum();
                        for c in cands.iter_mut() {
                            c.score /= total;
                        }
                        // downbeat phase from the model, else from our heuristic
                        let phase = if r.downbeats.len() >= 1 {
                            let mut votes = vec![0usize; bpb as usize];
                            for d in &r.downbeats {
                                if let Some(i) = r.beats.iter().position(|b| (b - d).abs() < 1e-3) {
                                    votes[i % bpb as usize] += 1;
                                }
                            }
                            votes.iter().enumerate().max_by_key(|v| v.1).map(|v| v.0).unwrap_or(0)
                        } else {
                            bar_one_phase(&r.beats, ch, onsets, bpb)
                        };
                        return exact_period(grid_from(cands, r.beats, bpb, phase, "beat-this"), opts.known_bpm);
                    }
                }
            }
        }
    }
    let (cands, beats) = beats_in_house(nov, &opts.tempo, opts.known_bpm);
    #[cfg(feature = "beat-this")]
    {
        if matches!(opts.method, BeatMethod::Auto) && opts.known_bpm.is_none() {
            if let Some(t) = tracker.as_deref_mut() {
                if let Ok(r) = t.track(x, sr) {
                    let ext = tempo::bpm_from_beats(&r.beats);
                    let comb = tempo::combine(&cands, ext);
                    if let (Some(a), Some(b)) = (comb.first(), cands.first()) {
                        if (a.bpm / b.bpm - 1.0).abs() > 0.005 {
                            let beats = tempo::track(nov, a.bpm, &TempoParams { tightness: 400.0, ..opts.tempo });
                            let phase = bar_one_phase(&beats, ch, onsets, bpb);
                            return grid_from(comb, beats, bpb, phase, "auto (beat-this tempo)");
                        }
                    }
                    let phase = bar_one_phase(&beats, ch, onsets, bpb);
                    return grid_from(comb, beats, bpb, phase, "auto (in-house tempo)");
                }
            }
        }
    }
    let phase = bar_one_phase(&beats, ch, onsets, bpb);
    exact_period(grid_from(cands, beats, bpb, phase, "in-house"), opts.known_bpm)
}

/// When the tempo is known (a drummer or click was sounding), the grid keeps
/// exactly that tempo and only its position is fitted to the playing. A fitted
/// period is a fraction of a percent off, which is enough for a loop cut from
/// it to drift against the beat it was played to.
fn exact_period(grid: Option<BeatGrid>, known_bpm: Option<f64>) -> Option<BeatGrid> {
    let mut g = grid?;
    let Some(bpm) = known_bpm else { return Some(g) };
    let period = 60.0 / bpm;
    let n = g.beats.len() as f64;
    let t0 = g.beats.iter().enumerate().map(|(i, b)| b - i as f64 * period).sum::<f64>() / n;
    g.beats = (0..g.beats.len()).map(|i| t0 + i as f64 * period).collect();
    g.t0 = t0;
    g.period = period;
    g.bpm = bpm;
    Some(g)
}

/// Chord segment edges from a grid: every beat, or every half bar starting at bar one.
pub fn chord_edges(grid: &BeatGrid, rate: ChordRate, end: f64) -> Vec<f64> {
    let mut e: Vec<f64> = match rate {
        ChordRate::Beat => grid.beats.clone(),
        ChordRate::HalfBar => {
            let step = (grid.beats_per_bar as usize / 2).max(1);
            let first = grid.downbeat % step;
            grid.beats.iter().skip(first).step_by(step).copied().collect()
        }
    };
    if let Some(&last) = e.last() {
        let step = if rate == ChordRate::Beat { grid.period } else { grid.period * (grid.beats_per_bar / 2).max(1) as f64 };
        if last + step * 0.5 < end {
            e.push((last + step).min(end + step));
        }
    }
    e
}

/// Fraction of loud frames that have a clear single pitch.
pub fn single_line_score(tr: &notes::PitchTrack) -> f32 {
    let peak = tr.level_db.iter().cloned().fold(-200.0f32, f32::max);
    let loud: Vec<usize> = (0..tr.f0.len()).filter(|&i| tr.level_db[i] > peak - 30.0).collect();
    if loud.is_empty() {
        return 0.0;
    }
    loud.iter().filter(|&&i| tr.clarity[i] > 0.88).count() as f32 / loud.len() as f32
}

pub fn analyze(x: &[f32], sr: u32, opts: &AnalyzeOptions) -> Analysis {
    analyze_full(
        x,
        sr,
        opts,
        None,
    )
}

pub fn analyze_full(
    x: &[f32],
    sr: u32,
    opts: &AnalyzeOptions,
    tracker: Option<&mut Tracker>,
) -> Analysis {
    let nov = onset::novelty(x, sr, &opts.onset);
    let ons = onset::pick(&nov, &opts.onset);
    let ch = chroma::chroma(x, sr);
    let duration = x.len() as f64 / sr as f64;
    let grid = beat_grid(
        x,
        sr,
        &nov,
        &ons,
        &ch,
        opts,
        tracker,
    );
    let chords = match &grid {
        Some(g) => chords::chords(&ch, &chord_edges(g, opts.chord_rate, duration), &opts.chord),
        None => vec![],
    };
    let key = key::estimate(&ch.total(), &chords);
    let tr = notes::pitch_track(x, sr, &notes::PitchParams::default());
    let single_line = opts.single_line.unwrap_or_else(|| single_line_score(&tr) > 0.6);
    let notes = if single_line { notes::notes_from_track(&tr, &ons) } else { vec![] };
    Analysis { duration, sample_rate: sr, onsets: ons, grid, key, chords, single_line, notes }
}
