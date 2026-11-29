//! A drum pattern: hits at exact beat positions plus the tempo and meter, and
//! the helpers that relate a hit to the grid (its step and its human offset).

use serde::{Deserialize, Serialize};

/// One drum hit. `beat` is the exact played position in quarter-note beats from
/// the start of the pattern (it may sit a little off the grid; that offset is
/// the human feel). `key` is a kit key (see `Inst::of`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrumHit {
    pub beat: f64,
    pub key: u8,
    pub vel: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    pub bpm: f64,
    /// Time signature, e.g. (4, 4) or (6, 8).
    pub meter: (u8, u8),
    /// Length in quarter-note beats.
    pub beats: f64,
    /// Grid steps per quarter-note beat the pattern is written on: 4 (sixteenths)
    /// or 3 (eighth-note triplets). Finer grids are allowed for tab text.
    pub grid: u32,
    pub hits: Vec<DrumHit>,
}

/// What a kit key is, by limb and drum. The feel model is measured per class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Inst {
    Kick,
    Snare,
    Hat,
    Ride,
    Tom,
    Crash,
    Pedal,
}

pub const INSTS: [Inst; 7] = [Inst::Kick, Inst::Snare, Inst::Hat, Inst::Ride, Inst::Tom, Inst::Crash, Inst::Pedal];

impl Inst {
    pub fn of(key: u8) -> Option<Inst> {
        Some(match key {
            35 | 36 => Inst::Kick,
            37 | 38 | 40 => Inst::Snare,
            39 | 42 | 46 | 49 => Inst::Hat,
            51 | 53 | 59 => Inst::Ride,
            41 | 43 | 45 | 47 | 48 | 50 => Inst::Tom,
            52 | 55 | 57 => Inst::Crash,
            44 => Inst::Pedal,
            _ => return None,
        })
    }
    pub fn idx(self) -> usize {
        self as usize
    }
    pub fn name(self) -> &'static str {
        match self {
            Inst::Kick => "kick",
            Inst::Snare => "snare",
            Inst::Hat => "hat",
            Inst::Ride => "ride",
            Inst::Tom => "tom",
            Inst::Crash => "crash",
            Inst::Pedal => "pedal",
        }
    }
    pub fn from_name(s: &str) -> Option<Inst> {
        INSTS.iter().copied().find(|i| i.name() == s)
    }
}

impl Pattern {
    pub fn new(bpm: f64, meter: (u8, u8), bars: u32) -> Self {
        let bpb = meter.0 as f64 * 4.0 / meter.1 as f64;
        Pattern { bpm, meter, beats: bpb * bars as f64, grid: 4, hits: Vec::new() }
    }
    pub fn beats_per_bar(&self) -> f64 {
        self.meter.0 as f64 * 4.0 / self.meter.1 as f64
    }
    pub fn bars(&self) -> u32 {
        ((self.beats / self.beats_per_bar()) - 1e-9).ceil().max(1.0) as u32
    }
    pub fn beat_ms(&self) -> f64 {
        60_000.0 / self.bpm
    }
    pub fn sort(&mut self) {
        self.hits.sort_by(|a, b| a.beat.partial_cmp(&b.beat).unwrap().then(a.key.cmp(&b.key)));
    }
    /// Nearest grid step of a beat position.
    pub fn step(&self, beat: f64) -> i64 {
        (beat * self.grid as f64).round() as i64
    }
    /// Distance from the nearest grid step, in beats.
    pub fn offset_beats(&self, beat: f64) -> f64 {
        beat - self.step(beat) as f64 / self.grid as f64
    }
    pub fn steps_per_bar(&self) -> u32 {
        (self.beats_per_bar() * self.grid as f64).round() as u32
    }
    pub fn add(&mut self, beat: f64, key: u8, vel: u8) {
        self.hits.push(DrumHit { beat, key, vel });
    }
    pub fn to_kit_hits(&self) -> Vec<kit::Hit> {
        self.hits.iter().map(|h| kit::Hit { beat: h.beat, key: h.key, vel: h.vel.clamp(1, 127) }).collect()
    }
    /// Cuts `bars` bars starting at `start_bar`. A hit played a little before a
    /// bar line belongs to the bar after it.
    pub fn slice_bars(&self, start_bar: u32, bars: u32) -> Pattern {
        let bpb = self.beats_per_bar();
        let from = start_bar as f64 * bpb;
        let len = bars as f64 * bpb;
        let early = 0.5 / self.grid as f64;
        let hits = self
            .hits
            .iter()
            .filter(|h| h.beat >= from - early && h.beat < from + len - early)
            .map(|h| DrumHit { beat: h.beat - from, ..*h })
            .collect();
        Pattern { hits, beats: len, ..self.clone() }
    }
    pub fn count(&self, inst: Inst) -> usize {
        self.hits.iter().filter(|h| Inst::of(h.key) == Some(inst)).count()
    }
}

