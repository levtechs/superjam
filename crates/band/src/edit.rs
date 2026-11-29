//! One-step edits that keep the human offsets. Each edit moves a hit by whole
//! grid positions only, so its offset from the grid (the drummer's feel) and
//! its velocity relative to its neighbours stay as they were. New hits borrow
//! the offset of the nearest played hit on the same drum.

use crate::pattern::{DrumHit, Inst, Pattern};
use crate::rng::{Rng, hash_gauss};

fn grid_pos(p: &Pattern, beat: f64) -> f64 {
    (beat * p.grid as f64).round() / p.grid as f64
}

fn is_time_keeper(k: u8) -> bool {
    matches!(Inst::of(k), Some(Inst::Hat) | Some(Inst::Ride))
}

/// Offset (beats) and velocity of the played hit on `key` nearest to `beat`.
fn borrow(p: &Pattern, key: u8, beat: f64) -> Option<(f64, u8)> {
    p.hits
        .iter()
        .filter(|h| h.key == key)
        .min_by(|a, b| (a.beat - beat).abs().partial_cmp(&(b.beat - beat).abs()).unwrap())
        .map(|h| (h.beat - grid_pos(p, h.beat), h.vel))
}

fn remap_kick_snare(p: &Pattern, f: impl Fn(f64, f64) -> Vec<f64>) -> Pattern {
    let bpb = p.beats_per_bar();
    let mut out = Pattern { hits: Vec::new(), ..p.clone() };
    for h in &p.hits {
        let inst = Inst::of(h.key);
        if !matches!(inst, Some(Inst::Kick) | Some(Inst::Snare)) {
            out.hits.push(*h);
            continue;
        }
        let g = grid_pos(p, h.beat);
        let off = h.beat - g;
        let bar = (g / bpb).floor();
        let inbar = g - bar * bpb;
        for nb in f(inbar, bpb) {
            out.hits.push(DrumHit { beat: bar * bpb + nb + off, ..*h });
        }
    }
    out.sort();
    dedupe(&mut out);
    out
}

fn dedupe(p: &mut Pattern) {
    let g = p.grid as f64;
    let mut seen = std::collections::HashSet::new();
    p.hits.retain(|h| seen.insert(((h.beat * g).round() as i64, h.key)));
}

/// Half time: kick and snare of the first half of each bar stretched over the
/// whole bar (backbeat moves from 2 and 4 to 3). Hats unchanged.
pub fn half_time(p: &Pattern) -> Pattern {
    remap_kick_snare(p, |b, bpb| if b < bpb / 2.0 { vec![b * 2.0] } else { vec![] })
}

/// Double time: kick and snare of each bar squeezed into half a bar and played
/// twice (backbeat on every "and"). Hats unchanged.
pub fn double_time(p: &Pattern) -> Pattern {
    let g = p.grid as f64;
    remap_kick_snare(p, move |b, bpb| {
        let nb = ((b / 2.0) * g).round() / g;
        vec![nb, nb + bpb / 2.0]
    })
}

/// Hi-hat to ride (pedal hat stays, open hats become ride bell accents).
pub fn hats_to_ride(p: &Pattern) -> Pattern {
    let mut out = p.clone();
    for h in &mut out.hits {
        match h.key {
            42 | 39 => h.key = 51,
            46 | 49 => {
                h.key = 53;
                h.vel = (h.vel as f32 * 0.9) as u8;
            }
            _ => {}
        }
    }
    dedupe(&mut out);
    out
}

