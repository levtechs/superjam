//! Tighten: every onset gets a marker pulled toward its nearest grid slot by a strength (default
//! 0.75). Markers are data; the as-played audio is never changed. Rendering is offline:
//!
//! * the audio is cut into segments that start `pre_s` before each attack;
//! * each segment's head (the attack, `attack_keep_s`) is copied untouched, only shifted;
//! * the rest of the segment is fitted to its new length by one of
//!   - **Slice**: cut short (crossfaded into the next attack) or, when it must get longer, the
//!     decayed tail is stretched with WSOLA;
//!   - **Wsola**: the whole body is time-stretched with in-house WSOLA (pitch kept);
//!   - **Hybrid** (default): short, decayed notes are sliced; notes still sounding at the next
//!     attack (sustained) are stretched.
//! * segments are joined with short crossfades placed just before the next attack.

use analyze::BeatGrid;
use analyze::onset::Onset;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StretchMethod {
    Slice,
    Wsola,
    Hybrid,
}

/// Which grid the slots come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GridMode {
    /// Straight-line (steady tempo) grid: the result locks to the project tempo and loops.
    Steady,
    /// The tracked beats (follow the player's drift); only the jitter is tightened.
    Tracked,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct TightenParams {
    /// 0 = as played, 1 = hard quantise.
    pub strength: f64,
    /// Grid slot size in beats (0.5 = eighths). `None` = choose from the playing.
    pub subdivision: Option<f64>,
    pub method: StretchMethod,
    pub grid: GridMode,
    /// Segments start this long before each attack (the cut lies in the quiet before the pick).
    pub pre_s: f64,
    /// Length of the attack copied unchanged at the start of every segment.
    pub attack_keep_s: f64,
    /// Crossfade at joins.
    pub xfade_s: f64,
    /// Onsets weaker than this (0..1) get no marker.
    pub min_strength: f32,
    /// A segment whose last 20 ms are within this many dB of its attack counts as sustained.
    pub sustain_db: f32,
    /// Markers never come closer together than this.
    pub min_gap_s: f64,
}

