//! In-house tempo and beat tracking.
//!
//! 1. Autocorrelation of the onset novelty curve, summed over the first few multiples of each lag
//!    (so the true beat period beats its own half and double), weighted by a broad tempo prior.
//! 2. The top peaks become ranked candidates; the half and double of the winner are always included.
//! 3. Dynamic-programming beat tracker (Ellis 2007) at the winning tempo, which follows the small tempo
//!    drift of free playing.
//! 4. Tempo is refined from the tracked beats by least squares.

use crate::onset::Novelty;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TempoCandidate {
    pub bpm: f64,
    /// Relative score; the candidates of one estimate sum to 1.
    pub score: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct TempoParams {
    pub min_bpm: f64,
    pub max_bpm: f64,
    /// Centre of the log-normal tempo prior.
    pub prior_bpm: f64,
    /// Width of the prior in octaves (one standard deviation).
    pub prior_octaves: f64,
    /// Beat tracker tightness (higher = steadier tempo).
    pub tightness: f64,
    /// Weight of the k-th multiple of a lag is 1/k^decay (higher = trust the beat lag itself more).
    pub multiples_decay: f64,
}

impl Default for TempoParams {
    fn default() -> Self {
        TempoParams { min_bpm: 45.0, max_bpm: 240.0, prior_bpm: 110.0, prior_octaves: 1.0, tightness: 80.0, multiples_decay: 1.0 }
    }
}

/// Novelty curve prepared for periodicity analysis: local mean removed, half-wave rectified, unit std,
/// restricted to the active region. Returns (curve, first frame index).
pub fn prepare(nov: &Novelty) -> (Vec<f32>, usize) {
    let v = &nov.values;
    let n = v.len();
    if n == 0 {
        return (vec![], 0);
    }
    let half = (0.25 * nov.fps) as usize;
    let m = crate::dsp::moving_average(v, half);
    let mut o: Vec<f32> = v.iter().zip(&m).map(|(a, b)| (a - b).max(0.0)).collect();
    // active region: frames above the gate with some novelty
    let thr = crate::dsp::percentile(&o, 0.98) * 0.1;
    let first = o.iter().position(|&x| x > thr).unwrap_or(0).saturating_sub((0.05 * nov.fps) as usize);
    let last = o.iter().rposition(|&x| x > thr).unwrap_or(n - 1);
    let last = (last + (0.3 * nov.fps) as usize).min(n - 1);
    o = o[first..=last].to_vec();
    let mean = o.iter().sum::<f32>() / o.len().max(1) as f32;
    let std = (o.iter().map(|a| (a - mean) * (a - mean)).sum::<f32>() / o.len().max(1) as f32)
        .sqrt()
        .max(1e-9);
    for x in o.iter_mut() {
        *x /= std;
    }
    (o, first)
}

fn acf(o: &[f32], max_lag: usize) -> Vec<f32> {
    let n = o.len();
    let mean = o.iter().sum::<f32>() / n.max(1) as f32;
    let c: Vec<f32> = o.iter().map(|x| x - mean).collect();
    let e0 = c.iter().map(|x| x * x).sum::<f32>() / n.max(1) as f32;
    (0..=max_lag.min(n.saturating_sub(1)))
        .map(|l| {
            let mut s = 0.0f32;
            for i in 0..n - l {
                s += c[i] * c[i + l];
            }
            s / ((n - l) as f32 * e0.max(1e-9))
        })
        .collect()
}

fn interp(a: &[f32], x: f64) -> f32 {
    if x < 0.0 || x >= (a.len() - 1) as f64 {
        return 0.0;
    }
    let i = x.floor() as usize;
    let f = (x - i as f64) as f32;
    a[i] * (1.0 - f) + a[i + 1] * f
}

/// Periodicity score of a tempo (without prior).
pub struct TempoScorer {
    acf: Vec<f32>,
    fps: f64,
    pub frames: usize,
    decay: f64,
}

impl TempoScorer {
    pub fn new(nov: &Novelty, p: &TempoParams) -> Self {
        let (o, _) = prepare(nov);
        let max_lag = ((60.0 / p.min_bpm) * nov.fps * 4.0) as usize;
        let max_lag = max_lag.min(o.len().saturating_sub(2)).max(4);
        TempoScorer { acf: acf(&o, max_lag), fps: nov.fps, frames: o.len(), decay: p.multiples_decay }
    }
    pub fn raw(&self, bpm: f64) -> f32 {
        let lag = 60.0 * self.fps / bpm;
        let mut s = 0.0;
        let mut wsum = 0.0;
        // limit to lags we can measure reliably (at least 2 repetitions inside the signal)
        let lim = (self.frames as f64 / 2.0).min((self.acf.len() - 1) as f64);
        for k in 1..=4 {
            let l = lag * k as f64;
            if l > lim {
                break;
            }
            // peak-pick in a small neighbourhood (tempo drift blurs the peak)
            let r = (l * 0.02).max(1.0);
            let mut best = f32::MIN;
            let steps = 6;
            for j in -steps..=steps {
                best = best.max(interp(&self.acf, l + r * j as f64 / steps as f64));
            }
            let w = (k as f64).powf(-self.decay) as f32;
            s += w * best;
            wsum += w;
        }
        if wsum == 0.0 { 0.0 } else { s / wsum }
    }
}

pub fn prior(bpm: f64, p: &TempoParams) -> f64 {
    let z = (bpm / p.prior_bpm).log2() / p.prior_octaves;
    (-0.5 * z * z).exp()
}

/// Ranked tempo candidates from a novelty curve.
pub fn candidates(nov: &Novelty, p: &TempoParams) -> Vec<TempoCandidate> {
    let sc = TempoScorer::new(nov, p);
    candidates_from(&sc, p)
}

pub fn candidates_from(sc: &TempoScorer, p: &TempoParams) -> Vec<TempoCandidate> {
    let mut grid = vec![];
    let mut b = p.min_bpm;
    while b <= p.max_bpm {
        grid.push(b);
        b *= 1.0025;
    }
    let scores: Vec<f64> = grid.iter().map(|&b| (sc.raw(b).max(0.0) as f64) * prior(b, p)).collect();
    let mut peaks: Vec<(f64, f64)> = vec![];
    for i in 1..grid.len() - 1 {
        if scores[i] >= scores[i - 1] && scores[i] >= scores[i + 1] && scores[i] > 0.0 {
            peaks.push((grid[i], scores[i]));
        }
    }
    peaks.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let mut chosen: Vec<(f64, f64)> = vec![];
    for pk in peaks {
        if chosen.iter().all(|c| (c.0 / pk.0).ln().abs() > 0.04) {
            chosen.push(pk);
        }
        if chosen.len() >= 3 {
            break;
        }
    }
    if chosen.is_empty() {
        return vec![TempoCandidate { bpm: 120.0, score: 1.0 }];
    }
    let best = chosen[0].0;
    for ratio in [0.5, 2.0] {
        let b = best * ratio;
        if b >= p.min_bpm * 0.99 && b <= p.max_bpm * 1.01 && chosen.iter().all(|c| (c.0 / b).ln().abs() > 0.04) {
            let s = (sc.raw(b).max(0.0) as f64) * prior(b, p);
            chosen.push((b, s.max(1e-4)));
        }
    }
    chosen.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    chosen.truncate(4);
    let total: f64 = chosen.iter().map(|c| c.1).sum::<f64>().max(1e-9);
    chosen.iter().map(|c| TempoCandidate { bpm: c.0, score: (c.1 / total) as f32 }).collect()
}

/// Dynamic-programming beat tracking at a given tempo. Returns beat times in seconds.
pub fn track(nov: &Novelty, bpm: f64, p: &TempoParams) -> Vec<f64> {
    let (o, first) = prepare(nov);
    track_frames(&o, nov.fps, bpm, p.tightness).iter().map(|&f| (f + first) as f64 / nov.fps).collect()
}

/// Beat tracking on a prepared curve; returns frame indices into `o`.
fn track_frames(o: &[f32], fps: f64, bpm: f64, tightness: f64) -> Vec<usize> {
    let n = o.len();
    if n < 4 {
        return vec![];
    }
    let period = 60.0 * fps / bpm;
    let lo = (period * 0.5).round() as usize;
    let hi = (period * 2.0).round() as usize;
    let mut cs = vec![0.0f64; n];
    let mut back = vec![usize::MAX; n];
    for t in 0..n {
        let mut best = 0.0f64;
        let mut arg = usize::MAX;
        if t >= lo {
            let a = t.saturating_sub(hi);
            for prev in a..=t - lo {
                let r = (t - prev) as f64 / period;
                let s = cs[prev] - tightness * r.ln().powi(2);
                if arg == usize::MAX || s > best {
                    best = s;
                    arg = prev;
                }
            }
        }
        if arg != usize::MAX && best > 0.0 {
            cs[t] = o[t] as f64 + best;
            back[t] = arg;
        } else {
            cs[t] = o[t] as f64;
        }
    }
    // end: best score in the last period
    let tail = (n as f64 - period).max(0.0) as usize;
    let mut end = tail;
    for t in tail..n {
        if cs[t] > cs[end] {
            end = t;
        }
    }
    let mut beats = vec![end];
    let mut t = end;
    while back[t] != usize::MAX {
        t = back[t];
        beats.push(t);
    }
    beats.reverse();
    beats
}

/// How the onsets fall on one tempo reading's own grid: mean novelty (unit std) at the beats and at
/// their half, quarter and third subdivisions, and the share of beats that carry an onset.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct GridFeatures {
    pub bpm: f64,
    /// Periodicity (autocorrelation over lag multiples), without prior.
    pub acf: f32,
    pub on: f32,
    pub half: f32,
    pub quarter: f32,
    pub third: f32,
    /// Onsets on the first and on the second third of the beat. A shuffle fills only the second; a 3:2
    /// misreading of straight playing fills both.
    pub third1: f32,
    pub third2: f32,
    /// Share of beats with an onset (novelty above 1 std near the beat).
    pub cover: f32,
    /// Chord/accent repetition every 4 beats against every 3 beats (bar-level evidence).
    pub bar4: f32,
    /// Bar-level evidence: how much more alike the onset patterns of beats 4 apart are than of beats
    /// 3 apart (mean cosine similarity of per-beat subdivision profiles).
    pub bar: f32,
}

