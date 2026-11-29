//! Best pass: when a phrase was played several times, measure every pass and rank them.
//!
//! Features per pass:
//! * **steadiness**: residual (ms) of the pass's onsets against its own best-fit straight grid
//!   (tempo and phase free, slots of the shared subdivision) — sloppy, rushed or dragged playing
//!   scores high;
//! * **agreement**: how well its rhythm (onset slots) matches the other passes (F-measure);
//! * **harmony**: per-beat pitch-class profile against the median of all passes, plus the share of
//!   energy outside the key of the pooled passes — wrong notes show up here;
//! * **clipping**: flat-topped runs at full scale.

use analyze::chroma::{self, Chroma, cosine};
use analyze::key;
use analyze::onset::{self, Onset};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassFeatures {
    pub onsets: usize,
    pub steadiness_ms: f64,
    /// Fitted tempo of the pass.
    pub bpm: f64,
    pub agreement: f64,
    pub harmony: f64,
    /// Beats whose pitch content disagrees with the other passes.
    pub odd_beats: usize,
    /// Share of pitch-class energy outside the key (0..1).
    pub out_of_key: f64,
    /// Clipped (flat-topped) runs per second.
    pub clip_runs_per_s: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassRank {
    pub index: usize,
    /// Lower is better.
    pub penalty: f64,
    pub features: PassFeatures,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RankWeights {
    pub per_ms_unsteady: f64,
    pub disagreement: f64,
    pub disharmony: f64,
    pub per_odd_beat: f64,
    pub out_of_key: f64,
    pub per_clip_run_s: f64,
}

impl Default for RankWeights {
    fn default() -> Self {
        RankWeights {
            per_ms_unsteady: 0.2,
            disagreement: 4.0,
            disharmony: 25.0,
            per_odd_beat: 0.6,
            out_of_key: 60.0,
            per_clip_run_s: 1.0,
        }
    }
}

/// Least-squares straight grid through onsets at slots of `slot` seconds (nominal).
/// Returns (first slot time, fitted slot length, slot indices, residual rms seconds).
pub fn fit_line(times: &[f64], slot: f64) -> (f64, f64, Vec<i64>, f64) {
    if times.len() < 2 {
        return (times.first().copied().unwrap_or(0.0), slot, vec![0; times.len()], 0.0);
    }
    let mut a = times[0];
    let mut b = slot;
    let mut q: Vec<i64> = vec![];
    for _ in 0..4 {
        q = times.iter().map(|t| ((t - a) / b).round() as i64).collect();
        let n = times.len() as f64;
        let mq = q.iter().map(|&v| v as f64).sum::<f64>() / n;
        let mt = times.iter().sum::<f64>() / n;
        let sqq = q.iter().map(|&v| (v as f64 - mq).powi(2)).sum::<f64>();
        if sqq <= 0.0 {
            break;
        }
        let sqt = q.iter().zip(times).map(|(&v, t)| (v as f64 - mq) * (t - mt)).sum::<f64>();
        let nb = sqt / sqq;
        // keep the fitted slot within 10% of nominal (a pass is not at another tempo)
        b = nb.clamp(slot * 0.9, slot * 1.1);
        a = mt - b * mq;
    }
    let res = (q.iter().zip(times).map(|(&v, t)| (t - (a + b * v as f64)).powi(2)).sum::<f64>() / times.len() as f64).sqrt();
    (a, b, q, res)
}

fn f_measure(a: &[i64], b: &[i64]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let sb: std::collections::HashSet<i64> = b.iter().copied().collect();
    let hits = a.iter().filter(|v| sb.contains(v)).count() as f64;
    2.0 * hits / (a.len() + b.len()) as f64
}

fn clip_runs(x: &[f32]) -> usize {
    let mut runs = 0;
    let mut k = 0;
    for w in x.windows(2) {
        if w[0].abs() > 0.5 && (w[0] - w[1]).abs() < 1e-6 {
            k += 1;
            if k == 2 {
                runs += 1;
            }
        } else {
            k = 0;
        }
    }
    runs
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if v.is_empty() {
        0.0
    } else if v.len() % 2 == 1 {
        v[v.len() / 2]
    } else {
        0.5 * (v[v.len() / 2 - 1] + v[v.len() / 2])
    }
}

/// Sharpens onset times to ~1 ms: within -30..+15 ms of each detected onset, finds where the
/// 1 ms energy envelope first rises past half-way (in dB) between the local floor and the peak.
pub fn refine(x: &[f32], sr: u32, ons: Vec<Onset>) -> Vec<Onset> {
    let hop = (sr as usize / 1000).max(1);
    let env: Vec<f32> = x
        .chunks(hop)
        .map(|c| 10.0 * ((c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32) + 1e-12).log10())
        .collect();
    let mut out = ons;
    for o in out.iter_mut() {
        let c = (o.time * 1000.0).round() as i64;
        let a = (c - 30).max(0) as usize;
        let b = ((c + 15).max(0) as usize).min(env.len());
        if b <= a + 3 {
            continue;
        }
        let w = &env[a..b];
        let (pk_i, pk) = w.iter().enumerate().fold((0, f32::MIN), |m, (i, &v)| if v > m.1 { (i, v) } else { m });
        let floor = w[..=pk_i].iter().fold(f32::MAX, |m, &v| m.min(v));
        if pk - floor < 6.0 {
            continue;
        }
        let thr = floor + 0.5 * (pk - floor);
        if let Some(i) = w[..=pk_i].iter().rposition(|&v| v < thr) {
            o.time = (a + i + 1) as f64 / 1000.0;
        }
    }
    out
}

/// Ranks passes (each a separate buffer starting just before its first attack) played at about
/// `bpm`. Best first.
pub fn rank(passes: &[&[f32]], sr: u32, bpm: f64, w: &RankWeights) -> Vec<PassRank> {
    let n = passes.len();
    let ons: Vec<Vec<Onset>> = passes.iter().map(|x| onset::onsets(x, sr)).collect();
    // The tempo handed in may be off by 3:2 or 2:1 (free playing). Pick the grid (tempo
    // candidate x subdivision) on which the pooled onsets sit best, measured as mean |error| as
    // a share of the slot: a too-coarse grid leaves onsets between slots, a too-fine one makes
    // the same millisecond error a larger share of a smaller slot.
    let mut best = (f64::INFINITY, 60.0 / bpm, 0.5);
    // scan 0.5x..2x of the given tempo in 1% steps; a small bias keeps near-ties at the given tempo
    for step in -70i32..=70 {
        let ratio = 1.01f64.powi(step);
        let bias = 1.0 + 0.04 * (ratio.ln().abs() / 2f64.ln());
        let beat_c = 60.0 / (bpm * ratio);
        for &sub_c in &[0.5, 0.25] {
            let mut err = 0.0;
            let mut cnt = 0.0;
            for o in &ons {
                let t: Vec<f64> = o.iter().map(|x| x.time).collect();
                let (a, b, q, _) = fit_line(&t, beat_c * sub_c);
                for (ti, qi) in t.iter().zip(&q) {
                    err += ((ti - (a + b * *qi as f64)) / b).abs();
                    cnt += 1.0;
                }
            }
            let score = if cnt > 0.0 { err / cnt * bias * if sub_c < 0.5 { 1.05 } else { 1.0 } } else { f64::INFINITY };
            if score < best.0 {
                best = (score, beat_c, sub_c);
            }
        }
    }
    let (beat, sub) = (best.1, best.2);
    let fits: Vec<(f64, f64, Vec<i64>, f64)> =
        ons.iter().map(|o| fit_line(&o.iter().map(|x| x.time).collect::<Vec<_>>(), beat * sub)).collect();
    // Steadiness on the shared rhythm only: slots that a majority of passes play. Extra or
    // missing detections (a strum read as two onsets) would otherwise add noise to the measure.
    let steady: Vec<f64> = {
        let mut count: std::collections::HashMap<i64, usize> = Default::default();
        for f in &fits {
            let set: std::collections::HashSet<i64> = f.2.iter().copied().collect();
            for v in set {
                *count.entry(v).or_default() += 1;
            }
        }
        let need = n / 2 + 1;
        (0..n)
            .map(|i| {
                let t: Vec<f64> = ons[i].iter().map(|x| x.time).collect();
                let mut seen = std::collections::HashSet::new();
                let keep: Vec<f64> = t
                    .iter()
                    .zip(&fits[i].2)
                    .filter(|(_, q)| count.get(q).copied().unwrap_or(0) >= need && seen.insert(**q))
                    .map(|(t, _)| *t)
                    .collect();
                if keep.len() >= 3 { fit_line(&keep, beat * sub).3 } else { fits[i].3 }
            })
            .collect()
    };
    let chs: Vec<Chroma> = passes.iter().map(|x| chroma::chroma(x, sr)).collect();
    // per-beat profiles on each pass's own grid
    let per_slot = (1.0 / sub).round() as i64;
    let beats_of = |i: usize| -> Vec<[f32; 12]> {
        let (a, b, ref q, _) = fits[i];
        let nb = q.last().map(|&v| v / per_slot + 1).unwrap_or(0).max(1);
        (0..nb)
            .map(|k| {
                let t0 = a + (k * per_slot) as f64 * b;
                chs[i].mean(t0, t0 + per_slot as f64 * b).0
            })
            .collect()
    };
    let profiles: Vec<Vec<[f32; 12]>> = (0..n).map(beats_of).collect();
    let common = profiles.iter().map(|p| p.len()).min().unwrap_or(0);
    let mut consensus = vec![[0.0f32; 12]; common];
    for k in 0..common {
        for c in 0..12 {
            consensus[k][c] = median(profiles.iter().map(|p| p[k][c]).collect());
        }
    }
    // pooled key
    let mut pooled = [0.0f32; 12];
    for ch in &chs {
        let t = ch.total();
        let s: f32 = t.iter().sum::<f32>().max(1e-9);
        for c in 0..12 {
            pooled[c] += t[c] / s;
        }
    }
    let k = key::estimate(&pooled, &[]);
    let scale = k.key.scale();
    let mut out = vec![];
    for i in 0..n {
        let (_, b, ref q, _) = fits[i];
        let res = steady[i];
        let agreement = if n > 1 {
            (0..n).filter(|&j| j != i).map(|j| f_measure(q, &fits[j].2)).sum::<f64>() / (n - 1) as f64
        } else {
            1.0
        };
        let cos: Vec<f32> = (0..common).map(|k| cosine(&profiles[i][k], &consensus[k])).collect();
        let harmony = if cos.is_empty() { 1.0 } else { cos.iter().sum::<f32>() as f64 / cos.len() as f64 };
        let odd = cos.iter().filter(|&&c| c < 0.9).count();
        let tot = chs[i].total();
        let s: f32 = tot.iter().sum::<f32>().max(1e-9);
        let ok: f32 = scale.iter().map(|&pc| tot[pc as usize]).sum();
        let out_of_key = (1.0 - ok / s) as f64;
        let dur = passes[i].len() as f64 / sr as f64;
        let clip = clip_runs(passes[i]) as f64 / dur.max(1e-3);
        let f = PassFeatures {
            onsets: ons[i].len(),
            steadiness_ms: res * 1000.0,
            bpm: 60.0 / (b / sub),
            agreement,
            harmony,
            odd_beats: odd,
            out_of_key,
            clip_runs_per_s: clip,
        };
        out.push((i, f));
    }
    // out-of-key relative to the cleanest pass (the music itself may use outside notes)
    // Defects are scored relative to the typical pass (median) with a dead zone, so that small
    // measurement noise in harmony/agreement does not outweigh real timing differences.
    let med = |f: &dyn Fn(&PassFeatures) -> f64| -> f64 {
        let mut v: Vec<f64> = out.iter().map(|(_, x)| f(x)).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        if v.len() % 2 == 1 { v[v.len() / 2] } else { 0.5 * (v[v.len() / 2 - 1] + v[v.len() / 2]) }
    };
    let ook_min = out.iter().map(|(_, f)| f.out_of_key).fold(1.0, f64::min);
    let steady_med = med(&|f| f.steadiness_ms);
    let harm_med = med(&|f| f.harmony);
    let agree_med = med(&|f| f.agreement);
    let odd_med = med(&|f| f.odd_beats as f64);
    let mut ranks: Vec<PassRank> = out
        .into_iter()
        .map(|(i, f)| {
            let mut notes = vec![];
            let pen = w.per_ms_unsteady * f.steadiness_ms
                + w.disagreement * (agree_med - f.agreement - 0.05).max(0.0)
                + w.disharmony * (harm_med - f.harmony - 0.01).max(0.0)
                + w.per_odd_beat * (f.odd_beats as f64 - odd_med - 1.0).max(0.0)
                + w.out_of_key * (f.out_of_key - ook_min - 0.02).max(0.0)
                + w.per_clip_run_s * f.clip_runs_per_s.min(50.0);
            if f.steadiness_ms > 1.8 * steady_med && f.steadiness_ms > 12.0 {
                notes.push(format!("unsteady ({:.0} ms)", f.steadiness_ms));
            }
            if f.odd_beats > 0 {
                notes.push(format!("{} beat(s) with different notes", f.odd_beats));
            }
            if f.out_of_key - ook_min > 0.04 {
                notes.push("notes outside the key".into());
            }
            if f.clip_runs_per_s > 0.5 {
                notes.push("clipped".into());
            }
            if f.agreement < 0.8 && n > 2 {
                notes.push("rhythm differs from the other passes".into());
            }
            PassRank { index: i, penalty: pen, features: f, notes }
        })
        .collect();
    ranks.sort_by(|a, b| a.penalty.partial_cmp(&b.penalty).unwrap());
    ranks
}
