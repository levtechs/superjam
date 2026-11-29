//! Fitting the template to a reference description: a derivative-free search over the drive core,
//! each candidate finished by a choice of speaker cut-offs and a closed-form (Gauss-Newton) fit of
//! the correcting equaliser, all in the frequency domain on the cached frame spectra.

use crate::describe::{BINS, Frames, N_FFT, Tone, centres, describe_frames, scored, spec_dist};
use crate::filt::Chain;
use crate::template::{Core, EQ_HZ, EQ_LIMIT, EQ_Q, Post, Runner, TREBLE_HZ, core_params};
use crate::filt::Biquad;
use anyhow::Result;
use serde::Serialize;

/// Weights of the distance: spectrum dB RMS + W_FLAT * |ln(flatness ratio)| + W_DYN * |dyn dB diff|
/// + W_DECAY * |decay dB diff|.
pub const W_FLAT: f64 = 6.0;
pub const W_DYN: f64 = 0.25;
pub const W_DECAY: f64 = 0.15;

/// Distortion part of the distance: linear in the log ratio, and steeper once it is more than 25 % off,
/// so the spectrum cannot be bought with the wrong amount of distortion.
pub fn flat_cost(a: f64, r: f64) -> f64 {
    let l = ((a + 0.004) / (r + 0.004)).ln().abs();
    W_FLAT * l + 4.0 * W_FLAT * (l - 0.2).max(0.0).powi(2)
}

pub fn distance(a: &Tone, r: &Tone) -> f64 {
    spec_dist(&a.bands_db, &r.bands_db)
        + flat_cost(a.flatness, r.flatness)
        + W_DYN * (a.dyn_db - r.dyn_db).abs()
        + W_DECAY * (a.decay_db - r.decay_db).abs()
}

const LOW_CUTS: [f64; 3] = [45.0, 80.0, 120.0];
const HIGH_CUTS: [Option<f64>; 10] =
    [Some(2500.0), Some(3000.0), Some(3600.0), Some(4300.0), Some(5200.0), Some(6200.0), Some(7500.0), Some(9000.0), Some(11000.0), None];
/// Orders of the speaker high cut (4: gentle, 8: as steep as a real speaker's break-up region).
const HC_ORDERS: [usize; 2] = [4, 8];

/// Solve (A^T A + lambda I) x = A^T b by Gaussian elimination. A is rows x cols.
fn ridge(a: &[Vec<f64>], b: &[f64], lambda: &[f64]) -> Vec<f64> {
    let n = lambda.len();
    let mut m = vec![vec![0f64; n + 1]; n];
    for (row, bv) in a.iter().zip(b) {
        for i in 0..n {
            for j in 0..n {
                m[i][j] += row[i] * row[j];
            }
            m[i][n] += row[i] * bv;
        }
    }
    for i in 0..n {
        m[i][i] += lambda[i];
    }
    for c in 0..n {
        let p = (c..n).max_by(|x, y| m[*x][c].abs().partial_cmp(&m[*y][c].abs()).unwrap()).unwrap();
        m.swap(c, p);
        let d = m[c][c];
        if d.abs() < 1e-12 {
            continue;
        }
        for r in 0..n {
            if r != c {
                let f = m[r][c] / d;
                for k in c..=n {
                    m[r][k] -= f * m[c][k];
                }
            }
        }
    }
    (0..n).map(|i| if m[i][i].abs() < 1e-12 { 0.0 } else { m[i][n] / m[i][i] }).collect()
}

/// Fits equaliser gains (clamped to +-limit) so that `fixed + eq` matches `target` up to a constant,
/// over the scored bands. Returns the gains and the remaining distance.
pub fn fit_eq(rate: f64, target: &[f64], fixed: &[f64], limit: f64) -> (Vec<f64>, f64) {
    fit_bands(rate, &EQ_HZ, EQ_Q, target, fixed, limit)
}

