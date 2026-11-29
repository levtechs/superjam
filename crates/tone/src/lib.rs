//! Copying a guitar tone from a reference recording by measurement.
//!
//! `describe` turns a recording into long-term statistics (third-octave spectrum at matched
//! loudness, a distortion measure, dynamics, sustain); `fit` searches a fixed amp template
//! (`template`) for the setting whose output on the owner's dry guitar has the closest statistics;
//! `match_tone` does the whole job and returns the block's Faust code and a report.

pub mod describe;
pub mod filt;
pub mod fit;
pub mod template;

use anyhow::{Result, bail};
use describe::{Tone, describe, flat_err, spec_dist};
use serde::Serialize;
use std::path::Path;
use std::time::Instant;
use template::{Core, Post, Runner};

/// Longest stretch of dry guitar the fit runs on, seconds.
pub const FIT_SECONDS: f64 = 12.0;

#[derive(Clone, Debug, Serialize)]
pub struct Match {
    pub core: Core,
    pub post: Post,
    /// The block's Faust program.
    pub code: String,
    pub reference: Tone,
    /// The dry guitar as it is.
    pub dry: Tone,
    /// The dry guitar through the fitted block (on the stretch the fit used).
    pub matched: Tone,
    pub spec_before_db: f64,
    pub spec_after_db: f64,
    pub flat_err_before: f64,
    pub flat_err_after: f64,
    pub evals: usize,
    pub ms: u128,
    /// What could not be matched, in words.
    pub limits: Vec<String>,
}

/// The busiest stretch of at most `secs` seconds (most frames above the gate).
pub fn busiest(x: &[f32], rate: u32, secs: f64) -> &[f32] {
    let n = (secs * rate as f64) as usize;
    if x.len() <= n {
        return x;
    }
    let hop = rate as usize / 10;
    let e: Vec<f32> = x.chunks(hop).map(|c| c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).collect();
    let top = e.iter().cloned().fold(0.0, f32::max);
    let on: Vec<f32> = e.iter().map(|v| if *v > top * 1e-3 { 1.0 } else { 0.0 }).collect();
    let w = n / hop;
    let mut best = (0.0, 0);
    let mut s: f32 = on[..w].iter().sum();
    for i in 0..=on.len() - w {
        if i > 0 {
            s += on[i + w - 1] - on[i - 1];
        }
        if s > best.0 {
            best = (s, i);
        }
    }
    &x[best.1 * hop..(best.1 * hop + n).min(x.len())]
}

pub fn match_tone(dry: &[f32], reference: &[f32], rate: u32, work_dir: &Path, title: &str, max_evals: usize) -> Result<Match> {
    let t0 = Instant::now();
    let r = describe(reference, rate);
    if r.playing_s < 0.5 {
        bail!("the reference has less than half a second of playing in it");
    }
    let dry = busiest(dry, rate, FIT_SECONDS);
    let d = describe(dry, rate);
    if d.playing_s < 0.5 {
        bail!("the dry guitar has less than half a second of playing in it");
    }
    let runner = Runner::compile(&template::fit_code(), "tone_fit", work_dir, rate)?;
    let mut f = fit::Fitter::new(&runner, dry, &r, rate as f64);
    let best = f.search(max_evals)?;
    let evals = f.evals;
    drop(f);
    let code = template::block_code(&best.core, &best.post, rate as f64, title);
    let m = best.tone.clone();
    let mut limits = vec![];
    if r.playing_s < 4.0 {
        limits.push(format!("The reference has only {:.1} s of playing; the description of it is rough.", r.playing_s));
    }
    let after = spec_dist(&m.bands_db, &r.bands_db);
    if after > 2.5 {
        limits.push(format!("The spectrum is still {after:.1} dB RMS off (third-octave bands at matched loudness)."));
    }
    let fe = flat_err(m.flatness, r.flatness);
    if fe > 0.25 {
        let dir = if m.flatness < r.flatness { "less" } else { "more" };
        limits.push(format!(
            "The distortion measure is {:.0}% off ({:.3} against {:.3}): the match is {dir} distorted than the reference{}.",
            fe * 100.0,
            m.flatness,
            r.flatness,
            if m.flatness < r.flatness { "; this template cannot fill in the spectrum as densely (or the reference contains other instruments, reverb or noise)" } else { "" }
        ));
    }
    if (m.dyn_db - r.dyn_db).abs() > 3.0 {
        limits.push(format!("Dynamics differ: {:.1} dB here, {:.1} dB in the reference (loud minus typical frames). Part of this is how each was played.", m.dyn_db, r.dyn_db));
    }
    let pinned = best.post.eq_db.iter().filter(|g| g.abs() > template::EQ_LIMIT - 0.05).count();
    if pinned > 0 {
        limits.push(format!("{pinned} of the 12 equaliser bands are at their +-12 dB limit: the reference's spectrum has features this amp and speaker cannot make."));
    }
    Ok(Match {
        core: best.core,
        post: best.post.clone(),
        code,
        spec_before_db: spec_dist(&d.bands_db, &r.bands_db),
        spec_after_db: after,
        flat_err_before: flat_err(d.flatness, r.flatness),
        flat_err_after: fe,
        reference: r,
        dry: d,
        matched: m,
        evals,
        ms: t0.elapsed().as_millis(),
        limits,
    })
}

impl Match {
    pub fn words(&self) -> String {
        let c = &self.core;
        let p = &self.post;
        let eq: Vec<String> = template::EQ_HZ
            .iter()
            .zip(&p.eq_db)
            .filter(|(_, g)| g.abs() >= 1.5)
            .map(|(f, g)| format!("{g:+.0} dB at {}", if *f >= 1000.0 { format!("{:.1} kHz", f / 1000.0) } else { format!("{f:.0} Hz") }))
            .collect();
        format!(
            "Reference: {}\nDry guitar: {}\nMatch: {}\n\nWhat was built: input high-pass {:.0} Hz, {:+.1} dB of mids before the drive, first stage {:.1} dB drive with bias {:.2} \
             (asymmetric, even harmonics), second stage {:+.1} dB, speaker low cut {:.0} Hz and {}, treble {:+.0} dB, correcting equaliser {}.\n\
             How close: spectrum {:.1} dB RMS off before, {:.1} dB after (third-octave bands, matched loudness); distortion measure {:.0}% off before, {:.0}% after. \
             Fit took {:.1} s ({} trial runs).",
            self.reference.words(),
            self.dry.words(),
            self.matched.words(),
            c.hp_hz,
            c.pre_db,
            c.drive1_db,
            c.bias,
            c.drive2_db,
            p.low_cut_hz,
            p.high_cut_hz.map(|h| format!("a steep high cut at {h:.0} Hz")).unwrap_or("no high cut".into()),
            p.treble_db,
            if eq.is_empty() { "nearly flat".to_string() } else { eq.join(", ") },
            self.spec_before_db,
            self.spec_after_db,
            self.flat_err_before * 100.0,
            self.flat_err_after * 100.0,
            self.ms as f64 / 1000.0,
            self.evals,
        )
    }
}
