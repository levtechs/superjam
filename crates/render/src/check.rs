//! What a new block has to pass before anyone is asked to listen to it.
//! Compiling is not proof of sound: these checks run the block on the real
//! loop at every slider position and look at what comes out.

use crate::measure::{Measures, compare, db, measures, mid, peak, rms};
use crate::mix::run_block;
use crate::probe::probe;
use anyhow::Result;
use kit::Stem;
use pedal::block::BlockDef;
use pedal::manifest::Direction;
use serde::Serialize;
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Serialize, Clone, Debug, Default)]
pub struct Point {
    pub slider: f32,
    /// Loudness change before matching, in dB.
    pub level_change_db: f32,
    /// Change in each measurement at matched loudness.
    pub delta: Measures,
    pub max_band_change_db: f32,
    pub residual_db: f32,
    /// The measurement named in the block's intent, at this slider position.
    pub intent_value: Option<f32>,
    pub load: f32,
    pub fault: Option<String>,
    pub out_rms_db: f32,
    pub peak_matched_db: f32,
    pub raw_dc: f32,
    /// Level just after the input stops, and 1.25 s later.
    pub tail_start_db: f32,
    pub tail_end_db: f32,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Report {
    pub passed: bool,
    pub fails: Vec<String>,
    /// The failures that are about how much the block does on this sound (it barely changes it, or
    /// moves its intent the wrong way), not about safety. A subset of `fails`.
    pub soft: Vec<String>,
    pub warns: Vec<String>,
    /// Loudness compensation the host will apply: `[slider, gain dB]`.
    pub comp_db: Vec<[f32; 2]>,
    pub points: Vec<Point>,
    pub latency_ms: f32,
    pub seconds: f32,
}

fn pct(s: f32) -> String {
    format!("{:+.0}%", s * 100.0)
}

fn eval_point(def: &BlockDef, rate: u32, dry: &Stem, dry_m: &Measures, mono: bool, s: f32, options: &BTreeMap<String, f32>) -> Result<Point> {
    let n = dry.l.len();
    let tail = rate as usize * 3 / 2;
    let run = run_block(def, rate, s, options, dry, mono, tail, s == 0.0, None, true)?;
    let body = Stem { l: run.out.l[..n].to_vec(), r: run.out.r[..n].to_vec() };
    let q = rate as usize / 4;
    let tail_l = &run.out.l[n..];
    let tail_start_db = db(rms(&tail_l[..q.min(tail_l.len())]));
    let tail_end_db = db(rms(&tail_l[tail_l.len().saturating_sub(q)..]));
    let cmp = compare(dry, &body, rate);
    let _ = dry_m;
    let mut p = Point {
        slider: s,
        level_change_db: cmp.level_change_db,
        max_band_change_db: cmp.max_band_change_db,
        residual_db: cmp.residual_db,
        load: run.load,
        fault: run.fault.map(|f| f.text().to_string()),
        out_rms_db: db(rms(&mid(&body))),
        peak_matched_db: db(peak(&cmp.matched.l).max(peak(&cmp.matched.r))),
        raw_dc: cmp.after.get("dc").copied().unwrap_or(0.0),
        tail_start_db,
        tail_end_db,
        ..Default::default()
    };
    if let Some(intent) = &def.manifest.intent {
        p.intent_value = if intent.metric == "harmonics_db" {
            Some(probe(def, rate, s, options, true)?.harmonics_db)
        } else if intent.metric == "lufs" || intent.metric == "rms_db" || intent.metric == "peak_db" {
            // Level metrics are judged before loudness matching.
            measures(&body, rate).get(&intent.metric).copied()
        } else {
            cmp.after.get(&intent.metric).copied()
        };
    }
    p.delta = cmp.delta;
    Ok(p)
}

/// Runs every check. `dry` is one pass of the target's loop with no blocks.
/// Whether a block looks like a reverb or echo (by its name, id or description).
fn looks_like_send(def: &BlockDef) -> bool {
    let m = &def.manifest;
    let t = format!("{} {} {}", m.id, m.name, m.description).to_lowercase();
    ["reverb", "room", "hall", "plate", "echo", "delay", "verb", "space", "ambience"].iter().any(|w| t.contains(w))
}

/// A likely cause for an intent that did not move, where one is known.
fn intent_hint(metric: &str, sign: f32, level_change_db: f32) -> String {
    match metric {
        "crest_db" if sign < 0.0 && level_change_db < -1.5 => format!(
            ". Likely cause: the level falls ({level_change_db:+.1} dB before loudness matching) but crest does not, so the compressor lets the hits through: its attack is too slow (try 1-5 ms), or make-up gain lifts the hits with the body"
        ),
        "crest_db" if sign < 0.0 => ". Likely cause: the compressor hardly acts; lower the threshold or raise the ratio at +100%".into(),
        "crest_db" if sign > 0.0 => ". Likely cause: make-up gain or a slow release fills the gaps; a transient shaper or a slower attack raises crest".into(),
        "width" => ". Width is measured on the whole loop; a mono-heavy part (kick, bass) hides small changes, so widen more at +100% or pick another metric".into(),
        "sustain_ms" => ". Likely cause: a decay follower or compressor release that changes the tail the other way; check the release time".into(),
        _ => String::new(),
    }
}

pub fn check_block(def: &BlockDef, dry: &Stem, mono: bool, rate: u32) -> Result<Report> {
    check_block_on(def, dry, mono, rate, None)
}

/// Where a block is checked when it is not one of the band's chains: a free track or a bus of the song.
pub struct OnTrack<'a> {
    /// The track's or bus's name.
    pub name: &'a str,
    /// A bus (a group or a return): gentle changes pass there, as on the master.
    pub group: bool,
}

