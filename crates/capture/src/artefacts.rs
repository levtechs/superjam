//! Artefact proxies for rendered edits (we cannot listen at night, so we measure):
//!
//! * **click**: highest broadband (> 4 kHz) energy in 1 ms windows over each crossfade in the
//!   output, against the louder of the two as-played sides at the same offsets. Excess > 3 dB
//!   counts as a click; levels 50 dB under the file's HF peak are ignored.
//! * **dip**: 5 ms RMS envelope inside each crossfade compared with the quieter of the two
//!   as-played sides it is made of (the material fading out and the material fading in); a
//!   drop > 3 dB is a dip. Frames where that reference is below -50 dB are ignored.
//! * **pitch**: YIN pitch of the output against the source at mapped times (cents).

use crate::tighten::{Join, unmap_knots};
use analyze::dsp::Biquad;
use analyze::notes::{PitchParams, pitch_track};
use serde::{Deserialize, Serialize};

fn highpass(x: &[f32], sr: u32) -> Vec<f32> {
    let srf = sr as f32;
    let mut a = Biquad::highpass(srf, 4000.0, 0.7);
    let mut b = Biquad::highpass(srf, 4000.0, 0.7);
    x.iter().map(|&v| b.tick(a.tick(v))).collect()
}

/// Largest 1 ms mean-square of `h` over windows starting in [from, to) (dB).
fn hf_peak(h: &[f32], from: usize, to: usize, sr: u32) -> f32 {
    let w = (sr / 1000) as usize;
    let mut best = 0.0f32;
    let mut i = from;
    while i < to && i + w <= h.len() {
        let e = h[i..i + w].iter().map(|v| v * v).sum::<f32>() / w as f32;
        best = best.max(e);
        i += w / 4;
    }
    10.0 * (best + 1e-14).log10()
}