fn grid_features_frames(o: &[f32], fps: f64, beats: &[usize]) -> [f32; 8] {
    if beats.len() < 3 {
        return [0.0; 8];
    }
    let w = (0.02 * fps).round() as isize;
    let at = |x: f64| -> f32 {
        let c = x.round() as isize;
        let mut m = 0.0f32;
        for j in c - w..=c + w {
            if j >= 0 && (j as usize) < o.len() {
                m = m.max(o[j as usize]);
            }
        }
        m
    };
    let fr = [0.0, 0.5, 0.25, 0.75, 1.0 / 3.0, 2.0 / 3.0];
    let mut acc = [0.0f32; 6];
    let mut cover = 0usize;
    let k = beats.len() - 1;
    let mut prof: Vec<[f32; 6]> = Vec::with_capacity(k);
    for i in 0..k {
        let a = beats[i] as f64;
        let d = (beats[i + 1] - beats[i]) as f64;
        let mut v = [0.0f32; 6];
        for (j, f) in fr.iter().enumerate() {
            v[j] = at(a + f * d);
            acc[j] += v[j];
        }
        prof.push(v);
        if at(a) > 1.0 {
            cover += 1;
        }
    }
    let m = |j: usize| acc[j] / k as f32;
    let sim = |l: usize| -> f32 {
        if prof.len() <= l + 2 {
            return 0.0;
        }
        let mut s = 0.0;
        for i in 0..prof.len() - l {
            let (a, b) = (&prof[i], &prof[i + l]);
            let ab: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
            let aa: f32 = a.iter().map(|x| x * x).sum();
            let bb: f32 = b.iter().map(|x| x * x).sum();
            s += ab / (aa * bb).sqrt().max(1e-6);
        }
        s / (prof.len() - l) as f32
    };
    let bar = sim(4) - sim(3);
    [m(0), m(1), 0.5 * (m(2) + m(3)), 0.5 * (m(4) + m(5)), m(4), m(5), cover as f32 / k as f32, bar]
}

