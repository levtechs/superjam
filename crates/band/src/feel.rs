//! Human feel, measured from real drummers and put back in code.
//!
//! Timing model, per style and per instrument class, for a hit at grid cell `c`
//! and time `t` (beats):
//!
//! ```text
//! offset_ms = lean_i + feel_i + dev_i(c) * beat_ms
//!           + sd_i * (alpha_i * C(t) + beta_i * U_i(t) + kappa_i * Z(step) + gamma_i * W)
//! ```
//!
//! - `lean_i`: how far ahead or behind this limb sits on average, plus a per-take
//!   draw (`lean_sd_i`), because each performance leans its own way.
//! - `dev_i(c)`: the offset by position in the bar (swing, pushed offbeats), in
//!   beats so it scales with tempo.
//! - `C(t)`: a slow drift shared by all limbs (the whole body), `U_i(t)`: a
//!   slow drift of this limb alone. Both are unit-variance AR(1) processes with
//!   correlation `phi` per beat, measured from the autocorrelation of real
//!   offsets. `Z(step)`: a fast jitter shared by limbs that hit together.
//!   `W`: fresh noise per hit. `alpha^2 + beta^2 + kappa^2 + gamma^2 = 1`.
//!
//! Loudness: `vel = vel_in * (1 + d * (profile_i(c) + residual + crescendo) / mean_i)`
//! where the profile is the mean loudness by position (accents, ghost notes,
//! strong and weak hat strokes), the residual drifts like the timing, and
//! fills build towards their end.

use crate::pattern::{DrumHit, INSTS, Inst, Pattern, best_grid, fill_bars};
use crate::rng::{Rng, hash_gauss, mix};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// One hit seen relative to the grid.
#[derive(Clone, Debug)]
pub struct Ann {
    pub idx: usize,
    pub t: f64,
    pub inst: Inst,
    pub step: i64,
    /// Cell within a 4/4 bar (0..4*grid), when the meter is 4/4.
    pub cell_bar: Option<usize>,
    /// Cell within the beat (0..grid).
    pub cell_beat: usize,
    pub off_ms: f64,
    pub vel: f64,
    pub bar: usize,
}