/// 5 ms RMS level (dB) centred on sample `c`.
fn rms_db(x: &[f32], c: usize, sr: u32) -> f32 {
    let h = (sr / 400) as usize;
    let a = c.saturating_sub(h).min(x.len());
    let b = (c + h).min(x.len());
    if b <= a {
        return -120.0;
    }
    let e = x[a..b].iter().map(|v| v * v).sum::<f32>() / (b - a) as f32;
    10.0 * (e + 1e-12).log10()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ArtefactReport {
    pub joins: usize,
    /// Worst and 95th-percentile click excess over the as-played audio (dB).
    pub click_excess_max_db: f32,
    pub click_excess_p95_db: f32,
    /// Joins with excess > 3 dB.
    pub clicks: usize,
    /// Worst loudness dip at a join (dB, positive = quieter than as-played).
    pub dip_max_db: f32,
    pub dips_over_3db: usize,
    /// Median and 95th-percentile absolute pitch difference (cents) over voiced frames; `None`
    /// when there was not enough clearly pitched audio.
    pub pitch_median_cents: Option<f32>,
    pub pitch_p95_cents: Option<f32>,
}

impl ArtefactReport {
    pub fn clean(&self) -> bool {
        self.clicks == 0 && self.dips_over_3db == 0 && self.pitch_median_cents.map(|c| c < 10.0).unwrap_or(true)
    }
}

pub fn measure(src: &[f32], out: &[f32], sr: u32, joins: &[Join], knots: &[(f64, f64)], xfade_s: f64, with_pitch: bool) -> ArtefactReport {
    let hs = highpass(src, sr);
    let ho = highpass(out, sr);
    let ms1 = (sr / 1000) as usize;
    let floor = hf_peak(&hs, 0, hs.len(), sr) - 50.0;
    let mut ex = vec![];
    let mut dip_max = 0.0f32;
    let mut dips = 0;
    for j in joins {
        // Click: highest 1 ms HF energy over the crossfade (+-1 ms) in the output, against the
        // louder of the two as-played sides at the same offsets (+-1 ms more tolerance).
        // Inaudible levels (50 dB under the file's HF peak) do not count.
        let span = j.xfade + 2 * ms1;
        let po = hf_peak(&ho, j.output.saturating_sub(ms1), j.output.saturating_sub(ms1) + span, sr);
        let side = |c: usize| hf_peak(&hs, c.saturating_sub(2 * ms1), c.saturating_sub(2 * ms1) + span + 2 * ms1, sr);
        let ps = side(j.source).max(side(j.head_source));
        let e = if po < floor { 0.0 } else { po - ps.max(floor) };
        ex.push(e);
        if e > 3.0 && std::env::var("ART_DEBUG").is_ok() {
            eprintln!("click {e:.1} dB (out {po:.1} src {ps:.1}) at join src {:.4}s out {:.4}s kind {:?}", j.source as f64 / sr as f64, j.output as f64 / sr as f64, j.kind);
        }
        // Envelopes are taken at exact sample offsets from each side of the join, so steep
        // natural gaps (damped notes) line up sample for sample.
        let mut d = 0.0f32;
        let step = (sr / 1000) as usize;
        let jx_s = j.xfade + 2 * step;
        let mut i = 0;
        while i <= jx_s {
            let fo = (j.output + i).saturating_sub(step);
            let fh = (j.head_source + i).saturating_sub(step);
            let ft = (j.source + i).saturating_sub(step);
            let reference = rms_db(src, fh, sr).min(rms_db(src, ft, sr));
            if reference >= -50.0 {
                d = d.max(reference - rms_db(out, fo, sr));
            }
            i += step / 2;
        }
        dip_max = dip_max.max(d);
        if d > 3.0 && std::env::var("ART_DEBUG").is_ok() {
            eprintln!("dip {d:.1} dB at join src {:.4}s out {:.4}s kind {:?}", j.source as f64 / sr as f64, j.output as f64 / sr as f64, j.kind);
        }
        if d > 3.0 {
            dips += 1;
        }
    }
    let mut sorted = ex.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p95 = if sorted.is_empty() { 0.0 } else { sorted[((sorted.len() as f32 * 0.95) as usize).min(sorted.len() - 1)] };
    let mut rep = ArtefactReport {
        joins: joins.len(),
        click_excess_max_db: sorted.last().copied().unwrap_or(0.0),
        click_excess_p95_db: p95,
        clicks: ex.iter().filter(|&&e| e > 3.0).count(),
        dip_max_db: dip_max,
        dips_over_3db: dips,
        ..Default::default()
    };
    if with_pitch {
        let pp = PitchParams::default();
        let ts = pitch_track(src, sr, &pp);
        let to = pitch_track(out, sr, &pp);
        let mut cents = vec![];
        for (i, &f) in to.f0.iter().enumerate() {
            if f <= 0.0 || to.clarity[i] < 0.9 {
                continue;
            }
            let st = unmap_knots(knots, sr, to.times[i]);
            let k = (st / ts.hop_s).round() as usize;
            if k >= ts.f0.len() || ts.f0[k] <= 0.0 || ts.clarity[k] < 0.9 {
                continue;
            }
            let c = 1200.0 * (f / ts.f0[k]).log2();
            // octave / note-change mismatches at boundaries are not pitch shifts
            if c.abs() < 100.0 {
                cents.push(c.abs());
            }
        }
        if cents.len() >= 20 {
            cents.sort_by(|a, b| a.partial_cmp(b).unwrap());
            rep.pitch_median_cents = Some(cents[cents.len() / 2]);
            rep.pitch_p95_cents = Some(cents[(cents.len() * 95 / 100).min(cents.len() - 1)]);
        }
    }
    rep
}

/// Click excess at a loop seam (dB): the loop played twice, highest 1 ms HF energy within
/// +-3 ms of the wrap point, against the same measure on `reference` around `ref_at` (e.g. the
/// as-played bar line, which has the same attack).
pub fn seam_click_excess(loop_audio: &[f32], sr: u32, reference: &[f32], ref_at: usize) -> f32 {
    let mut two = loop_audio.to_vec();
    two.extend_from_slice(loop_audio);
    let h2 = highpass(&two, sr);
    let hr = highpass(reference, sr);
    let w = (sr / 1000 * 3) as usize;
    let at = loop_audio.len();
    let floor = hf_peak(&hr, 0, hr.len(), sr) - 50.0;
    let po = hf_peak(&h2, at - w.min(at), at + w, sr);
    let pr = hf_peak(&hr, ref_at.saturating_sub(w), ref_at + w, sr);
    if po < floor { 0.0 } else { po - pr.max(floor) }
}