/// Features of one tempo reading (tracks beats at `bpm` on the prepared curve).
pub fn grid_features(nov: &Novelty, sc: &TempoScorer, bpm: f64, p: &TempoParams) -> (GridFeatures, Vec<f64>) {
    let (o, first) = prepare(nov);
    features_on(&o, first, nov.fps, sc, bpm, p)
}

fn features_on(o: &[f32], first: usize, fps: f64, sc: &TempoScorer, bpm: f64, p: &TempoParams) -> (GridFeatures, Vec<f64>) {
    let fr = track_frames(o, fps, bpm, p.tightness);
    let [on, half, quarter, third, third1, third2, cover, bar] = grid_features_frames(o, fps, &fr);
    let secs: Vec<f64> = fr.iter().map(|&f| (f + first) as f64 / fps).collect();
    let mut b = bpm;
    if let Some((_, period)) = fit_grid(&secs) {
        if secs.len() >= 4 && period > 0.0 && ((60.0 / period) / bpm - 1.0).abs() < 0.06 {
            b = 60.0 / period;
        }
    }
    (GridFeatures { bpm: b, acf: sc.raw(bpm), on, half, quarter, third, third1, third2, cover, bar4: 0.0, bar }, secs)
}

const POOL_RATIOS: &[f64] = &[1.0, 0.5, 2.0, 2.0 / 3.0, 1.5, 0.75, 4.0 / 3.0];