impl Default for TightenParams {
    fn default() -> Self {
        TightenParams {
            strength: 0.75,
            subdivision: None,
            method: StretchMethod::Hybrid,
            grid: GridMode::Steady,
            pre_s: 0.006,
            attack_keep_s: 0.025,
            xfade_s: 0.004,
            min_strength: 0.04,
            sustain_db: 18.0,
            min_gap_s: 0.03,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    /// As-played onset time (seconds in the source).
    pub source: f64,
    /// Where the onset goes in the tightened audio.
    pub target: f64,
    /// Grid slot it was pulled toward, in beats from bar one.
    pub slot_beat: f64,
    /// Time of that slot.
    pub slot_time: f64,
}

/// The non-destructive edit: markers plus everything needed to render.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TightenPlan {
    pub sr: u32,
    pub source_len: usize,
    pub subdivision: f64,
    pub params: TightenParams,
    pub markers: Vec<Marker>,
}

/// One segment as rendered (for artefact checks).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Join {
    /// Source position of the material fading in at the join, of the material fading out
    /// (equal for an in-phase continuation), and the join position in the output (samples).
    pub source: usize,
    pub head_source: usize,
    pub output: usize,
    /// Crossfade length (samples).
    pub xfade: usize,
    /// How the segment before the join was fitted.
    pub kind: SegmentKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SegmentKind {
    Copy,
    Cut,
    TailStretch,
    Stretch,
    /// Internal seam of a Cut segment (middle of the note removed).
    CutSeam,
}

pub struct Rendered {
    pub audio: Vec<f32>,
    pub joins: Vec<Join>,
    /// (source sample, output sample) knots of the time map.
    pub knots: Vec<(f64, f64)>,
}

/// Picks the coarsest slot size (beats) that fits the playing: 1, 1/2, 1/3, 1/4.
pub fn choose_subdivision(onsets: &[Onset], grid: &BeatGrid, mode: GridMode) -> f64 {
    let beats: Vec<f64> = onsets.iter().map(|o| beat_pos(grid, mode, o.time)).collect();
    if beats.is_empty() {
        return 0.5;
    }
    for s in [1.0, 0.5, 1.0 / 3.0, 0.25] {
        let err: f64 = beats.iter().map(|b| ((b / s) - (b / s).round()).abs()).sum::<f64>() / beats.len() as f64;
        if err < 0.12 {
            return s;
        }
    }
    0.25
}

/// Beat position (0 = bar one) of a time on the chosen grid.
pub fn beat_pos(g: &BeatGrid, mode: GridMode, t: f64) -> f64 {
    match mode {
        GridMode::Steady => g.beat_of(t),
        GridMode::Tracked => {
            let b = &g.beats;
            if b.len() < 2 {
                return g.beat_of(t);
            }
            let i = b.partition_point(|&x| x <= t).clamp(1, b.len() - 1);
            let (a, c) = (b[i - 1], b[i]);
            (i - 1) as f64 + (t - a) / (c - a) - g.downbeat as f64
        }
    }
}

/// Time of a beat position on the chosen grid.
pub fn beat_time(g: &BeatGrid, mode: GridMode, beat: f64) -> f64 {
    match mode {
        GridMode::Steady => g.time_of(beat),
        GridMode::Tracked => {
            let b = &g.beats;
            if b.len() < 2 {
                return g.time_of(beat);
            }
            let k = beat + g.downbeat as f64;
            let i = (k.floor() as i64).clamp(0, b.len() as i64 - 2) as usize;
            b[i] + (k - i as f64) * (b[i + 1] - b[i])
        }
    }
}

pub fn plan(onsets: &[Onset], grid: &BeatGrid, sr: u32, source_len: usize, p: &TightenParams) -> TightenPlan {
    let ons: Vec<Onset> = onsets.iter().copied().filter(|o| o.strength >= p.min_strength).collect();
    let sub = p.subdivision.unwrap_or_else(|| choose_subdivision(&ons, grid, p.grid));
    let mut markers: Vec<Marker> = vec![];
    for o in &ons {
        let b = beat_pos(grid, p.grid, o.time);
        let slot = (b / sub).round() * sub;
        let st = beat_time(grid, p.grid, slot);
        let mut target = o.time + p.strength * (st - o.time);
        if let Some(prev) = markers.last() {
            if o.time - prev.source < p.min_gap_s {
                continue; // a double-trigger of the same attack
            }
            // keep order and spacing: if the pull would cross or crowd the previous marker,
            // move this onset together with it
            if target < prev.target + p.min_gap_s.min(o.time - prev.source) {
                target = o.time + (prev.target - prev.source);
            }
        }
        if target - p.pre_s < 0.0 {
            target = o.time;
        }
        markers.push(Marker { source: o.time, target, slot_beat: slot, slot_time: st });
    }
    TightenPlan { sr, source_len, subdivision: sub, params: *p, markers }
}

impl TightenPlan {
    /// Marker shift statistics: (mean |shift|, max |shift|) in seconds.
    pub fn shift_stats(&self) -> (f64, f64) {
        let n = self.markers.len().max(1) as f64;
        let m = self.markers.iter().map(|m| (m.target - m.source).abs()).sum::<f64>() / n;
        let x = self.markers.iter().map(|m| (m.target - m.source).abs()).fold(0.0, f64::max);
        (m, x)
    }
    pub fn output_len(&self) -> usize {
        let last = self.markers.last().map(|m| m.target - m.source).unwrap_or(0.0);
        (self.source_len as f64 + last * self.sr as f64).round().max(0.0) as usize
    }
    /// Maps a source time to the tightened time (exact at the markers).
    pub fn map_time(&self, t: f64) -> f64 {
        if self.markers.is_empty() {
            return t;
        }
        let m = &self.markers;
        let i = m.partition_point(|k| k.source <= t);
        if i == 0 {
            let s = m[0].target - m[0].source;
            return if t > m[0].source - self.params.pre_s { t + s } else { t + s * (t / (m[0].source).max(1e-9)).clamp(0.0, 1.0) };
        }
        if i == m.len() {
            return t + (m[i - 1].target - m[i - 1].source);
        }
        let (a, b) = (m[i - 1], m[i]);
        a.target + (t - a.source) * (b.target - a.target) / (b.source - a.source)
    }
}

// ------------------------------------------------------------------ render

fn wsola_frame(sr: u32) -> usize {
    let n = (0.021 * sr as f64) as usize;
    n.next_power_of_two().max(256)
}

/// WSOLA time stretch of `y` to `out_len` samples. The first and last frames are pinned to the
/// start and end of `y`, so the output joins seamlessly to whatever precedes and follows `y`.
pub fn wsola(y: &[f32], out_len: usize, n: usize) -> Vec<f32> {
    let rs = y.len();
    if out_len == rs {
        return y.to_vec();
    }
    if rs < n + 2 || out_len < n + 2 {
        // too short to stretch: copy and fade out what does not fit / hold the end
        let mut v = vec![0.0; out_len];
        let k = rs.min(out_len);
        v[..k].copy_from_slice(&y[..k]);
        if out_len > rs && rs > 0 {
            // pad by repeating the tail with a crossfade
            let last = y[rs - 1];
            for (j, s) in v[rs..].iter_mut().enumerate() {
                *s = last * (1.0 - j as f32 / (out_len - rs) as f32);
            }
        }
        return v;
    }
    let hs = n / 2;
    let tol = (n / 4) as i64;
    let win: Vec<f32> =
        (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * (i as f32 + 0.5) / n as f32).cos()).collect();
    let mut out = vec![0.0f32; out_len];
    let mut wsum = vec![0.0f32; out_len];
    let span_o = (out_len - n) as f64;
    let span_i = (rs - n) as f64;
    let mut os: Vec<usize> = (0..).map(|k| k * hs).take_while(|&o| o < out_len - n).collect();
    os.push(out_len - n);
    let mut prev_p = 0usize;
    let mut prev_o = 0usize;
    for (k, &o) in os.iter().enumerate() {
        let p = if k == 0 {
            0
        } else if k == os.len() - 1 {
            rs - n
        } else {
            let nominal = (o as f64 * span_i / span_o).round() as i64;
            let nat = (prev_p + (o - prev_o)).min(rs - n);
            let ov = n - (o - prev_o).min(n);
            let ov = ov.max(n / 4);
            let mut lo = (nominal - tol).max(0);
            let mut hi = (nominal + tol).min((rs - n) as i64);
            if k == os.len() - 2 {
                let back = (rs - n) as i64 - (out_len - n - o) as i64;
                lo = lo.min((back - tol).max(0));
                hi = hi.max((back + tol).min((rs - n) as i64));
            }
            // the frame before the pinned last frame must also line up with it
            let last_o = out_len - n;
            let before_last = k == os.len() - 2 && last_o > o;
            let score = |c: usize| -> f32 {
                let mut s = 0.0f32;
                let l = ov.min(rs - c).min(rs - nat);
                for j in (0..l).step_by(2) {
                    s += y[c + j] * y[nat + j];
                }
                if before_last {
                    let d = last_o - o;
                    let l2 = n.saturating_sub(d);
                    for j in (0..l2).step_by(2) {
                        if c + d + j < rs {
                            s += y[c + d + j] * y[rs - n + j];
                        }
                    }
                }
                s
            };
            let mut best = nominal.clamp(lo, hi) as usize;
            let mut bs = f32::MIN;
            let mut c = lo;
            while c <= hi {
                let s = score(c as usize);
                if s > bs {
                    bs = s;
                    best = c as usize;
                }
                c += 3;
            }
            // refine
            let (r0, r1) = ((best as i64 - 2).max(lo), (best as i64 + 2).min(hi));
            for c in r0..=r1 {
                let s = score(c as usize);
                if s > bs {
                    bs = s;
                    best = c as usize;
                }
            }
            best
        };
        for j in 0..n {
            out[o + j] += win[j] * y[p + j];
            wsum[o + j] += win[j];
        }
        prev_p = p;
        prev_o = o;
    }
    for (v, w) in out.iter_mut().zip(&wsum) {
        if *w > 1e-6 {
            *v /= *w;
        }
    }
    out
}

