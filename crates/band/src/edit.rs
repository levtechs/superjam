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
    let mut sn: Vec<f64> = p.hits.iter().filter(|h| Inst::of(h.key) == Some(Inst::Snare)).map(|h| h.vel as f64).collect();
    let snare_med = quantile(&mut sn, 0.5).unwrap_or(80.0);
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
        // Ghost notes on the "e" and "a" of some beats, well under the snare
        // the drummer plays (a soft groove gets soft ghosts).
        let in_beat = c % p.grid as i64;
        if p.grid == 4 && (in_beat == 1 || in_beat == 3) && rng.f64() < 0.18 && !occupied(&out, 38, c) {
            let off = hash_gauss(seed, 38, c) * 0.006 * p.bpm / 60.0;
            let v = snare_med * (0.4 + 0.15 * rng.f64());
            out.hits.push(DrumHit { beat: b + off, key: 38, vel: v.round().clamp(4.0, 42.0) as u8 });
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

/// The `q` quantile (0..1) of a list of velocities, or `None` when it is empty.
pub fn quantile(v: &mut [f64], q: f64) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some(v[((v.len() - 1) as f64 * q.clamp(0.0, 1.0)).round() as usize])
}

/// How loud the groove's strong strokes are, outside bar `skip`: the 80th
/// percentile and the loudest velocity of its kick, snare and tom hits (all
/// hits but cymbal crashes when it has none). `None` for an empty pattern.
pub fn groove_level(p: &Pattern, skip: Option<u32>) -> Option<(f64, f64)> {
    let bpb = p.beats_per_bar();
    let early = 0.5 / p.grid as f64;
    let in_skip = |h: &DrumHit| skip.map(|b| h.beat >= b as f64 * bpb - early && h.beat < (b + 1) as f64 * bpb - early).unwrap_or(false);
    let pick = |f: &dyn Fn(&DrumHit) -> bool| -> Vec<f64> { p.hits.iter().filter(|h| !in_skip(h) && f(h)).map(|h| h.vel as f64).collect() };
    let mut v = pick(&|h| matches!(Inst::of(h.key), Some(Inst::Kick | Inst::Snare | Inst::Tom)));
    if v.len() < 4 {
        v = pick(&|h| Inst::of(h.key) != Some(Inst::Crash));
    }
    let max = v.iter().cloned().fold(f64::NAN, f64::max);
    quantile(&mut v, 0.8).map(|q| (q, max))
}

/// Adds a fill on the last beat (`beats` = 1) or last two beats of bar `bar`:
/// snare and toms descending in sixteenths with a crescendo. Its loudness
/// follows the groove: it builds from a little under the groove's strong
/// strokes to them, and never past the loudest stroke of the groove. No crash
/// is added; the next section decides that. Hits already there on those beats,
/// except the kick and the hi-hat pedal, are replaced.
pub fn add_fill(p: &Pattern, bar: u32, beats: f64, seed: u64) -> Pattern {
    let bpb = p.beats_per_bar();
    let end = (bar as f64 + 1.0) * bpb;
    let start = end - beats.clamp(0.5, bpb);
    let (base, top) = groove_level(p, Some(bar)).or_else(|| groove_level(p, None)).unwrap_or((90.0, 110.0));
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
        let v = base * (0.72 + 0.28 * (i as f64 + 1.0) / n.max(1) as f64) + hash_gauss(seed, 99, i) * 0.05 * base;
        out.hits.push(DrumHit { beat: t + off, key: k, vel: v.min(top).clamp(1.0, 127.0) as u8 });
    }
    out.sort();
    out
}