/// The candidate pool for re-ranking: the periodicity peaks and their 1:2, 2:1, 2:3 and 3:2 relatives.
pub fn pool(nov: &Novelty, p: &TempoParams) -> Vec<GridFeatures> {
    let sc = TempoScorer::new(nov, p);
    let base = candidates_from(&sc, p);
    let (o, first) = prepare(nov);
    let mut bpms: Vec<(f64, f64)> = vec![];
    for c in base.iter().take(3) {
        for r in POOL_RATIOS {
            let b = c.bpm * r;
            if b >= p.min_bpm * 0.99 && b <= p.max_bpm * 1.01 && bpms.iter().all(|x| (x.0 / b).ln().abs() > 0.03) {
                bpms.push((b, *r));
            }
        }
    }
    let mut out: Vec<GridFeatures> = vec![];
    for (b, r) in bpms {
        let mut f = features_on(&o, first, nov.fps, &sc, b, p).0;
        f.bar4 = r as f32;
        out.push(f);
    }
    out
}

/// Least-squares tempo from beat times (bpm) and the fitted line (t0, period).
pub fn fit_grid(beats: &[f64]) -> Option<(f64, f64)> {
    let n = beats.len();
    if n < 2 {
        return None;
    }
    let xm = (n - 1) as f64 / 2.0;
    let ym = beats.iter().sum::<f64>() / n as f64;
    let mut sxy = 0.0;
    let mut sxx = 0.0;
    for (i, &b) in beats.iter().enumerate() {
        sxy += (i as f64 - xm) * (b - ym);
        sxx += (i as f64 - xm).powi(2);
    }
    let period = sxy / sxx;
    Some((ym - period * xm, period))
}