fn level_db(x: &[f32]) -> f32 {
    if x.is_empty() {
        return -200.0;
    }
    let e = x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32;
    10.0 * (e + 1e-12).log10()
}

/// Renders the tightened audio. The source is untouched.
pub fn render(x: &[f32], plan: &TightenPlan) -> Rendered {
    let p = &plan.params;
    let sr = plan.sr as f64;
    let pre = (p.pre_s * sr) as usize;
    let xf = ((p.xfade_s * sr) as usize).max(1);
    let head = (p.attack_keep_s * sr) as usize + pre;
    let n = wsola_frame(plan.sr);
    let len = x.len();
    // boundaries (source, output)
    let mut bnd: Vec<(usize, usize)> = vec![(0, 0)];
    for m in &plan.markers {
        let b = (m.source * sr).round() as i64 - pre as i64;
        let c = (m.target * sr).round() as i64 - pre as i64;
        if b <= 0 || c <= 0 {
            continue;
        }
        let (b, c) = (b as usize, c as usize);
        let (pb, pc) = *bnd.last().unwrap();
        if b <= pb + xf * 2 || c <= pc + xf * 2 || b >= len {
            continue;
        }
        bnd.push((b, c));
    }
    let (lb, lc) = *bnd.last().unwrap();
    let out_len = lc + (len - lb);
    bnd.push((len, out_len));
    let mut out = vec![0.0f32; out_len + xf];
    let mut joins = vec![];
    let mut knots = vec![];
    let mut cut_seams: Vec<(usize, usize, usize, usize)> = vec![];
    let mut prev_aligned = true;
    let get = |i: usize| if i < len { x[i] } else { 0.0 };
    for s in 0..bnd.len() - 1 {
        let (b0, c0) = bnd[s];
        let (b1, c1) = bnd[s + 1];
        let src_len = b1 - b0;
        let ol = c1 - c0;
        let h = head.min(src_len).min(ol);
        let rs = src_len - h;
        let ro = ol - h;
        let mut seg: Vec<f32> = (b0..b0 + h).map(get).collect();
        // sustained? level of the last 20 ms vs the loudest 10 ms
        let tail_n = ((0.02 * sr) as usize).min(src_len);
        let tail_db = level_db(&x[b1 - tail_n..b1]);
        let peak_db = x[b0..b1]
            .chunks(((0.01 * sr) as usize).max(1))
            .map(level_db)
            .fold(-200.0f32, f32::max);
        let sustained = tail_db > peak_db - p.sustain_db;
        let method = match p.method {
            StretchMethod::Hybrid => {
                if sustained {
                    StretchMethod::Wsola
                } else {
                    StretchMethod::Slice
                }
            }
            m => m,
        };
        let kind;
        let mut cut_knot: Option<(usize, usize)> = None;
        let mut cont_src = b1;
        let mut aligned = true; // continuation after the segment is the true source continuation
        if ro == rs {
            seg.extend((b0 + h..b1 + xf).map(get));
            kind = SegmentKind::Copy;
        } else if method == StretchMethod::Wsola && rs >= 2 * n && ro >= 2 * n {
            seg.extend(wsola(&x[b0 + h..b1], ro, n));
            seg.extend((b1..b1 + xf).map(get));
            kind = SegmentKind::Stretch;
        } else if ro < rs {
            // Cut out part of the note so the true lead-in to the next attack is kept. The seam
            // (where the output jumps forward by `lag` source samples) is placed where the two
            // sides match best: the energy of their difference over the crossfade is minimal
            // (silence against silence, or the same sustained sound in phase). The lag may be
            // nudged by up to 1 ms. The seam is a linear crossfade.
            let cxf = ((0.008 * sr) as usize).min(ro / 2).max(1);
            let base = (rs - ro) as i64;
            let maxd = (0.001 * sr) as i64;
            let step_p = ((0.001 * sr) as usize).max(1);
            let seg_peak = x[b0..b1].iter().fold(1e-6f32, |m, v| m.max(v.abs()));
            // seam position q in the output segment: from h to ol - cxf
            let mut best = (f32::INFINITY, h, 0i64);
            let mut q = h;
            while q + cxf <= ol {
                for d in (-maxd..=maxd).step_by(4) {
                    let lag = base + d;
                    if lag <= 0 {
                        continue;
                    }
                    let u0 = b0 + q;
                    let v0 = u0 + lag as usize;
                    if v0 + cxf + (ol - q - cxf) + xf > b1 + xf + (maxd as usize) {
                        continue;
                    }
                    let mut e = 0.0f32;
                    for i in (0..cxf).step_by(2) {
                        let dd = get(u0 + i) - get(v0 + i);
                        e += dd * dd;
                    }
                    let e = e / (cxf / 2).max(1) as f32 / (seg_peak * seg_peak);
                    // mild preference for early seams (more of the as-played note kept intact
                    // before the cut is not needed; keep the lead-in) and for d = 0
                    let cost = e + 1e-4 * (d.abs() as f32 / maxd as f32);
                    if cost < best.0 {
                        best = (cost, q, d);
                    }
                }
                q += step_p;
            }
            // fine search of d around the best
            let (_, q, d0) = best;
            let mut bd = (f32::INFINITY, d0);
            for d in (d0 - 4).max(-maxd)..=(d0 + 4).min(maxd) {
                let lag = base + d;
                if lag <= 0 {
                    continue;
                }
                let u0 = b0 + q;
                let v0 = u0 + lag as usize;
                let mut e = 0.0f32;
                for i in 0..cxf {
                    let dd = get(u0 + i) - get(v0 + i);
                    e += dd * dd;
                }
                if e < bd.0 {
                    bd = (e, d);
                }
            }
            let lag = (base + bd.1).max(1) as usize;
            let a0 = b0 + q;
            seg.extend((b0 + h..a0).map(get));
            let t0 = a0 + lag;
            let need = ol + xf - q;
            for i in 0..need {
                let tail = get(t0 + i);
                if i < cxf {
                    let a = (i as f32 + 0.5) / cxf as f32;
                    seg.push(get(a0 + i) * (1.0 - a) + tail * a);
                } else {
                    seg.push(tail);
                }
            }
            debug_assert_eq!(seg.len(), ol + xf);
            // continuation after the segment is the true source continuation only when the
            // lag nudge is zero; otherwise it is off by <= 1 ms, so use the equal-power fade.
            aligned = t0 + need == b1 + xf;
            cut_seams.push((a0, t0, c0 + q, cxf));
            cont_src = t0 + need - xf;
            cut_knot = Some((a0, t0));
            kind = SegmentKind::Cut;
        } else {
            // longer: stretch only the tail
            let g = ro - rs;
            let t = rs.min((3 * g).max(2 * n + 2));
            seg.extend((b0 + h..b1 - t).map(get));
            seg.extend(wsola(&x[b1 - t..b1], t + g, n));
            seg.extend((b1..b1 + xf).map(get));
            kind = SegmentKind::TailStretch;
        }
        debug_assert_eq!(seg.len(), ol + xf);
        knots.push((b0 as f64, c0 as f64));
        knots.push(((b0 + h) as f64, (c0 + h) as f64));
        if let Some((a0, t0)) = cut_knot {
            knots.push((a0 as f64, (c0 + a0 - b0) as f64));
            knots.push((t0 as f64, (c0 + a0 - b0) as f64));
        }
        // fades: this segment's head fades in over xf (if not first); its continuation fades out
        for (j, &v) in seg.iter().enumerate() {
            let mut g = 1.0f32;
            if s > 0 && j < xf {
                let a = (j as f32 + 0.5) / xf as f32;
                g *= if !prev_aligned {
                    (a * std::f32::consts::FRAC_PI_2).sin()
                } else {
                    a
                };
            }
            if j >= ol {
                let a = (j - ol) as f32 / xf as f32;
                g *= if aligned { 1.0 - a } else { ((1.0 - a) * std::f32::consts::FRAC_PI_2).sin() };
            }
            if c0 + j < out.len() {
                out[c0 + j] += g * v;
            }
        }
        if s + 1 < bnd.len() - 1 {
            joins.push(Join { source: b1, head_source: cont_src, output: c1, xfade: xf, kind });
        }
        prev_aligned = aligned;
    }
    knots.push((len as f64, out_len as f64));
    out.truncate(out_len);
    // internal cut seams are joins too (they are where an edit could be heard)
    for (hsrc, src, o, cx) in cut_seams {
        joins.push(Join { source: src, head_source: hsrc, output: o, xfade: cx, kind: SegmentKind::CutSeam });
    }
    joins.sort_by_key(|j| j.output);
    Rendered { audio: out, joins, knots }
}