/// Simpler: drops ghost notes, sixteenth-offbeat hats and kicks, and toms
/// outside the last bar. If that removes nothing (already a plain eighth
/// beat), the hats or ride go to quarter notes instead.
pub fn simpler(p: &Pattern) -> Pattern {
    let g = p.grid as f64;
    let bars = p.bars() as f64;
    let bpb = p.beats_per_bar();
    let mut out = p.clone();
    out.hits.retain(|h| {
        let pos = grid_pos(p, h.beat);
        let eighth = ((pos * 2.0) - (pos * 2.0).round()).abs() < 1e-6;
        match Inst::of(h.key) {
            Some(Inst::Snare) => h.vel >= 50 || pos >= (bars - 1.0) * bpb,
            Some(Inst::Hat) | Some(Inst::Ride) | Some(Inst::Kick) => eighth || g == 3.0 && (pos * 3.0).round() as i64 % 3 != 1,
            Some(Inst::Tom) => pos >= (bars - 1.0) * bpb,
            _ => true,
        }
    });
    if out.hits.len() == p.hits.len() {
        out.hits.retain(|h| {
            let pos = grid_pos(p, h.beat);
            let quarter = (pos - pos.round()).abs() < 1e-6;
            !matches!(Inst::of(h.key), Some(Inst::Hat) | Some(Inst::Ride)) || quarter
        });
    }
    out
}

/// Busier: fills the time-keeping layer to the next subdivision (eighths to
/// sixteenths, quarters to eighths), adds snare ghost notes and a kick pickup.
pub fn busier(p: &Pattern, seed: u64) -> Pattern {
    let mut out = p.clone();
    let mut rng = Rng::new(seed ^ 0xB051E5);
    let tk = p.hits.iter().filter(|h| is_time_keeper(h.key)).map(|h| h.key).fold(std::collections::HashMap::new(), |mut m, k| {
        *m.entry(k).or_insert(0) += 1;
        m
    });
    let tk_key = tk.into_iter().max_by_key(|x| x.1).map(|x| x.0).unwrap_or(42);
    let total = (p.beats * p.grid as f64).round() as i64;
    let occupied = |out: &Pattern, key: u8, cell: i64| out.hits.iter().any(|h| h.key == key && (h.beat * p.grid as f64).round() as i64 == cell);
    let tk_cells: Vec<i64> = p.hits.iter().filter(|h| h.key == tk_key).map(|h| (h.beat * p.grid as f64).round() as i64).collect();
    // Current subdivision of the time keeper, in cells.
    let step = if tk_cells.windows(2).any(|w| w[1] - w[0] == 1) {
        0
    } else if tk_cells.windows(2).filter(|w| w[1] - w[0] == 2).count() * 2 >= tk_cells.len() {
        1
    } else {
        2
    };
    for c in 0..total {
        let b = c as f64 / p.grid as f64;
        if step > 0 && c % step == 0 && !occupied(&out, tk_key, c) {
            if let Some((off, v)) = borrow(p, tk_key, b) {
                out.hits.push(DrumHit { beat: b + off, key: tk_key, vel: ((v as f32) * 0.62) as u8 });
            }
        }
        // Ghost notes on the "e" and "a" of some beats.
        let in_beat = c % p.grid as i64;
        if p.grid == 4 && (in_beat == 1 || in_beat == 3) && rng.f64() < 0.18 && !occupied(&out, 38, c) {
            let off = hash_gauss(seed, 38, c) * 0.006 * p.bpm / 60.0;
            out.hits.push(DrumHit { beat: b + off, key: 38, vel: 28 + rng.below(14) as u8 });
        }
    }
    // A kick pickup on the last eighth before beat 3 when that is empty.
    let bpb = p.beats_per_bar();
    for bar in 0..p.bars() {
        let b = bar as f64 * bpb + bpb / 2.0 - 0.5;
        let c = (b * p.grid as f64).round() as i64;
        if bpb >= 4.0 && !occupied(&out, 36, c) {
            if let Some((off, v)) = borrow(p, 36, b) {
                out.hits.push(DrumHit { beat: b + off, key: 36, vel: ((v as f32) * 0.8) as u8 });
            }
        }
    }
    out.sort();
    out
}