pub fn annotate(p: &Pattern, grid: u32) -> Vec<Ann> {
    let g = grid as f64;
    let bm = p.beat_ms();
    let four = (p.beats_per_bar() - 4.0).abs() < 1e-9;
    let bpb = p.beats_per_bar();
    let mut out = Vec::new();
    for (idx, h) in p.hits.iter().enumerate() {
        let Some(inst) = Inst::of(h.key) else { continue };
        let step = (h.beat * g).round() as i64;
        let off_ms = (h.beat - step as f64 / g) * bm;
        out.push(Ann {
            idx,
            t: h.beat,
            inst,
            step,
            cell_bar: if four { Some(step.rem_euclid(4 * grid as i64) as usize) } else { None },
            cell_beat: step.rem_euclid(grid as i64) as usize,
            off_ms,
            vel: h.vel as f64,
            bar: ((step as f64 / g) / bpb).floor().max(0.0) as usize,
        });
    }
    out
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Cell {
    pub n: u32,
    /// Mean offset relative to the take's lean, in beats.
    pub dev: f32,
    pub vel: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PosTable {
    pub bar: Vec<Cell>,
    pub beat: Vec<Cell>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InstFeel {
    pub n: u64,
    pub lean_ms: f32,
    pub lean_sd_ms: f32,
    /// Spread of the offset around the take's own per-position mean, ms.
    pub sd_ms: f32,
    pub alpha: f32,
    pub beta: f32,
    pub kappa: f32,
    pub gamma: f32,
    pub vel_mean: f32,
    pub vel_sd: f32,
    /// Share of the loudness residual that drifts slowly (0..1).
    pub vel_smooth: f32,
    /// Measured lag correlations for the report: (beats, correlation).
    pub rho: Vec<(f32, f32)>,
    /// Coincident-hit correlation with the other classes (by `Inst` index).
    pub cross: Vec<f32>,
    /// Position tables for sixteenths (`g4`) and triplets (`g3`).
    pub g4: PosTable,
    pub g3: PosTable,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StyleFeel {
    pub grooves: usize,
    pub hits: u64,
    /// AR(1) correlation per beat of the slow timing drift.
    pub phi: f32,
    pub vel_phi: f32,
    /// Loudness change per beat inside fills, velocity units.
    pub fill_slope: f32,
    pub insts: Vec<InstFeel>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FeelModel {
    pub fitted_on: String,
    pub styles: BTreeMap<String, StyleFeel>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Controls {
    /// 0 = loose (twice the measured spread), 0.5 = as measured, 1 = machine tight.
    pub tightness: f32,
    /// 0 = flat loudness, 0.5 = as measured, 1 = twice the contrast.
    pub dynamics: f32,
    /// -1 = pushing ahead, 0 = as the style plays, +1 = laid back.
    pub feel: f32,
}

impl Default for Controls {
    fn default() -> Self {
        Controls { tightness: 0.5, dynamics: 0.5, feel: 0.0 }
    }
}

/// Lean in ms per unit of `Controls::feel`, by instrument: the backbeat moves
/// most, hats least (a laid-back drummer drags the snare and keeps the hats).
const FEEL_MS: [f64; 7] = [6.0, 12.0, 3.0, 4.0, 8.0, 5.0, 3.0];

// ---------------------------------------------------------------- fitting

const MAX_LAG_BINS: usize = 32; // quarter-beat bins up to 8 beats

#[derive(Clone, Default)]
struct CellAcc {
    n: u64,
    dev: f64,
    vel: f64,
}

#[derive(Clone, Default)]
struct InstAcc {
    n: u64,
    vel_sum: f64,
    lean_sum: f64,
    lean_sq: f64,
    lean_n: u64,
    e2: f64,
    e_n: u64,
    ev2: f64,
    lag_prod: Vec<f64>,
    lag_vprod: Vec<f64>,
    lag_n: Vec<u64>,
    lag_dt: Vec<f64>,
    g4bar: Vec<CellAcc>,
    g4beat: Vec<CellAcc>,
    g3bar: Vec<CellAcc>,
    g3beat: Vec<CellAcc>,
}

impl InstAcc {
    fn new() -> Self {
        InstAcc {
            lag_prod: vec![0.0; MAX_LAG_BINS + 1],
            lag_vprod: vec![0.0; MAX_LAG_BINS + 1],
            lag_n: vec![0; MAX_LAG_BINS + 1],
            lag_dt: vec![0.0; MAX_LAG_BINS + 1],
            g4bar: vec![CellAcc::default(); 16],
            g4beat: vec![CellAcc::default(); 4],
            g3bar: vec![CellAcc::default(); 12],
            g3beat: vec![CellAcc::default(); 3],
            ..Default::default()
        }
    }
}

#[derive(Clone)]
struct StyleAcc {
    grooves: usize,
    insts: Vec<InstAcc>,
    // cross[a][b] for a < b: (sum ea*eb, sum ea^2, sum eb^2, n)
    cross: Vec<Vec<(f64, f64, f64, u64)>>,
    fill: (f64, f64, f64, f64, f64), // n, sx, sy, sxy, sxx
}

impl StyleAcc {
    fn new() -> Self {
        StyleAcc {
            grooves: 0,
            insts: (0..7).map(|_| InstAcc::new()).collect(),
            cross: vec![vec![(0.0, 0.0, 0.0, 0); 7]; 7],
            fill: (0.0, 0.0, 0.0, 0.0, 0.0),
        }
    }
}

/// Per-take residuals: offset and loudness minus the take's own mean at that
/// position (falling back to the instrument mean for rare positions).
pub fn residuals(ann: &[Ann]) -> (Vec<f64>, Vec<f64>) {
    let mut cells: HashMap<(usize, usize), (f64, f64, usize)> = HashMap::new();
    let mut inst: HashMap<usize, (f64, f64, usize)> = HashMap::new();
    let key = |a: &Ann| (a.inst.idx(), a.cell_bar.map(|c| c + 100).unwrap_or(a.cell_beat));
    for a in ann {
        let e = cells.entry(key(a)).or_default();
        e.0 += a.off_ms;
        e.1 += a.vel;
        e.2 += 1;
        let e = inst.entry(a.inst.idx()).or_default();
        e.0 += a.off_ms;
        e.1 += a.vel;
        e.2 += 1;
    }
    let mut eo = Vec::with_capacity(ann.len());
    let mut ev = Vec::with_capacity(ann.len());
    for a in ann {
        let c = cells[&key(a)];
        let (mo, mv) = if c.2 >= 3 {
            (c.0 / c.2 as f64, c.1 / c.2 as f64)
        } else {
            let i = inst[&a.inst.idx()];
            (i.0 / i.2 as f64, i.1 / i.2 as f64)
        };
        eo.push(a.off_ms - mo);
        ev.push(a.vel - mv);
    }
    (eo, ev)
}

fn accumulate(acc: &mut StyleAcc, p: &Pattern) {
    let g = best_grid(&p.hits);
    let ann = annotate(p, g);
    if ann.is_empty() {
        return;
    }
    acc.grooves += 1;
    let bm = p.beat_ms();
    // Per-instrument take lean and loudness.
    let mut lean = [(0f64, 0u64); 7];
    for a in &ann {
        lean[a.inst.idx()].0 += a.off_ms;
        lean[a.inst.idx()].1 += 1;
    }
    for i in 0..7 {
        if lean[i].1 >= 4 {
            let l = lean[i].0 / lean[i].1 as f64;
            let ia = &mut acc.insts[i];
            ia.lean_sum += l;
            ia.lean_sq += l * l;
            ia.lean_n += 1;
        }
    }
    for a in &ann {
        let i = a.inst.idx();
        let l = lean[i].0 / lean[i].1 as f64;
        let dev = (a.off_ms - l) / bm;
        let ia = &mut acc.insts[i];
        ia.n += 1;
        ia.vel_sum += a.vel;
        let (bar, beat) = if g == 3 { (&mut ia.g3bar, &mut ia.g3beat) } else { (&mut ia.g4bar, &mut ia.g4beat) };
        if let Some(c) = a.cell_bar {
            bar[c].n += 1;
            bar[c].dev += dev;
            bar[c].vel += a.vel;
        }
        beat[a.cell_beat].n += 1;
        beat[a.cell_beat].dev += dev;
        beat[a.cell_beat].vel += a.vel;
    }
    // Drift and cross-limb relations need a take long enough to have them.
    if p.bars() < 4 {
        return;
    }
    let (eo, ev) = residuals(&ann);
    let ok = plain_hits(&ann, bm, g);
    let mut by_inst: Vec<Vec<usize>> = vec![Vec::new(); 7];
    for (k, a) in ann.iter().enumerate() {
        if !ok[k] {
            continue;
        }
        by_inst[a.inst.idx()].push(k);
        let ia = &mut acc.insts[a.inst.idx()];
        ia.e2 += eo[k] * eo[k];
        ia.ev2 += ev[k] * ev[k];
        ia.e_n += 1;
    }
    for i in 0..7 {
        let list = &mut by_inst[i];
        list.sort_by(|&x, &y| ann[x].t.partial_cmp(&ann[y].t).unwrap());
        let ia = &mut acc.insts[i];
        for (j, &x) in list.iter().enumerate() {
            for &y in &list[j + 1..] {
                let dt = ann[y].t - ann[x].t;
                if dt > 8.0 {
                    break;
                }
                if dt < 1e-6 {
                    continue;
                }
                let b = ((dt * 4.0).ceil() as usize).clamp(1, MAX_LAG_BINS);
                ia.lag_prod[b] += eo[x] * eo[y];
                ia.lag_vprod[b] += ev[x] * ev[y];
                ia.lag_n[b] += 1;
                ia.lag_dt[b] += dt;
            }
        }
    }
    let mut at_step: HashMap<i64, [Option<usize>; 7]> = HashMap::new();
    for (k, a) in ann.iter().enumerate() {
        if !ok[k] {
            continue;
        }
        let slot = &mut at_step.entry(a.step).or_insert([None; 7])[a.inst.idx()];
        if slot.is_none() {
            *slot = Some(k);
        }
    }
    for slots in at_step.values() {
        for a in 0..7 {
            for b in a + 1..7 {
                if let (Some(x), Some(y)) = (slots[a], slots[b]) {
                    let c = &mut acc.cross[a][b];
                    c.0 += eo[x] * eo[y];
                    c.1 += eo[x] * eo[x];
                    c.2 += eo[y] * eo[y];
                    c.3 += 1;
                }
            }
        }
    }
    let fills = fill_bars(p);
    let bpb = p.beats_per_bar();
    for a in &ann {
        if fills.get(a.bar).copied().unwrap_or(false) {
            let i = a.inst.idx();
            let x = a.t - a.bar as f64 * bpb;
            let y = a.vel - lean_vel(&ann, i);
            let f = &mut acc.fill;
            f.0 += 1.0;
            f.1 += x;
            f.2 += y;
            f.3 += x * y;
            f.4 += x * x;
        }
    }
}

/// Hits that are plain time-keeping strokes: near their grid cell and not one
/// half of a flam, drag or 32nd-note run (those are ornaments, not drift).
pub fn plain_hits(ann: &[Ann], beat_ms: f64, grid: u32) -> Vec<bool> {
    let cell_ms = beat_ms / grid as f64;
    let mut ok: Vec<bool> = ann.iter().map(|a| a.off_ms.abs() <= 0.3 * cell_ms).collect();
    let mut order: Vec<usize> = (0..ann.len()).collect();
    order.sort_by(|&x, &y| (ann[x].inst, ann[x].t).partial_cmp(&(ann[y].inst, ann[y].t)).unwrap());
    for w in order.windows(2) {
        let (x, y) = (&ann[w[0]], &ann[w[1]]);
        if x.inst == y.inst && (y.t - x.t) * beat_ms < 0.5 * cell_ms {
            ok[w[0]] = false;
            ok[w[1]] = false;
        }
    }
    ok
}

fn lean_vel(ann: &[Ann], i: usize) -> f64 {
    let (s, n) = ann.iter().filter(|a| a.inst.idx() == i).fold((0.0, 0), |(s, n), a| (s + a.vel, n + 1));
    if n == 0 { 0.0 } else { s / n as f64 }
}

/// Fits `rho(dt) = C * phi^dt` by weighted least squares on log rho.
fn fit_decay(points: &[(f64, f64, f64)]) -> (f64, f64) {
    // points: (dt, rho, weight)
    let pts: Vec<_> = points.iter().filter(|p| p.1 > 0.02 && p.2 > 0.0).collect();
    if pts.len() < 3 {
        return (0.0, 0.5);
    }
    let (mut sw, mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for &&(x, r, w) in &pts {
        let y = r.ln();
        sw += w;
        sx += w * x;
        sy += w * y;
        sxx += w * x * x;
        sxy += w * x * y;
    }
    let slope = (sw * sxy - sx * sy) / (sw * sxx - sx * sx).max(1e-12);
    let icpt = (sy - slope * sx) / sw;
    (icpt.exp().clamp(0.0, 0.95), slope.exp().clamp(0.2, 0.999))
}

fn finish(acc: &StyleAcc) -> StyleFeel {
    let mut out = StyleFeel { grooves: acc.grooves, ..Default::default() };
    let var: Vec<f64> = acc.insts.iter().map(|i| if i.e_n > 0 { i.e2 / i.e_n as f64 } else { 0.0 }).collect();
    let vvar: Vec<f64> = acc.insts.iter().map(|i| if i.e_n > 0 { i.ev2 / i.e_n as f64 } else { 0.0 }).collect();
    // Pooled decay over the time-keeping limbs.
    let mut pooled = Vec::new();
    let mut vpooled = Vec::new();
    for b in 1..=MAX_LAG_BINS {
        let (mut num, mut den, mut vnum, mut vden, mut n, mut dt) = (0.0, 0.0, 0.0, 0.0, 0u64, 0.0);
        for i in [Inst::Kick, Inst::Snare, Inst::Hat, Inst::Ride] {
            let ia = &acc.insts[i.idx()];
            if ia.lag_n[b] < 20 || var[i.idx()] <= 0.0 {
                continue;
            }
            num += ia.lag_prod[b];
            den += ia.lag_n[b] as f64 * var[i.idx()];
            vnum += ia.lag_vprod[b];
            vden += ia.lag_n[b] as f64 * vvar[i.idx()];
            n += ia.lag_n[b];
            dt += ia.lag_dt[b];
        }
        if n > 0 {
            pooled.push((dt / n as f64, num / den, (n as f64).sqrt()));
            vpooled.push((dt / n as f64, vnum / vden.max(1e-9), (n as f64).sqrt()));
        }
    }
    let (_, phi) = fit_decay(&pooled);
    let (_, vphi) = fit_decay(&vpooled);
    out.phi = phi as f32;
    out.vel_phi = vphi as f32;
    // Smooth share per instrument: rho(dt) / phi^dt averaged over short lags.
    let smooth = |ia: &InstAcc, v: f64, prod: &Vec<f64>, phi: f64| -> Option<f64> {
        let (mut s, mut w) = (0.0, 0.0);
        for b in 1..=8 {
            if ia.lag_n[b] < 20 || v <= 0.0 {
                continue;
            }
            let dt = ia.lag_dt[b] / ia.lag_n[b] as f64;
            let rho = prod[b] / ia.lag_n[b] as f64 / v;
            let wt = (ia.lag_n[b] as f64).sqrt();
            s += wt * rho / phi.powf(dt);
            w += wt;
        }
        if w > 0.0 { Some((s / w).clamp(0.0, 0.95)) } else { None }
    };
    let corr = |a: usize, b: usize| -> Option<f64> {
        let (x, y) = if a < b { (a, b) } else { (b, a) };
        let c = acc.cross[x][y];
        if c.3 < 30 || c.1 <= 0.0 || c.2 <= 0.0 { None } else { Some(c.0 / (c.1 * c.2).sqrt()) }
    };
    // Shared part of each limb from coincident-hit correlations (one factor).
    let (k, s, h) = (Inst::Kick.idx(), Inst::Snare.idx(), Inst::Hat.idx());
    let h = if corr(k, h).is_none() { Inst::Ride.idx() } else { h };
    let mut q = [None::<f64>; 7];
    if let (Some(ks), Some(kh), Some(sh)) = (corr(k, s), corr(k, h), corr(s, h)) {
        if ks > 0.0 && kh > 0.0 && sh > 0.0 {
            q[k] = Some((ks * kh / sh).sqrt().min(0.95));
            q[s] = Some((ks * sh / kh).sqrt().min(0.95));
            q[h] = Some((kh * sh / ks).sqrt().min(0.95));
        }
    }
    for i in 0..7 {
        if q[i].is_some() {
            continue;
        }
        let mut vals = Vec::new();
        for j in [k, s, h] {
            if j == i {
                continue;
            }
            if let (Some(r), Some(qj)) = (corr(i, j), q[j]) {
                if qj > 0.1 {
                    vals.push(r / qj);
                }
            }
        }
        if !vals.is_empty() {
            q[i] = Some((vals.iter().sum::<f64>() / vals.len() as f64).clamp(0.0, 0.95));
        }
    }
    let mut total_hits = 0;
    for (i, ia) in acc.insts.iter().enumerate() {
        total_hits += ia.n;
        let mut f = InstFeel { n: ia.n, ..Default::default() };
        if ia.n == 0 {
            out.insts.push(f);
            continue;
        }
        f.vel_mean = (ia.vel_sum / ia.n as f64) as f32;
        if ia.lean_n > 0 {
            let m = ia.lean_sum / ia.lean_n as f64;
            f.lean_ms = m as f32;
            f.lean_sd_ms = (ia.lean_sq / ia.lean_n as f64 - m * m).max(0.0).sqrt() as f32;
        }
        f.sd_ms = var[i].sqrt() as f32;
        f.vel_sd = vvar[i].sqrt() as f32;
        let c = smooth(ia, var[i], &ia.lag_prod, phi).unwrap_or(0.3);
        let qi = q[i].unwrap_or(0.0);
        let a2 = (qi * qi).min(c);
        let k2 = qi * qi - a2;
        let b2 = c - a2;
        let g2 = (1.0 - a2 - b2 - k2).max(0.0);
        let norm = (a2 + b2 + k2 + g2).max(1e-9);
        f.alpha = (a2 / norm).sqrt() as f32;
        f.beta = (b2 / norm).sqrt() as f32;
        f.kappa = (k2 / norm).sqrt() as f32;
        f.gamma = (g2 / norm).sqrt() as f32;
        f.vel_smooth = smooth(ia, vvar[i], &ia.lag_vprod, vphi).unwrap_or(0.3) as f32;
        f.rho = (1..=MAX_LAG_BINS)
            .filter(|&b| ia.lag_n[b] >= 20 && var[i] > 0.0 && matches!(b, 1 | 2 | 4 | 8 | 16 | 32))
            .map(|b| ((ia.lag_dt[b] / ia.lag_n[b] as f64) as f32, (ia.lag_prod[b] / ia.lag_n[b] as f64 / var[i]) as f32))
            .collect();
        f.cross = (0..7).map(|j| if j == i { 1.0 } else { corr(i, j).unwrap_or(0.0) as f32 }).collect();
        let table = |cells: &Vec<CellAcc>| -> Vec<Cell> {
            cells
                .iter()
                .map(|c| Cell {
                    n: c.n as u32,
                    dev: if c.n > 0 { (c.dev / c.n as f64) as f32 } else { 0.0 },
                    vel: if c.n > 0 { (c.vel / c.n as f64) as f32 } else { f.vel_mean },
                })
                .collect()
        };
        f.g4 = PosTable { bar: table(&ia.g4bar), beat: table(&ia.g4beat) };
        f.g3 = PosTable { bar: table(&ia.g3bar), beat: table(&ia.g3beat) };
        out.insts.push(f);
    }
    out.hits = total_hits;
    let fl = acc.fill;
    if fl.0 > 30.0 {
        out.fill_slope = ((fl.0 * fl.3 - fl.1 * fl.2) / (fl.0 * fl.4 - fl.1 * fl.1).max(1e-9)) as f32;
    }
    out
}

/// Style keys a take counts towards: "all", its top style, its full style.
pub fn style_keys(full_style: &str) -> Vec<String> {
    let mut v = vec!["all".to_string()];
    let top = full_style.split('/').next().unwrap_or("").to_string();
    if !top.is_empty() {
        v.push(top.clone());
    }
    if full_style != top {
        v.push(full_style.to_string());
    }
    v
}

impl FeelModel {
    /// Fits the model on (full style, take) pairs. Styles with fewer than
    /// `min_hits` hits are dropped (lookups fall back to the top style, then "all").
    pub fn fit<'a>(takes: impl IntoIterator<Item = (&'a str, &'a Pattern)>, min_hits: u64, note: &str) -> FeelModel {
        let mut accs: BTreeMap<String, StyleAcc> = BTreeMap::new();
        for (style, p) in takes {
            for k in style_keys(style) {
                accumulate(accs.entry(k).or_insert_with(StyleAcc::new), p);
            }
        }
        let mut styles = BTreeMap::new();
        for (k, a) in &accs {
            let s = finish(a);
            if s.hits >= min_hits || k == "all" {
                styles.insert(k.clone(), s);
            }
        }
        FeelModel { fitted_on: note.to_string(), styles }
    }

    /// The model shipped with the crate (fitted on the dataset's train split).
    pub fn builtin() -> FeelModel {
        serde_json::from_str(include_str!("../data/feel-model.json")).expect("built-in feel model is valid")
    }

    /// Best available style: exact, else its top style, else "all".
    pub fn style(&self, name: &str) -> (&str, &StyleFeel) {
        let name = name.trim().to_lowercase();
        if let Some((k, s)) = self.styles.get_key_value(name.as_str()) {
            return (k, s);
        }
        let top = name.split('/').next().unwrap_or("");
        if let Some((k, s)) = self.styles.get_key_value(top) {
            return (k, s);
        }
        // Words that mean a style the dataset files under another name.
        let alias = match top {
            "bossa" | "bossanova" | "samba" | "baiao" => "latin",
            "swing" | "bebop" | "shuffle" => "jazz",
            "metal" | "indie" | "alt" => "rock",
            "disco" | "house" => "dance",
            "rnb" | "r&b" | "motown" => "soul",
            "hip-hop" | "rap" | "trap" => "hiphop",
            _ => "all",
        };
        let (k, s) = self.styles.get_key_value(alias).or_else(|| self.styles.get_key_value("all")).expect("model has 'all'");
        (k, s)
    }

    pub fn humanize(&self, flat: &Pattern, style: &str, c: &Controls, seed: u64) -> Pattern {
        let (_, sf) = self.style(style);
        humanize_with(sf, flat, c, seed)
    }

    /// The naive "humanize" of a sequencer, as a baseline: independent random
    /// timing and loudness per hit, of the same overall size as the model's.
    pub fn jitter(&self, flat: &Pattern, style: &str, seed: u64) -> Pattern {
        let (_, sf) = self.style(style);
        let mut rng = Rng::new(mix(seed, 0x717));
        let bm = flat.beat_ms();
        let mut out = flat.clone();
        for h in &mut out.hits {
            let Some(i) = Inst::of(h.key) else { continue };
            let f = &sf.insts[i.idx()];
            h.beat += rng.gauss() * f.sd_ms as f64 / bm;
            h.vel = (h.vel as f64 + rng.gauss() * f.vel_sd as f64).round().clamp(1.0, 127.0) as u8;
        }
        out.sort();
        out
    }
}

/// Unit-variance AR(1) sampled at increasing times.
struct Ar {
    x: f64,
    t: f64,
    started: bool,
}

impl Ar {
    fn new() -> Self {
        Ar { x: 0.0, t: 0.0, started: false }
    }
    fn at(&mut self, t: f64, phi: f64, rng: &mut Rng) -> f64 {
        if !self.started {
            self.x = rng.gauss();
            self.started = true;
        } else {
            let a = phi.powf((t - self.t).max(0.0));
            self.x = a * self.x + (1.0 - a * a).max(0.0).sqrt() * rng.gauss();
        }
        self.t = t;
        self.x
    }
}

fn lookup<'a>(f: &'a InstFeel, grid: u32, a: &Ann) -> Option<&'a Cell> {
    let t = if grid == 3 { &f.g3 } else { &f.g4 };
    if let Some(c) = a.cell_bar.and_then(|c| t.bar.get(c)) {
        if c.n >= 8 {
            return Some(c);
        }
    }
    t.beat.get(a.cell_beat).filter(|c| c.n >= 8)
}

pub fn humanize_with(sf: &StyleFeel, flat: &Pattern, c: &Controls, seed: u64) -> Pattern {
    let grid = best_grid(&flat.hits);
    let ann = annotate(flat, grid);
    let bm = flat.beat_ms();
    let spread = (2.0 * (1.0 - c.tightness as f64)).clamp(0.0, 2.0);
    let dyn_scale = (2.0 * c.dynamics as f64).clamp(0.0, 2.0);
    let phi = sf.phi.clamp(0.2, 0.999) as f64;
    let vphi = sf.vel_phi.clamp(0.2, 0.999) as f64;
    let fills = fill_bars(flat);
    let bpb = flat.beats_per_bar();
    let cell_ms = bm / grid as f64;

    let mut rng = Rng::new(mix(seed, 0xFEE1));
    let mut lean = [0f64; 7];
    for i in INSTS {
        let f = &sf.insts[i.idx()];
        lean[i.idx()] = f.lean_ms as f64 + spread * f.lean_sd_ms as f64 * 0.5 * rng.gauss() + c.feel as f64 * FEEL_MS[i.idx()];
    }
    let mut order: Vec<usize> = (0..ann.len()).collect();
    order.sort_by(|&x, &y| ann[x].t.partial_cmp(&ann[y].t).unwrap());
    let mut common = Ar::new();
    let mut own: Vec<Ar> = (0..7).map(|_| Ar::new()).collect();
    let mut vown: Vec<Ar> = (0..7).map(|_| Ar::new()).collect();
    let mut out = flat.clone();
    out.grid = grid;
    for &k in &order {
        let a = &ann[k];
        let i = a.inst.idx();
        let f = &sf.insts[i];
        let cell = lookup(f, grid, a);
        let cpos = common.at(a.t, phi, &mut rng);
        let upos = own[i].at(a.t, phi, &mut rng);
        let z = hash_gauss(seed, 0x2E, a.step);
        let w = rng.gauss();
        let sd = f.sd_ms as f64;
        let noise = (sd * (f.alpha as f64 * cpos + f.beta as f64 * upos + f.kappa as f64 * z + f.gamma as f64 * w)).clamp(-3.0 * sd, 3.0 * sd);
        let dev = cell.map(|c| c.dev as f64 * bm).unwrap_or(0.0);
        let off = (lean[i] + dev + spread * noise).clamp(-0.45 * cell_ms, 0.45 * cell_ms);
        let h = &mut out.hits[a.idx];
        h.beat += off / bm;

        let mean = (f.vel_mean as f64).max(1.0);
        let prof = cell.map(|c| c.vel as f64 - mean).unwrap_or(0.0);
        let vs = (f.vel_smooth as f64).clamp(0.0, 1.0);
        let ev = f.vel_sd as f64 * (vs.sqrt() * vown[i].at(a.t, vphi, &mut rng) + (1.0 - vs).sqrt() * rng.gauss());
        let cresc = if fills.get(a.bar).copied().unwrap_or(false) {
            sf.fill_slope as f64 * ((a.t - a.bar as f64 * bpb) - bpb / 2.0)
        } else {
            0.0
        };
        let v = a.vel * (1.0 + dyn_scale * (prof + ev + cresc) / mean);
        h.vel = v.round().clamp(1.0, 127.0) as u8;
    }
    out.sort();
    out
}

/// `humanize` with the built-in model.
pub fn humanize(flat: &Pattern, style: &str, c: &Controls, seed: u64) -> Pattern {
    thread_local! {
        static MODEL: FeelModel = FeelModel::builtin();
    }
    MODEL.with(|m| m.humanize(flat, style, c, seed))
}

/// Hits of `p` that are not on its grid by more than `tol` beats.
pub fn off_grid(p: &Pattern, tol: f64) -> Vec<DrumHit> {
    p.hits.iter().filter(|h| p.offset_beats(h.beat).abs() > tol).copied().collect()
}