/// Mean distance from the grid, in beats, for `grid` steps per beat.
pub fn grid_residual(hits: &[DrumHit], grid: u32) -> f64 {
    if hits.is_empty() {
        return 0.0;
    }
    let g = grid as f64;
    hits.iter().map(|h| (h.beat * g - (h.beat * g).round()).abs() / g).sum::<f64>() / hits.len() as f64
}

/// Picks sixteenths (4) or eighth triplets (3) for a set of hits. Triplets
/// only win when they fit clearly better, because a straight sixteenth grid
/// also holds straight eighths and quarters.
pub fn best_grid(hits: &[DrumHit]) -> u32 {
    let r4 = grid_residual(hits, 4);
    let r3 = grid_residual(hits, 3);
    if r3 < 0.75 * r4 { 3 } else { 4 }
}

/// Bars that look like fills: toms, or a lot more notes than the pattern's
/// usual bar. Works on any pattern.
pub fn fill_bars(p: &Pattern) -> Vec<bool> {
    let bars = p.bars() as usize;
    let bpb = p.beats_per_bar();
    let mut toms = vec![0usize; bars];
    let mut notes = vec![0usize; bars];
    let mut snares = vec![0usize; bars];
    for h in &p.hits {
        let b = ((h.beat + 0.06) / bpb).floor().clamp(0.0, bars as f64 - 1.0) as usize;
        match Inst::of(h.key) {
            Some(Inst::Tom) => toms[b] += 1,
            Some(Inst::Snare) => snares[b] += 1,
            _ => {}
        }
        if matches!(Inst::of(h.key), Some(Inst::Kick | Inst::Snare | Inst::Tom)) {
            notes[b] += 1;
        }
    }
    let mut sorted = notes.clone();
    sorted.sort();
    let median = sorted[sorted.len() / 2].max(1) as f64;
    (0..bars)
        .map(|b| toms[b] >= 3 || (bars >= 3 && notes[b] as f64 > 1.7 * median && notes[b] >= 8) || snares[b] as f64 >= 3.0 * bpb)
        .collect()
}

/// What a step sequencer would play: every hit moved onto the grid, and one
/// loudness per instrument (that instrument's mean in the original).
pub fn flatten(p: &Pattern) -> Pattern {
    let grid = best_grid(&p.hits);
    let mut sum = [0f64; 7];
    let mut n = [0usize; 7];
    for h in &p.hits {
        if let Some(i) = Inst::of(h.key) {
            sum[i.idx()] += h.vel as f64;
            n[i.idx()] += 1;
        }
    }
    let total_steps = (p.beats * grid as f64).round() as i64;
    let mut seen = std::collections::HashSet::new();
    let mut hits = Vec::new();
    for h in &p.hits {
        let mut step = (h.beat * grid as f64).round() as i64;
        if step >= total_steps {
            step -= total_steps;
        }
        if step < 0 {
            step += total_steps;
        }
        if !seen.insert((step, h.key)) {
            continue;
        }
        let vel = match Inst::of(h.key) {
            Some(i) => (sum[i.idx()] / n[i.idx()] as f64).round() as u8,
            None => h.vel,
        };
        hits.push(DrumHit { beat: step as f64 / grid as f64, key: h.key, vel });
    }
    let mut out = Pattern { grid, hits, ..p.clone() };
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatten_snaps_and_levels() {
        let mut p = Pattern::new(120.0, (4, 4), 1);
        p.add(0.01, 36, 100);
        p.add(1.02, 38, 90);
        p.add(2.98, 38, 50);
        p.add(-0.01, 42, 80);
        let f = flatten(&p);
        assert_eq!(f.grid, 4);
        assert!(f.hits.iter().all(|h| (h.beat * 4.0).fract() == 0.0));
        let sn: Vec<u8> = f.hits.iter().filter(|h| h.key == 38).map(|h| h.vel).collect();
        assert_eq!(sn, vec![70, 70]);
    }

    #[test]
    fn triplets_detected() {
        let mut p = Pattern::new(120.0, (4, 4), 1);
        for b in 0..4 {
            for t in [0.0, 2.0 / 3.0] {
                p.add(b as f64 + t, 51, 80);
            }
        }
        assert_eq!(best_grid(&p.hits), 3);
    }
}