/// Weights of the re-ranker (see `rerank_score`). Tuned on the simulated set (seed 1), a swung variant
/// of it and the GuitarSet excerpts; never on the owner's takes.
const W_ACF: f64 = 0.275;
const W_QUARTER: f64 = 0.045;
const W_THIRD_MIN: f64 = -0.654;
const W_THIRD_MAX: f64 = 0.049;
const W_COVER: f64 = -0.119;
const W_PRIOR: f64 = 0.378;
const W_BAR: f64 = 0.28;
/// Centre of the prior used between relatives (bpm).
const RERANK_PRIOR_BPM: f64 = 120.0;

/// Score of one reading among its pool. Periodicity is relative to the pool's best, onset strengths
/// relative to the strongest on-beat mean in the pool. Onsets on both thirds of the beat count against a
/// reading (a wrong 3:2 reading of straight playing); onsets on only one third (a shuffle) do not.
fn rerank_score(f: &GridFeatures, max_acf: f32, max_on: f32) -> f64 {
    let ma = max_acf.max(1e-6) as f64;
    let mo = max_on.max(1e-6) as f64 + 1e-6;
    let tmin = f.third1.min(f.third2) as f64 / mo;
    let tmax = f.third1.max(f.third2) as f64 / mo;
    let lp = -(f.bpm / RERANK_PRIOR_BPM).log2().powi(2);
    W_ACF * (f.acf.max(0.0) as f64 / ma)
        + W_QUARTER * (f.quarter as f64 / mo)
        + W_THIRD_MIN * tmin
        + W_THIRD_MAX * tmax
        + W_COVER * f.cover as f64
        + W_PRIOR * lp
        + W_BAR * f.bar as f64
}

/// Tempo estimate with alternatives and beats (in-house).
///
/// The periodicity peaks and their 1:2, 2:1, 2:3, 3:2, 3:4 and 4:3 relatives form a pool; beats are
/// tracked at each, and the readings are re-ranked by how the onsets fall on each one's own grid
/// (beat, half, quarter and third positions), its periodicity and a mild tempo prior.
pub fn estimate(nov: &Novelty, p: &TempoParams) -> (Vec<TempoCandidate>, Vec<f64>) {
    let sc = TempoScorer::new(nov, p);
    let base = candidates_from(&sc, p);
    let (o, first) = prepare(nov);
    if o.len() < 8 {
        let beats = track(nov, base[0].bpm, p);
        return (base, beats);
    }
    let mut bpms: Vec<f64> = vec![];
    for c in base.iter().take(3) {
        for r in POOL_RATIOS {
            let b = c.bpm * r;
            if b >= p.min_bpm * 0.99 && b <= p.max_bpm * 1.01 && bpms.iter().all(|x| (x / b).ln().abs() > 0.03) {
                bpms.push(b);
            }
        }
    }
    let pool: Vec<(GridFeatures, Vec<f64>)> = bpms.iter().map(|&b| features_on(&o, first, nov.fps, &sc, b, p)).collect();
    let max_acf = pool.iter().map(|x| x.0.acf).fold(0.0f32, f32::max);
    let max_on = pool.iter().map(|x| x.0.on).fold(0.0f32, f32::max);
    let mut scored: Vec<(f64, usize)> =
        pool.iter().enumerate().map(|(i, x)| (rerank_score(&x.0, max_acf, max_on), i)).collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    // candidate list: distinct readings in score order (the first is the winner); scores are a softmax
    let mut out: Vec<(f64, f64)> = vec![];
    for &(s, i) in &scored {
        let b = pool[i].0.bpm;
        if out.iter().all(|x| (x.0 / b).ln().abs() > 0.03) {
            out.push((b, s));
        }
        if out.len() >= 4 {
            break;
        }
    }
    // the winner's half and double stay on offer (the window shows the candidates as buttons)
    let win = out[0].0;
    for r in [0.5, 2.0] {
        let b = win * r;
        if b >= p.min_bpm * 0.99 && b <= p.max_bpm * 1.01 && out.iter().all(|x| (x.0 / b).ln().abs() > 0.03) {
            let s = scored.iter().find(|x| (pool[x.1].0.bpm / b).ln().abs() < 0.03).map(|x| x.0);
            out.push((b, s.unwrap_or(out[0].1 - 1.0)));
        }
    }
    let top = out[0].1;
    let w: Vec<f64> = out.iter().map(|x| ((x.1 - top) * 20.0).exp()).collect();
    let total: f64 = w.iter().sum::<f64>().max(1e-12);
    let cands = out.iter().zip(&w).map(|(x, w)| TempoCandidate { bpm: x.0, score: (w / total) as f32 }).collect();
    let beats = pool[scored[0].1].1.clone();
    (cands, beats)
}