/// Keeps a played part inside its drummer's own range, without straightening it:
///
/// - Loudness, per drum class (kick, snare and rim, hats, ride, toms, crash,
///   pedal): a hit far louder than that drum's usual level in the part is
///   brought back near it. The usual level is the drum's median over the
///   ordinary bars, or, at a spot of the bar where the drummer accents in at
///   least half the bars (a backbeat, an accented "and"), that spot's median.
///   Above `1.4 + 0.4 * intensity` times it the excess is cut to a third, and
///   nothing goes past 1.9 times it. A quiet part (low intensity) so keeps its
///   accents closer to the rest. Last, no hit ends past 1.9 times its drum's
///   median over the whole part (fills included).
/// - Fill bars (`fills`): the whole bar is scaled so its strong strokes sit at
///   most `1.1 + 0.4 * intensity` times the groove's, then limited like the
///   rest, except its last stroke, the fill's landing.
/// - Timing, per drum class: a hit more than three times that drum's median
///   distance from the grid (at least 15 ms, at most 30 ms when the median is
///   under 20 ms) is pulled toward the grid: what is past the limit is cut to a
///   quarter, and a tight drum ends no more than 4 ms past its limit. The hit
///   stays; most hits are not moved at all, so the feel (the median spread) is
///   kept.
pub fn keep_in_range(p: &Pattern, fills: &[u32], intensity: f64) -> Pattern {
    let bpb = p.beats_per_bar();
    let g = p.grid.max(1) as f64;
    let early = 0.5 / g;
    let ms = 60_000.0 / p.bpm;
    let bar_of = |b: f64| ((b + early) / bpb).floor() as i64;
    let in_fill = |b: f64| fills.iter().any(|f| *f as i64 == bar_of(b));
    let mut out = p.clone();
    out.sort();
    let lanes: Vec<Option<Inst>> = out.hits.iter().map(|h| Inst::of(h.key)).collect();
    let fill: Vec<bool> = out.hits.iter().map(|h| in_fill(h.beat)).collect();
    let med = |v: Vec<f64>| -> Option<f64> {
        let mut v = v;
        quantile(&mut v, 0.5)
    };
    let ord = |i: usize| !fill[i];
    // The part's middle level, for drums too sparse to have their own.
    let all_med = med((0..out.hits.len()).filter(|i| ord(*i) && lanes[*i] != Some(Inst::Crash)).map(|i| out.hits[i].vel as f64).collect())
        .or_else(|| med(out.hits.iter().map(|h| h.vel as f64).collect()))
        .unwrap_or(64.0);
    let lane_ref = |l: Option<Inst>| -> f64 {
        let v: Vec<f64> = (0..out.hits.len()).filter(|i| ord(*i) && lanes[*i] == l).map(|i| out.hits[i].vel as f64).collect();
        if v.len() >= 4 { med(v).unwrap() } else { all_med }
    };
    let bars_played: std::collections::BTreeSet<i64> = (0..out.hits.len()).filter(|i| ord(*i)).map(|i| bar_of(out.hits[i].beat)).collect();
    let n_bars = bars_played.len();
    let spot = |b: f64| (((b - bar_of(b) as f64 * bpb) * g).round() as i64).rem_euclid((bpb * g).round() as i64);
    // Usual level of each hit: its drum's, or its accented spot's.
    let mut refs = Vec::with_capacity(out.hits.len());
    let mut lane_cache: std::collections::HashMap<Option<Inst>, f64> = std::collections::HashMap::new();
    for i in 0..out.hits.len() {
        let l = lanes[i];
        let lr = *lane_cache.entry(l).or_insert_with(|| lane_ref(l));
        let s = spot(out.hits[i].beat);
        let at: Vec<(i64, f64)> = (0..out.hits.len()).filter(|j| ord(*j) && lanes[*j] == l && spot(out.hits[*j].beat) == s).map(|j| (bar_of(out.hits[j].beat), out.hits[j].vel as f64)).collect();
        let bars_at: std::collections::BTreeSet<i64> = at.iter().map(|x| x.0).collect();
        let r = if n_bars >= 2 && bars_at.len() * 2 >= n_bars { lr.max(med(at.iter().map(|x| x.1).collect()).unwrap()) } else { lr };
        refs.push(r);
    }
    // Fill bars: scale each to the groove's strong strokes.
    let strong = |i: usize| matches!(lanes[i], Some(Inst::Kick | Inst::Snare | Inst::Tom));
    let mut gv: Vec<f64> = (0..out.hits.len()).filter(|i| ord(*i) && strong(*i)).map(|i| out.hits[i].vel as f64).collect();
    let groove_q = quantile(&mut gv, 0.8);
    let mut last_of_fill = vec![false; out.hits.len()];
    for f in fills {
        let idx: Vec<usize> = (0..out.hits.len()).filter(|i| fill[*i] && bar_of(out.hits[*i].beat) == *f as i64).collect();
        if let Some(&l) = idx.iter().rev().find(|i| strong(**i)) {
            last_of_fill[l] = true;
        }
        let mut fv: Vec<f64> = idx.iter().filter(|i| strong(**i)).map(|i| out.hits[*i].vel as f64).collect();
        if let (Some(gq), Some(fq)) = (groove_q, quantile(&mut fv, 0.8)) {
            let k = (gq * (1.1 + 0.4 * intensity) / fq).min(1.0);
            for i in idx {
                out.hits[i].vel = (out.hits[i].vel as f64 * k).round().clamp(1.0, 127.0) as u8;
            }
        }
    }
    let knee = 1.4 + 0.4 * intensity.clamp(0.0, 1.0);
    for i in 0..out.hits.len() {
        if last_of_fill[i] {
            continue;
        }
        let r = refs[i];
        let v = out.hits[i].vel as f64;
        if v > knee * r {
            let nv = (knee * r + (v - knee * r) / 3.0).min(1.9 * r);
            out.hits[i].vel = nv.round().clamp(1.0, 127.0) as u8;
        }
    }
    // Nothing past 1.9 times its drum's level over the whole part (fills and
    // accented spots included), but a fill's landing.
    let part_ref: Vec<f64> = {
        let all = med(out.hits.iter().map(|h| h.vel as f64).collect()).unwrap_or(64.0);
        let mut cache: std::collections::HashMap<Option<Inst>, f64> = std::collections::HashMap::new();
        (0..out.hits.len())
            .map(|i| {
                *cache.entry(lanes[i]).or_insert_with(|| {
                    let v: Vec<f64> = (0..out.hits.len()).filter(|j| lanes[*j] == lanes[i]).map(|j| out.hits[j].vel as f64).collect();
                    if v.len() >= 4 { med(v).unwrap() } else { all }
                })
            })
            .collect()
    };
    for i in 0..out.hits.len() {
        if !last_of_fill[i] {
            let cap = (1.9 * part_ref[i]).floor().max(1.0);
            if out.hits[i].vel as f64 > cap {
                out.hits[i].vel = cap.min(127.0) as u8;
            }
        }
    }
    // Timing.
    let off_ms = |b: f64| (b - (b * g).round() / g) * ms;
    let mut spread: std::collections::HashMap<Option<Inst>, f64> = std::collections::HashMap::new();
    let all_spread = med(out.hits.iter().map(|h| off_ms(h.beat).abs()).collect()).unwrap_or(0.0);
    for i in 0..out.hits.len() {
        let l = lanes[i];
        let s = *spread.entry(l).or_insert_with(|| {
            let o: Vec<f64> = (0..out.hits.len()).filter(|j| ord(*j) && lanes[*j] == l).map(|j| off_ms(out.hits[j].beat).abs()).collect();
            let a: Vec<f64> = (0..out.hits.len()).filter(|j| lanes[*j] == l).map(|j| off_ms(out.hits[j].beat).abs()).collect();
            if o.len() >= 4 { med(o).unwrap() } else if a.len() >= 4 { med(a).unwrap() } else { all_spread }
        });
        let tight = s < 20.0;
        let lim = if tight { (3.0 * s).clamp(15.0, 30.0) } else { 3.0 * s };
        let o = off_ms(out.hits[i].beat);
        if o.abs() > lim {
            let mut n = lim + (o.abs() - lim) * 0.25;
            if tight {
                n = n.min(lim + 4.0);
            }
            out.hits[i].beat += (o.signum() * n - o) / ms;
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