fn eq_ridge() -> f64 {
    std::env::var("TONE_EQ_RIDGE").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

/// The same for any set of peaking bands (frequencies `hz`, quality `q`).
pub fn fit_bands(rate: f64, hz: &[f64], q: f64, target: &[f64], fixed: &[f64], limit: f64) -> (Vec<f64>, f64) {
    let cs = centres();
    let eq = |g: &[f64]| Chain(hz.iter().zip(g).map(|(f, g)| Biquad::peak(rate, *f, q, *g)).collect());
    let idx: Vec<usize> = (0..cs.len()).filter(|&i| scored(cs[i])).collect();
    let mut g = vec![0f64; hz.len()];
    let resp = |g: &[f64]| -> Vec<f64> {
        let c = eq(g);
        idx.iter().map(|&i| c.db(rate, cs[i])).collect()
    };
    for _ in 0..5 {
        let cur = resp(&g);
        let rows: Vec<Vec<f64>> = idx
            .iter()
            .map(|&i| {
                let mut row: Vec<f64> = hz
                    .iter()
                    .zip(&g)
                    .map(|(f, gj)| {
                        let up = Biquad::peak(rate, *f, q, gj + 0.5).db(rate, cs[i]);
                        let dn = Biquad::peak(rate, *f, q, gj - 0.5).db(rate, cs[i]);
                        up - dn
                    })
                    .collect();
                row.push(1.0); // the free level offset
                row
            })
            .collect();
        let mut rows = rows;
        let mut res: Vec<f64> = idx.iter().zip(&cur).map(|(&i, c)| target[i] - fixed[i] - c).collect();
        // Pull the gains towards 0 dB: a weak absolute ridge, so the equaliser spends its range only
        // where the spectrum difference is large and consistent.
        let w = eq_ridge().sqrt();
        if w > 0.0 {
            for j in 0..g.len() {
                let mut row = vec![0.0; hz.len() + 1];
                row[j] = w;
                rows.push(row);
                res.push(-w * g[j]);
            }
        }
        let mut lam = vec![0.02; hz.len()];
        lam.push(0.0);
        let step = ridge(&rows, &res, &lam);
        for j in 0..g.len() {
            g[j] = (g[j] + step[j]).clamp(-limit, limit);
        }
    }
    let eqr = resp(&g);
    let mut got = target.to_vec();
    for (k, &i) in idx.iter().enumerate() {
        got[i] = fixed[i] + eqr[k];
    }
    let mut tgt = target.to_vec();
    for i in 0..cs.len() {
        if !scored(cs[i]) {
            tgt[i] = got[i];
        }
    }
    (g, spec_dist(&got, &tgt))
}

/// Power gain per FFT bin of a chain.
pub fn bins_power(c: &Chain, rate: f64) -> Vec<f32> {
    (0..BINS).map(|k| c.power(rate, k as f64 * rate / N_FFT as f64) as f32).collect()
}

/// Band responses of a chain (dB at band centres).
fn band_db(c: &Chain, rate: f64) -> Vec<f64> {
    centres().iter().map(|f| c.db(rate, *f)).collect()
}

#[derive(Clone, Debug, Serialize)]
pub struct Eval {
    pub core: Core,
    pub post: Post,
    pub tone: Tone,
    pub cost: f64,
}

pub struct Fitter<'a> {
    pub runner: &'a Runner,
    pub dry: &'a [f32],
    pub reference: &'a Tone,
    pub rate: f64,
    pub evals: usize,
    dry_power: f64,
    cabs: Vec<(f64, Option<f64>, usize, Vec<f64>)>,
}