/// Tempo from a list of beat times that may have missed or extra beats: median inter-beat interval,
/// then a least-squares fit of beat time against beat index, where the index is counted in units of
/// the median interval (so a missed beat does not bend the fit).
pub fn bpm_from_beats(beats: &[f64]) -> Option<f64> {
    if beats.len() < 3 {
        return None;
    }
    let mut ibi: Vec<f64> = beats.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0.0).collect();
    ibi.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let med = ibi[ibi.len() / 2];
    let mut idx = 0.0;
    let mut pts = vec![(0.0, beats[0])];
    for w in beats.windows(2) {
        let k = ((w[1] - w[0]) / med).round().max(1.0);
        idx += k;
        pts.push((idx, w[1]));
    }
    let n = pts.len() as f64;
    let mx = pts.iter().map(|p| p.0).sum::<f64>() / n;
    let my = pts.iter().map(|p| p.1).sum::<f64>() / n;
    let sxy: f64 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let sxx: f64 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
    if sxx <= 0.0 {
        return Some(60.0 / med);
    }
    Some(60.0 / (sxy / sxx))
}

/// Share of the in-house winner's score a candidate needs before an external tracker may promote it.
const COMBINE_FLOOR: f32 = 0.5;

/// Picks the final tempo from in-house candidates and an external tracker's tempo (beat-this).
/// A candidate that agrees (within 3%) with the external tempo is promoted to first place, keeping its
/// own bpm; a half/double of a candidate is inserted as the external tempo. Either needs the candidate to
/// be plausible: it must score at least `COMBINE_FLOOR` of the winner. Otherwise the
/// in-house winner is kept. Returns the re-ranked candidate list.
pub fn combine(inhouse: &[TempoCandidate], external: Option<f64>) -> Vec<TempoCandidate> {
    let mut c = inhouse.to_vec();
    let Some(mut e) = external else { return c };
    // fast trackers often lock onto eighths of a moderate groove; a beginner's riff above 160 bpm is
    // rarer than one at half that, so fold very fast external tempos down an octave
    if e > 160.0 {
        e /= 2.0;
    }
    let near = |a: f64, b: f64| (a / b - 1.0).abs() < 0.03;
    // only readings the in-house ranking finds plausible may be promoted
    let floor = c.first().map(|x| x.score).unwrap_or(0.0) * COMBINE_FLOOR;
    if let Some(i) = c.iter().position(|x| near(x.bpm, e) && x.score >= floor) {
        let mut win = c.remove(i);
        // the in-house bpm is kept: it is refined from its own tracked beats and is the more exact one
        win.score = win.score.max(c.first().map(|x| x.score).unwrap_or(0.0) * 1.01);
        c.insert(0, win);
    } else if c.iter().any(|x| x.score >= floor && (near(x.bpm * 2.0, e) || near(x.bpm / 2.0, e))) {
        c.insert(0, TempoCandidate { bpm: e, score: c[0].score * 1.01 });
    }
    let total: f32 = c.iter().map(|x| x.score).sum();
    for x in c.iter_mut() {
        x.score /= total.max(1e-9);
    }
    c
}
