//! Numbers that describe how a groove is played, used to compare a
//! re-humanized groove with the real drummer's.

use crate::feel::{annotate, residuals};
use crate::pattern::{INSTS, Inst, Pattern};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, Default, Serialize)]
pub struct InstStats {
    pub n: usize,
    /// Spread of the offset from the grid, ms (standard deviation).
    pub sd_ms: f64,
    /// Mean offset from the grid, ms (positive = behind).
    pub lean_ms: f64,
    /// Correlation between the timing residuals of successive hits (0 = white noise).
    pub r1: f64,
    /// Spread of the per-bar mean residual, ms: how far the limb wanders bar to bar.
    pub bar_drift_ms: f64,
    pub vel_mean: f64,
    pub vel_sd: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct GrooveStats {
    pub insts: BTreeMap<&'static str, InstStats>,
    /// Correlation of timing residuals of hits that land on the same step.
    pub cross: BTreeMap<String, (f64, usize)>,
    /// Mean velocity per (instrument, cell), with counts.
    pub vel_profile: BTreeMap<(usize, usize), (f64, usize)>,
    /// Mean offset ms per (instrument, cell), with counts.
    pub off_profile: BTreeMap<(usize, usize), (f64, usize)>,
}

fn corr(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n < 2 {
        return 0.0;
    }
    let mx = x.iter().sum::<f64>() / n as f64;
    let my = y.iter().sum::<f64>() / n as f64;
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for k in 0..n {
        sxy += (x[k] - mx) * (y[k] - my);
        sxx += (x[k] - mx).powi(2);
        syy += (y[k] - my).powi(2);
    }
    if sxx < 1e-9 || syy < 1e-9 { 0.0 } else { sxy / (sxx * syy).sqrt() }
}

fn sd(x: &[f64]) -> f64 {
    if x.len() < 2 {
        return 0.0;
    }
    let m = x.iter().sum::<f64>() / x.len() as f64;
    (x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

pub const CROSS_PAIRS: [(Inst, Inst); 4] =
    [(Inst::Kick, Inst::Hat), (Inst::Snare, Inst::Hat), (Inst::Kick, Inst::Snare), (Inst::Kick, Inst::Ride)];

pub fn groove_stats(p: &Pattern, grid: u32) -> GrooveStats {
    let ann = annotate(p, grid);
    let (eo, _) = residuals(&ann);
    let mut out = GrooveStats::default();
    for i in INSTS {
        let ks: Vec<usize> = {
            let mut v: Vec<usize> = (0..ann.len()).filter(|&k| ann[k].inst == i).collect();
            v.sort_by(|&a, &b| ann[a].t.partial_cmp(&ann[b].t).unwrap());
            v
        };
        if ks.is_empty() {
            continue;
        }
        let off: Vec<f64> = ks.iter().map(|&k| ann[k].off_ms).collect();
        let vel: Vec<f64> = ks.iter().map(|&k| ann[k].vel).collect();
        let e: Vec<f64> = ks.iter().map(|&k| eo[k]).collect();
        let r1 = {
            let num: f64 = e.windows(2).map(|w| w[0] * w[1]).sum();
            let den: f64 = e.iter().map(|v| v * v).sum();
            if den < 1e-9 { 0.0 } else { num / den * e.len() as f64 / (e.len() - 1).max(1) as f64 }
        };
        let mut bars: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        for &k in &ks {
            bars.entry(ann[k].bar).or_default().push(eo[k]);
        }
        let bar_means: Vec<f64> = bars.values().filter(|v| v.len() >= 2).map(|v| v.iter().sum::<f64>() / v.len() as f64).collect();
        out.insts.insert(
            i.name(),
            InstStats {
                n: ks.len(),
                sd_ms: sd(&off),
                lean_ms: off.iter().sum::<f64>() / off.len() as f64,
                r1,
                bar_drift_ms: sd(&bar_means),
                vel_mean: vel.iter().sum::<f64>() / vel.len() as f64,
                vel_sd: sd(&vel),
            },
        );
    }
    let mut at: HashMap<i64, [Option<usize>; 7]> = HashMap::new();
    for (k, a) in ann.iter().enumerate() {
        let s = &mut at.entry(a.step).or_insert([None; 7])[a.inst.idx()];
        if s.is_none() {
            *s = Some(k);
        }
    }
    for (a, b) in CROSS_PAIRS {
        let (mut x, mut y) = (Vec::new(), Vec::new());
        for slots in at.values() {
            if let (Some(i), Some(j)) = (slots[a.idx()], slots[b.idx()]) {
                x.push(eo[i]);
                y.push(eo[j]);
            }
        }
        if x.len() >= 8 {
            out.cross.insert(format!("{}-{}", a.name(), b.name()), (corr(&x, &y), x.len()));
        }
    }
    for a in &ann {
        let cell = a.cell_bar.unwrap_or(a.cell_beat);
        let e = out.vel_profile.entry((a.inst.idx(), cell)).or_insert((0.0, 0));
        e.0 += a.vel;
        e.1 += 1;
        let e = out.off_profile.entry((a.inst.idx(), cell)).or_insert((0.0, 0));
        e.0 += a.off_ms;
        e.1 += 1;
    }
    for v in out.vel_profile.values_mut().chain(out.off_profile.values_mut()) {
        v.0 /= v.1 as f64;
    }
    out
}

/// Absolute differences from the original, averaged over the instruments (with
/// at least 16 hits) and cells (at least 3 hits) the original has.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Errors {
    pub sd_ms: f64,
    pub lean_ms: f64,
    pub r1: f64,
    pub bar_drift_ms: f64,
    pub cross: f64,
    pub vel_profile: f64,
    pub vel_sd: f64,
    pub off_profile_ms: f64,
}

pub fn compare(orig: &GrooveStats, x: &GrooveStats) -> Errors {
    let mut e = Errors::default();
    let mut n = 0.0;
    for (name, o) in &orig.insts {
        if o.n < 16 {
            continue;
        }
        let d = x.insts.get(name).cloned().unwrap_or_default();
        e.sd_ms += (d.sd_ms - o.sd_ms).abs();
        e.lean_ms += (d.lean_ms - o.lean_ms).abs();
        e.r1 += (d.r1 - o.r1).abs();
        e.bar_drift_ms += (d.bar_drift_ms - o.bar_drift_ms).abs();
        e.vel_sd += (d.vel_sd - o.vel_sd).abs();
        n += 1.0;
    }
    if n > 0.0 {
        e.sd_ms /= n;
        e.lean_ms /= n;
        e.r1 /= n;
        e.bar_drift_ms /= n;
        e.vel_sd /= n;
    }
    let mut cn = 0.0;
    for (k, (c, _)) in &orig.cross {
        let d = x.cross.get(k).map(|v| v.0).unwrap_or(0.0);
        e.cross += (d - c).abs();
        cn += 1.0;
    }
    if cn > 0.0 {
        e.cross /= cn;
    }
    let prof = |o: &BTreeMap<(usize, usize), (f64, usize)>, d: &BTreeMap<(usize, usize), (f64, usize)>| {
        let (mut s, mut n) = (0.0, 0.0);
        for (k, (v, c)) in o {
            if *c < 3 {
                continue;
            }
            if let Some((w, _)) = d.get(k) {
                s += (w - v).abs();
                n += 1.0;
            }
        }
        if n > 0.0 { s / n } else { 0.0 }
    };
    e.vel_profile = prof(&orig.vel_profile, &x.vel_profile);
    e.off_profile_ms = prof(&orig.off_profile, &x.off_profile);
    e
}