impl<'a> Fitter<'a> {
    pub fn new(runner: &'a Runner, dry: &'a [f32], reference: &'a Tone, rate: f64) -> Fitter<'a> {
        let dry_power = dry.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / dry.len().max(1) as f64;
        let mut cabs = vec![];
        for lc in LOW_CUTS {
            for hc in HIGH_CUTS {
                for o in HC_ORDERS {
                    if hc.is_none() && o != 4 {
                        continue;
                    }
                    cabs.push((lc, hc, o, band_db(&Post::cab(rate, lc, hc, o), rate)));
                }
            }
        }
        Fitter { runner, dry, reference, rate, evals: 0, dry_power, cabs }
    }

    /// Runs the core, then fits the post section to the spectrum and scores the result.
    pub fn eval(&mut self, core: &Core) -> Result<Eval> {
        self.evals += 1;
        let y = self.runner.run(self.dry, &core_params(core))?;
        let fr = Frames::new(&y, self.rate as u32);
        Ok(self.post_fit(core, &fr, EQ_LIMIT))
    }

    pub fn post_fit(&self, core: &Core, fr: &Frames, limit: f64) -> Eval {
        let raw = describe_frames(fr, None);
        let mut best: Option<(f64, f64, Option<f64>, usize, Vec<f64>)> = None;
        for (lc, hc, o, cab) in &self.cabs {
            let fixed: Vec<f64> = raw.bands_db.iter().zip(cab).map(|(a, b)| a + b).collect();
            let (g, d) = fit_eq(self.rate, &self.reference.bands_db, &fixed, limit);
            // A small preference for less equalisation, so equal fits pick the honest speaker.
            let d = d + 0.01 * g.iter().map(|v| v.abs()).sum::<f64>() / g.len() as f64;
            if best.as_ref().map(|b| d < b.0).unwrap_or(true) {
                best = Some((d, *lc, *hc, *o, g));
            }
        }
        let (mut bd, lc, hc, o, mut g) = best.unwrap();
        // Then the tone stack's treble for that speaker.
        let cab = band_db(&Post::cab(self.rate, lc, hc, o), self.rate);
        let mut treble = 0.0;
        for t in [-8.0, -4.0, 4.0, 8.0, 12.0] {
            let sh = crate::filt::Biquad::high_shelf(self.rate, TREBLE_HZ, t);
            let fixed: Vec<f64> = raw.bands_db.iter().zip(&cab).zip(centres()).map(|((a, b), f)| a + b + sh.db(self.rate, f)).collect();
            let (gt, d) = fit_eq(self.rate, &self.reference.bands_db, &fixed, limit);
            let d = d + 0.01 * gt.iter().map(|v| v.abs()).sum::<f64>() / gt.len() as f64 + 0.01 * f64::abs(t);
            if d < bd {
                bd = d;
                treble = t;
                g = gt;
            }
        }
        let mut post = Post { low_cut_hz: lc, high_cut_hz: hc, high_cut_order: o, treble_db: treble, eq_db: g, out_db: 0.0 };
        let h = bins_power(&post.chain(self.rate), self.rate);
        let tone = describe_frames(fr, Some(&h));
        // Wet as loud as dry (by mean square over the whole clip).
        let wet: f64 = fr.power.iter().map(|p| p.iter().zip(&h).map(|(a, b)| (*a * *b) as f64).sum::<f64>()).sum::<f64>()
            / fr.power.len().max(1) as f64;
        post.out_db = 10.0 * (self.dry_power / wet.max(1e-20)).log10();
        let cost = distance(&tone, self.reference);
        Eval { core: *core, post, tone, cost }
    }

    /// Coarse grid on the two drives, then Nelder-Mead from the best few.
    pub fn search(&mut self, max_evals: usize) -> Result<Eval> {
        let mut seen: Vec<Eval> = vec![];
        for d1 in [-6.0, 6.0, 18.0, 30.0, 42.0] {
            for d2 in [-10.0, 6.0, 22.0] {
                let c = Core { hp_hz: 90.0, pre_db: 3.0, drive1_db: d1, bias: 0.15, drive2_db: d2 };
                seen.push(self.eval(&c)?);
            }
        }
        seen.sort_by(|a, b| a.cost.partial_cmp(&b.cost).unwrap());
        let starts: Vec<Core> = seen.iter().take(2).map(|e| e.core).collect();
        let mut best = seen[0].clone();
        let per = (max_evals.saturating_sub(self.evals)) / starts.len().max(1);
        for s in starts {
            let e = self.nelder_mead(&s, per)?;
            if e.cost < best.cost {
                best = e;
            }
        }
        Ok(best)
    }

    fn nelder_mead(&mut self, start: &Core, budget: usize) -> Result<Eval> {
        let span: Vec<f64> = (0..5).map(|i| Core::HI[i] - Core::LO[i]).collect();
        // Work in units of the range; hp in log terms.
        let to_u = |c: &Core| -> Vec<f64> {
            let v = c.to_vec();
            (0..5)
                .map(|i| if i == 0 { (v[0].ln() - Core::LO[0].ln()) / (Core::HI[0].ln() - Core::LO[0].ln()) } else { (v[i] - Core::LO[i]) / span[i] })
                .collect()
        };
        let from_u = |u: &[f64]| -> Core {
            let v: Vec<f64> = (0..5)
                .map(|i| {
                    let x = u[i].clamp(0.0, 1.0);
                    if i == 0 { (Core::LO[0].ln() + x * (Core::HI[0].ln() - Core::LO[0].ln())).exp() } else { Core::LO[i] + x * span[i] }
                })
                .collect();
            Core::from_vec(&v)
        };
        let u0 = to_u(start);
        let mut simplex: Vec<(Vec<f64>, Eval)> = vec![(u0.clone(), self.eval(&from_u(&u0))?)];
        for i in 0..5 {
            let mut u = u0.clone();
            u[i] = if u[i] > 0.85 { u[i] - 0.12 } else { u[i] + 0.12 };
            let e = self.eval(&from_u(&u))?;
            simplex.push((u, e));
        }
        let mut used = 6;
        while used < budget {
            simplex.sort_by(|a, b| a.1.cost.partial_cmp(&b.1.cost).unwrap());
            let n = 5;
            let cen: Vec<f64> = (0..n).map(|d| simplex[..n].iter().map(|s| s.0[d]).sum::<f64>() / n as f64).collect();
            let worst = simplex[n].clone();
            let pt = |t: f64| -> Vec<f64> { (0..n).map(|d| (cen[d] + t * (worst.0[d] - cen[d])).clamp(0.0, 1.0)).collect() };
            let ur = pt(-1.0);
            let er = self.eval(&from_u(&ur))?;
            used += 1;
            if er.cost < simplex[0].1.cost {
                let ue = pt(-2.0);
                let ee = self.eval(&from_u(&ue))?;
                used += 1;
                simplex[n] = if ee.cost < er.cost { (ue, ee) } else { (ur, er) };
            } else if er.cost < simplex[n - 1].1.cost {
                simplex[n] = (ur, er);
            } else {
                let uc = pt(0.5);
                let ec = self.eval(&from_u(&uc))?;
                used += 1;
                if ec.cost < worst.1.cost {
                    simplex[n] = (uc, ec);
                } else {
                    let b = simplex[0].0.clone();
                    for s in simplex.iter_mut().skip(1) {
                        let u: Vec<f64> = (0..n).map(|d| b[d] + 0.5 * (s.0[d] - b[d])).collect();
                        *s = (u.clone(), self.eval(&from_u(&u))?);
                        used += 1;
                    }
                }
            }
            let spread = simplex.iter().map(|s| s.1.cost).fold(f64::MIN, f64::max) - simplex.iter().map(|s| s.1.cost).fold(f64::MAX, f64::min);
            if spread < 0.01 {
                break;
            }
        }
        simplex.sort_by(|a, b| a.1.cost.partial_cmp(&b.1.cost).unwrap());
        Ok(simplex.remove(0).1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eq_fit_follows_a_reachable_target() {
        let rate = 48000.0;
        let want = [3.0, -2.0, 0.0, 4.0, -5.0, 2.0, 0.0, 6.0, -3.0, 1.0, -4.0, 2.0];
        let target: Vec<f64> = centres().iter().map(|f| Post::eq(rate, &want).db(rate, *f) + 7.0).collect();
        let fixed = vec![0.0; target.len()];
        let (_, d) = fit_eq(rate, &target, &fixed, 12.0);
        assert!(d < 0.3, "{d}");
    }

    #[test]
    fn eq_is_limited() {
        let rate = 48000.0;
        let target: Vec<f64> = centres().iter().map(|f| if *f > 3000.0 { -60.0 } else { 0.0 }).collect();
        let (g, d) = fit_eq(rate, &target, &vec![0.0; target.len()], 12.0);
        assert!(g.iter().all(|v| v.abs() <= 12.0 + 1e-9));
        assert!(d > 5.0);
    }
}