/// `check_block` on a song's own track or bus (`on`), whose sound `dry` is; `None` is a band target named by the
/// manifest.
pub fn check_block_on(def: &BlockDef, dry: &Stem, mono: bool, rate: u32, on: Option<OnTrack>) -> Result<Report> {
    let t0 = Instant::now();
    let m = &def.manifest;
    let mut rep = Report::default();
    let dry_rms_db = db(rms(&mid(dry)));
    if dry_rms_db < -75.0 {
        rep.fails.push(match &on {
            Some(t) => format!("'{}' is silent where it was measured, so nothing can be checked on it. Give it notes or a clip first", t.name),
            None => format!("the target '{}' is silent in this loop, so nothing can be checked on it. Choose another target, or, when a song is loaded, call set_song_loop with a section where '{}' plays (get_song shows which sections have it)", m.target, m.target),
        });
        rep.seconds = t0.elapsed().as_secs_f32();
        return Ok(rep);
    }
    let dry_m = measures(dry, rate);
    let options: BTreeMap<String, f32> = BTreeMap::new();
    let grid = m.grid();
    let results: Vec<Result<Point>> = std::thread::scope(|sc| {
        let handles: Vec<_> = grid.iter().map(|&s| { let (o, d) = (&options, &dry_m); sc.spawn(move || eval_point(def, rate, dry, d, mono, s, o)) }).collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(anyhow::anyhow!("the check crashed")))).collect()
    });
    let mut points = Vec::new();
    for r in results {
        points.push(r?);
    }

    // Guards that tripped, and silence.
    for p in &points {
        if let Some(f) = &p.fault {
            rep.fails.push(format!("at slider {} the program {f}", pct(p.slider)));
        } else if p.slider != 0.0 && p.out_rms_db < dry_rms_db - 40.0 {
            rep.fails.push(format!("at slider {} the output is silent ({:.0} dB against {:.0} dB going in)", pct(p.slider), p.out_rms_db, dry_rms_db));
        }
    }

    // Slider 0 must be neutral.
    if let Some(z) = points.iter().find(|p| p.slider == 0.0) {
        let msg = format!(
            "slider 0 must leave the sound unchanged, but with the program running at 0 the loudness moves {:+.1} dB and bands move by up to {:.1} dB. Make every stage neutral at 0 (gains 0 dB, ratios 1, mixes 0). Pass mark: loudness within 1.5 dB and every band within 3 dB (a warning above 0.5 and 1 dB)",
            z.level_change_db, z.max_band_change_db
        );
        let width = z.delta.get("width").copied().unwrap_or(0.0);
        if z.fault.is_none() {
            if width.abs() > 0.15 {
                rep.fails.push(format!(
                    "slider 0 must leave the sound unchanged, but with the program running at 0 the stereo width moves {width:+.2}. A program that sums left and right (or makes its own left and right) must fade that in with the slider: at 0 each side must come out as it went in. Pass mark: width within 0.15"
                ));
            } else if z.level_change_db.abs() > 1.5 || z.max_band_change_db > 3.0 {
                rep.fails.push(msg);
            } else if z.level_change_db.abs() > 0.5 || z.max_band_change_db > 1.0 {
                rep.warns.push(msg);
            }
        }
    }

    // The ends of the slider must do something.
    for end in [1.0f32, -1.0] {
        let Some(p) = points.iter().find(|p| p.slider == end) else { continue };
        if p.fault.is_some() {
            continue;
        }
        let d = |k: &str| p.delta.get(k).copied().unwrap_or(0.0).abs();
        let sustain0 = dry_m.get("sustain_ms").copied().unwrap_or(0.0).max(1.0);
        // The ends of the slider must be clearly heard: the owner found blocks that passed the old
        // marks (half these) too subtle to notice when switched off.
        let changed = p.max_band_change_db >= 3.0
            || d("crest_db") >= 2.0
            || d("punch_db") >= 3.0
            || d("width") >= 0.15
            || d("sustain_ms") / sustain0 >= 0.3
            || d("range_db") >= 3.0
            || (!m.match_loudness && p.level_change_db.abs() >= 3.0);
        // A block on the whole mix or a bus is often meant to be gentle (glue, a little tilt, a
        // ceiling): there half the marks pass, with a warning, so the person still hears a change.
        let bus = match &on { Some(t) => t.group, None => matches!(m.target.as_str(), "master" | "drums") };
        let gentle = p.max_band_change_db >= 1.5
            || d("crest_db") >= 1.0
            || d("punch_db") >= 1.5
            || d("width") >= 0.08
            || d("sustain_ms") / sustain0 >= 0.15
            || d("range_db") >= 1.5
            || (!m.match_loudness && p.level_change_db.abs() >= 1.5);
        if !changed && bus && gentle {
            rep.warns.push(format!(
                "at slider {} the change is gentle (largest band change {:.1} dB, crest {:+.1} dB): it passes because this goes on the whole mix or a group, but tell the person it is subtle and what to listen for",
                pct(end),
                p.max_band_change_db,
                p.delta.get("crest_db").copied().unwrap_or(0.0),
            ));
        } else if !changed {
            rep.fails.push(format!(
                "at slider {} the sound barely changes: largest band change {:.1} dB, punch {:+.1} dB, crest {:+.1} dB, sustain {:+.0} ms, width {:+.2}. Pass mark (it must be clearly heard): any one of a band moving 3 dB, crest 2 dB, punch 3 dB, width 0.15, sustain 30% or range 3 dB. Use stronger settings at the ends of the slider{}",
                pct(end),
                p.max_band_change_db,
                p.delta.get("punch_db").copied().unwrap_or(0.0),
                p.delta.get("crest_db").copied().unwrap_or(0.0),
                p.delta.get("sustain_ms").copied().unwrap_or(0.0),
                p.delta.get("width").copied().unwrap_or(0.0),
                if looks_like_send(def) { ". Likely cause: for a reverb or echo the wet level at the ends is too low to show on this loop (a high-passed or short send is quiet); raise the wet mix at +100%" } else { "" }
            ));
        }
    }

    // The slider must move the sound the way the block says it does.
    match &m.intent {
        None => rep.warns.push("no intent given, so the direction of the slider was not checked".to_string()),
        Some(intent) => {
            let sign = if intent.direction == Direction::Up { 1.0f32 } else { -1.0 };
            let word = if sign > 0.0 { "raise" } else { "lower" };
            let val = |s: f32| points.iter().find(|p| p.slider == s).and_then(|p| p.intent_value);
            if let (Some(v0), Some(v1)) = (val(0.0), val(1.0)) {
                // The smallest move that counts; width lives on a 0..1 scale, so 0.2 would be far too much.
                let eps = if intent.metric == "width" { 0.03 } else { (0.02 * v0.abs()).max(0.2) };
                if (v1 - v0) * sign < eps {
                    let lvl = points.iter().find(|p| p.slider == 1.0).map(|p| p.level_change_db).unwrap_or(0.0);
                    rep.fails.push(format!(
                        "slider up was meant to {word} {} but it went from {:.2} at 0 to {:.2} at +100%. Pass mark: a move of at least {eps:.2} the right way{}",
                        intent.metric,
                        v0,
                        v1,
                        intent_hint(&intent.metric, sign, lvl)
                    ));
                }
                if let Some(vn) = val(-1.0) {
                    if (vn - v0) * sign > -eps {
                        rep.fails.push(format!(
                            "the negative half should move {} the other way, but it went from {:.2} at 0 to {:.2} at -100%",
                            intent.metric, v0, vn
                        ));
                    }
                }
                let seq: Vec<(f32, f32)> = points.iter().filter_map(|p| p.intent_value.map(|v| (p.slider, v))).collect();
                let span = seq.iter().fold(f32::MIN, |a, v| a.max(v.1)) - seq.iter().fold(f32::MAX, |a, v| a.min(v.1));
                let back: Vec<String> = seq.windows(2).filter(|w| (w[1].1 - w[0].1) * sign < -0.15 * span.max(eps)).map(|w| format!("{} to {}", pct(w[0].0), pct(w[1].0))).collect();
                if !back.is_empty() {
                    rep.warns.push(format!("{} does not move steadily with the slider; it goes backwards from {}", intent.metric, back.join(", ")));
                }
            } else {
                rep.warns.push(format!("could not measure '{}' on this target, so the direction was not checked", intent.metric));
            }
        }
    }

    // Still ringing after the input stops.
    for p in &points {
        if p.fault.is_none() && p.tail_end_db > -60.0 && p.tail_end_db > p.tail_start_db - 6.0 {
            rep.fails.push(format!("at slider {} the sound keeps ringing after the input stops ({:.0} dB still there 1.5 s later); lower the feedback", pct(p.slider), p.tail_end_db));
        }
    }

    // Cost, offsets, level.
    let load = points.iter().map(|p| p.load).fold(0f32, f32::max);
    if load > 0.5 {
        rep.fails.push(format!("uses {:.0}% of one processor core, too slow for live playing; simplify it", load * 100.0));
    } else if load > 0.12 {
        rep.warns.push(format!("uses {:.0}% of one processor core; several of these would be heavy", load * 100.0));
    }
    if let Some(p) = points.iter().find(|p| p.raw_dc.abs() > 0.01) {
        rep.warns.push(format!("adds a constant offset ({:.3}) at slider {}; the host removes it, but an asymmetric stage is the likely cause", p.raw_dc, pct(p.slider)));
    }
    if let Some(p) = points.iter().filter(|p| p.fault.is_none()).max_by(|a, b| a.level_change_db.abs().partial_cmp(&b.level_change_db.abs()).unwrap()) {
        if p.level_change_db.abs() > 15.0 {
            rep.warns.push(format!("changes level by {:+.0} dB at slider {}; loudness matching corrects it, but balance the gain inside the program", p.level_change_db, pct(p.slider)));
        }
    }
    if m.match_loudness {
        if let Some(p) = points.iter().filter(|p| p.fault.is_none()).max_by(|a, b| a.peak_matched_db.partial_cmp(&b.peak_matched_db).unwrap()) {
            if p.peak_matched_db > 0.0 {
                rep.warns.push(format!("peaks reach {:+.1} dBFS at slider {} after loudness matching; the output limiter will act if this is loud in the mix", p.peak_matched_db, pct(p.slider)));
            }
        }
    }

    // Options at their ends.
    for o in &m.options {
        let Some(info) = def.info().find(&o.param) else { continue };
        let (lo, hi) = if o.choices.is_empty() { (o.min.unwrap_or(info.min), o.max.unwrap_or(info.max)) } else { (0.0, (o.choices.len() - 1) as f32) };
        for v in [lo, hi] {
            let mut opts = BTreeMap::new();
            opts.insert(o.id.clone(), v);
            let run = run_block(def, rate, 1.0, &opts, dry, mono, 0, false, None, false)?;
            if let Some(f) = run.fault {
                rep.fails.push(format!("with option '{}' at {v} the program {}", o.id, f.text()));
            } else if db(rms(&run.out.l)) < dry_rms_db - 40.0 {
                rep.fails.push(format!("with option '{}' at {v} the output is silent", o.id));
            }
        }
    }

    // Delay.
    if let Ok(pr) = probe(def, rate, 1.0, &options, false) {
        rep.latency_ms = pr.latency_ms;
        if pr.latency_ms > 12.0 {
            rep.warns.push(format!("delays the sound by {:.0} ms, which is felt when playing live", pr.latency_ms));
        }
    }

    rep.comp_db = points
        .iter()
        .map(|p| [p.slider, if p.slider == 0.0 || p.fault.is_some() || !m.match_loudness { 0.0 } else { (-p.level_change_db).clamp(-24.0, 24.0) }])
        .collect();
    rep.points = points;
    rep.soft = rep
        .fails
        .iter()
        .filter(|f| f.contains("the sound barely changes") || f.starts_with("slider up was meant to") || f.starts_with("the negative half should move"))
        .cloned()
        .collect();
    rep.passed = rep.fails.is_empty();
    rep.seconds = t0.elapsed().as_secs_f32();
    Ok(rep)
}