/// Swing: offbeat eighths (or sixteenths when `sixteenths`) move later by
/// `amount` of the way to the triplet position (0 = straight, 1 = triplet).
/// Applied on top of the existing offsets. A triplet-grid pattern is left alone.
pub fn swing(p: &Pattern, amount: f64, sixteenths: bool) -> Pattern {
    if p.grid % 4 != 0 {
        return p.clone();
    }
    let unit = if sixteenths { 0.5 } else { 1.0 };
    let shift = amount * unit / 6.0;
    let mut out = p.clone();
    for h in &mut out.hits {
        let pos = grid_pos(p, h.beat);
        let x = pos / unit;
        let frac = x - x.floor();
        if (frac - 0.5).abs() < 1e-6 {
            h.beat += shift;
        }
    }
    out
}

/// Adds a fill on the last beat (`beats` = 1) or last two beats of bar `bar`:
/// snare and toms descending in sixteenths with a crescendo, and a crash on the
/// next downbeat (when it is inside the pattern). Hits already there on those
/// beats, except the kick, are replaced.
pub fn add_fill(p: &Pattern, bar: u32, beats: f64, seed: u64) -> Pattern {
    let bpb = p.beats_per_bar();
    let end = (bar as f64 + 1.0) * bpb;
    let start = end - beats.clamp(0.5, bpb);
    let mut out = p.clone();
    let early = 0.5 / p.grid as f64;
    out.hits.retain(|h| h.beat < start - early || h.beat >= end - early || h.key == 36 || h.key == 44);
    let n = ((end - start) * 4.0).round() as i64;
    let drums = [38u8, 38, 48, 48, 47, 45, 43, 43];
    let ms = 60_000.0 / p.bpm;
    for i in 0..n {
        let t = start + i as f64 * 0.25;
        let k = drums[(i as usize * drums.len()) / n.max(1) as usize];
        // Fills rush a little and build: measured fills push ahead a few ms.
        let off = (hash_gauss(seed, k as u64, i) * 7.0 - 3.0) / ms;
        let v = 70.0 + 45.0 * (i as f64 / n.max(1) as f64) + hash_gauss(seed, 99, i) * 6.0;
        out.hits.push(DrumHit { beat: t + off, key: k, vel: v.clamp(30.0, 127.0) as u8 });
    }
    if end < p.beats - 1e-6 {
        out.hits.push(DrumHit { beat: end + hash_gauss(seed, 55, 0) * 4.0 / ms, key: 55, vel: 118 });
        if !out.hits.iter().any(|h| h.key == 36 && (h.beat - end).abs() < early) {
            out.hits.push(DrumHit { beat: end, key: 36, vel: 110 });
        }
    }
    out.sort();
    out
}

/// Softer: scales loudness down by `amount` (0..1) while keeping the accents and
/// ghost notes in proportion (compresses towards the quiet end a little less
/// than a plain gain, so ghosts stay audible).
pub fn softer(p: &Pattern, amount: f64) -> Pattern {
    let a = amount.clamp(0.0, 0.9);
    let mut out = p.clone();
    for h in &mut out.hits {
        let v = h.vel as f64;
        let nv = v * (1.0 - a) + a * 0.25 * v.min(40.0);
        h.vel = nv.round().clamp(1.0, 127.0) as u8;
    }
    out
}

/// Named edit, for the agent: "half time", "double time", "ride", "simpler",
/// "busier", "swing", "fill", "softer".
pub fn apply(p: &Pattern, name: &str, seed: u64) -> Option<Pattern> {
    let n = name.to_lowercase().replace(['-', '_'], " ");
    Some(match n.trim() {
        "half time" | "halftime" => half_time(p),
        "double time" | "doubletime" => double_time(p),
        "ride" | "hats to ride" => hats_to_ride(p),
        "simpler" | "simple" => simpler(p),
        "busier" | "busy" => busier(p, seed),
        "swing" => swing(p, 0.6, false),
        "swing 16" | "swing sixteenths" => swing(p, 0.6, true),
        "fill" | "add fill" => add_fill(p, p.bars() - 1, 1.0, seed),
        "softer" | "play softer" => softer(p, 0.3),
        _ => return None,
    })
}