/// Source time -> output time using render knots (seconds).
pub fn map_knots(knots: &[(f64, f64)], sr: u32, t: f64) -> f64 {
    let s = t * sr as f64;
    let i = knots.partition_point(|k| k.0 <= s).clamp(1, knots.len() - 1);
    let (a, b) = (knots[i - 1], knots[i]);
    let o = if b.0 > a.0 { a.1 + (s - a.0) * (b.1 - a.1) / (b.0 - a.0) } else { a.1 };
    o / sr as f64
}

/// Output time -> source time.
pub fn unmap_knots(knots: &[(f64, f64)], sr: u32, t: f64) -> f64 {
    let o = t * sr as f64;
    let i = knots.partition_point(|k| k.1 <= o).clamp(1, knots.len() - 1);
    let (a, b) = (knots[i - 1], knots[i]);
    let s = if b.1 > a.1 { a.0 + (o - a.1) * (b.0 - a.0) / (b.1 - a.1) } else { a.0 };
    s / sr as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wsola_keeps_length_and_pitch() {
        let sr = 48000;
        let f = 220.0f32;
        let y: Vec<f32> = (0..24000).map(|i| (2.0 * std::f32::consts::PI * f * i as f32 / sr as f32).sin()).collect();
        let z = wsola(&y, 30000, wsola_frame(sr));
        assert_eq!(z.len(), 30000);
        // zero crossings per second unchanged (pitch)
        let zc = |v: &[f32]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32 / v.len() as f32;
        let r = zc(&z) / zc(&y);
        assert!((r - 1.0).abs() < 0.01, "pitch ratio {r}");
        // no amplitude dips
        let mn = z[2000..28000].chunks(480).map(|c| c.iter().fold(0.0f32, |m, v| m.max(v.abs()))).fold(1.0f32, f32::min);
        assert!(mn > 0.9, "min peak {mn}");
    }
}
