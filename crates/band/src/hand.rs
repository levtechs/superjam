//! Hits changed by hand on a recorded or written pattern, for a drum grid a
//! person clicks or taps in.
//!
//! Hits the drummer played keep their exact timing (and loudness, unless the
//! person changes how loud they are). A hit added by hand gets its timing and
//! loudness from the feel model for that place in the bar, moved towards how
//! this drummer actually plays that drum: the mean difference between the
//! drummer's own hits of that drum and what the model gives them.

use crate::feel::{Controls, humanize};
use crate::pattern::{DrumHit, Inst, Pattern};

/// The rows of a drum grid, top to bottom, with the kit key a new hit in that row gets.
pub const ROWS: [(&str, u8); 6] = [("Crash", 55), ("Ride", 51), ("Hi-hat", 42), ("Toms", 47), ("Snare", 38), ("Kick", 36)];

/// The grid row a kit key is drawn in.
pub fn row_of(key: u8) -> Option<usize> {
    Some(match Inst::of(key)? {
        Inst::Crash => 0,
        Inst::Ride => 1,
        Inst::Hat | Inst::Pedal => 2,
        Inst::Tom => 3,
        Inst::Snare => 4,
        Inst::Kick => 5,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Soft,
    Normal,
    Loud,
}

impl Level {
    pub fn of(vel: u8) -> Level {
        if vel < 60 {
            Level::Soft
        } else if vel < 105 {
            Level::Normal
        } else {
            Level::Loud
        }
    }
    /// The loudness a written hit of this level has before any feel.
    pub fn plain_vel(self) -> u8 {
        match self {
            Level::Soft => 40,
            Level::Normal => 85,
            Level::Loud => 115,
        }
    }
    fn range(self) -> (f64, f64) {
        match self {
            Level::Soft => (18.0, 59.0),
            Level::Normal => (60.0, 104.0),
            Level::Loud => (105.0, 127.0),
        }
    }
}

/// One change to one cell: `level` None takes the cell's hits away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub row: usize,
    /// Kit key for a new hit (an existing hit keeps its own key).
    pub key: u8,
    /// Grid step from the start of the pattern.
    pub step: i64,
    pub level: Option<Level>,
}

/// The grid step a hit sits on.
pub fn step_of(beat: f64, grid: u32, total: i64) -> i64 {
    ((beat * grid as f64).round() as i64).clamp(0, (total - 1).max(0))
}

/// Applies `changes` in order. `grid` is steps per quarter beat of their `step`.
pub fn apply(base: &Pattern, grid: u32, changes: &[Change], style: &str, seed: u64) -> Pattern {
    let total = (base.beats * grid as f64).round() as i64;
    let mut hits: Vec<(DrumHit, bool)> = base.hits.iter().map(|h| (*h, false)).collect();
    for c in changes {
        let here: Vec<usize> = (0..hits.len()).filter(|&i| row_of(hits[i].0.key) == Some(c.row) && step_of(hits[i].0.beat, grid, total) == c.step).collect();
        match c.level {
            None => {
                let mut k = 0;
                hits.retain(|_| {
                    let keep = !here.contains(&k);
                    k += 1;
                    keep
                });
            }
            Some(l) => {
                if let Some(&main) = here.iter().max_by_key(|&&i| hits[i].0.vel) {
                    hits[main].0.vel = l.plain_vel();
                    hits[main].1 = true;
                } else if (0..total).contains(&c.step) {
                    hits.push((DrumHit { beat: c.step as f64 / grid as f64, key: c.key, vel: l.plain_vel() }, true));
                }
            }
        }
    }
    // Where the model puts every hit, played from the grid.
    let mut flat = Pattern { grid, hits: Vec::new(), ..base.clone() };
    for (h, _) in &hits {
        flat.hits.push(DrumHit { beat: step_of(h.beat, grid, total) as f64 / grid as f64, key: h.key, vel: Level::of(h.vel).plain_vel() });
    }
    let model = humanize(&flat, style, &Controls::default(), seed);
    let near = |key: u8, beat: f64| -> Option<DrumHit> {
        model.hits.iter().filter(|m| m.key == key).min_by(|a, b| (a.beat - beat).abs().partial_cmp(&(b.beat - beat).abs()).unwrap()).copied()
    };
    let cell = 1.0 / grid as f64;
    let mut out = Pattern { hits: Vec::new(), ..base.clone() };
    for (i, (h, marked)) in hits.iter().enumerate() {
        if !*marked {
            out.hits.push(*h);
            continue;
        }
        let inst = Inst::of(h.key);
        let fb = flat.hits[i].beat;
        let m = near(h.key, fb).unwrap_or(flat.hits[i]);
        let lv = Level::of(h.vel);
        // How this drummer differs from the model on this drum.
        let (mut d_off, mut n_off, mut ratio, mut n_vel) = (0.0, 0, 0.0, 0);
        for (j, (o, om)) in hits.iter().enumerate() {
            if *om || Inst::of(o.key) != inst {
                continue;
            }
            let Some(mo) = near(o.key, flat.hits[j].beat) else { continue };
            d_off += o.beat - mo.beat;
            n_off += 1;
            if Level::of(o.vel) == lv && mo.vel > 0 {
                ratio += o.vel as f64 / mo.vel as f64;
                n_vel += 1;
            }
        }
        let d_off = if n_off > 0 { (d_off / n_off as f64).clamp(-0.3 * cell, 0.3 * cell) } else { 0.0 };
        let ratio = if n_vel > 0 { ratio / n_vel as f64 } else { 1.0 };
        let (lo, hi) = lv.range();
        let vel = (m.vel as f64 * ratio).round().clamp(lo, hi) as u8;
        // A hit that was already there keeps its time; a new one gets the model's.
        let was_there = base.hits.iter().any(|b| b.key == h.key && (b.beat - h.beat).abs() < 1e-9);
        let beat = if was_there { h.beat } else { (m.beat + d_off).clamp(fb - 0.45 * cell, fb + 0.45 * cell) };
        out.hits.push(DrumHit { beat, key: h.key, vel });
    }
    out.sort();
    out
}

/// Plays the pattern again from the grid through the feel model with these
/// controls, keeping how loud each hit is meant to be.
pub fn replay(base: &Pattern, grid: u32, style: &str, c: &Controls, seed: u64) -> Pattern {
    let total = (base.beats * grid as f64).round() as i64;
    let mut flat = Pattern { grid, hits: Vec::new(), ..base.clone() };
    let mut seen = std::collections::HashSet::new();
    for h in &base.hits {
        let s = step_of(h.beat, grid, total);
        if seen.insert((s, h.key)) {
            flat.hits.push(DrumHit { beat: s as f64 / grid as f64, key: h.key, vel: h.vel });
        }
    }
    flat.sort();
    humanize(&flat, style, c, seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groove() -> Pattern {
        groove_with(12.0)
    }

    fn groove_with(snare_ms: f64) -> Pattern {
        // A drummer who plays the snare `snare_ms` late and the kick on time.
        let mut p = Pattern::new(100.0, (4, 4), 2);
        let ms = 1.0 / p.beat_ms();
        for b in 0..8 {
            p.add(b as f64 + 0.002, 36, 100);
            if b % 2 == 1 {
                p.add(b as f64 + snare_ms * ms, 38, 98);
            }
            for e in 0..2 {
                p.add(b as f64 + e as f64 * 0.5 - 3.0 * ms, 42, 70);
            }
        }
        p.sort();
        p
    }

    #[test]
    fn added_hits_follow_the_drummer() {
        let add = [Change { row: 4, key: 38, step: 4 * 4 + 2, level: Some(Level::Normal) }];
        let off = |snare_ms: f64| {
            let p = groove_with(snare_ms);
            let q = apply(&p, 4, &add, "rock", 3);
            assert_eq!(q.hits.len(), p.hits.len() + 1);
            let new = q.hits.iter().find(|h| h.key == 38 && (h.beat - 4.5).abs() < 0.2).unwrap();
            assert!((60..105).contains(&new.vel), "{}", new.vel);
            (new.beat - 4.5) * p.beat_ms()
        };
        let (late, early) = (off(12.0), off(-12.0));
        assert!(late.abs() > 0.05 && late.abs() < 40.0, "{late}");
        assert!(late - early > 20.0, "a late drummer's added snare is later: {late} vs {early}");
        let p = groove();
        let q = apply(&p, 4, &add, "rock", 3);
        // The recorded hits did not move.
        for h in &p.hits {
            assert!(q.hits.iter().any(|x| x == h));
        }
    }

    #[test]
    fn cycle_and_remove() {
        let p = groove();
        let q = apply(&p, 4, &[Change { row: 5, key: 36, step: 0, level: Some(Level::Loud) }], "rock", 3);
        let k = q.hits.iter().find(|h| h.key == 36 && h.beat < 0.1).unwrap();
        assert!(k.vel >= 105 && (k.beat - 0.002).abs() < 1e-9);
        let r = apply(&p, 4, &[Change { row: 5, key: 36, step: 0, level: None }], "rock", 3);
        assert_eq!(r.hits.len(), p.hits.len() - 1);
        let tab = crate::tab::to_tab(&q, true);
        let back = crate::tab::from_tab(&tab).unwrap();
        assert_eq!(back.hits.len(), q.hits.len());
    }
}
