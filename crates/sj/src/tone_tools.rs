//! Guitar tone tools: describe a recording's tone by measurement, and copy a reference recording's
//! tone onto a target as a block (`tone` does the measuring and fitting; this file reads files, finds
//! the dry signal, and installs the result through `create_block`).

use crate::ctx::Ctx;
use crate::tools::{Out, ToolDef};
use anyhow::{Result, anyhow, bail};
use render::sources::load_wav_mono;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const NAMES: [&str; 2] = ["match_tone", "describe_tone"];
const RATE: u32 = render::RATE;

pub fn has(name: &str) -> bool {
    NAMES.contains(&name)
}

fn schema(props: Value, required: &[&str]) -> Value {
    let mut p = props;
    p["as"] = json!({"type": "string", "description": "Your name, when several agents share the session."});
    json!({"type": "object", "properties": p, "required": required})
}

pub fn defs() -> Vec<ToolDef> {
    let file = json!({"type": "string", "description": "A WAV file: absolute, '~/...', or relative to the session folder."});
    let from = json!({"type": "number", "description": "Seconds into the file where the part to use starts (default the start)."});
    let to = json!({"type": "number", "description": "Seconds into the file where it ends (default the end)."});
    vec![
        ToolDef {
            name: "match_tone",
            description: "Copies a guitar tone from a reference recording. Measures the reference (long-term spectrum at matched loudness, how distorted, how squashed, how long notes ring), then fits a built-in amp template (input high-pass and mid push, two drive stages, a speaker, a 12-band correcting equaliser limited to +-12 dB) so the target's dry signal comes as close as it can, and installs it as a draft block like create_block (same checks, before/after picture). Slider 0 is the dry sound, 100% the matched tone; options gain (drive around the fitted value) and brightness. The answer says what was matched, how close (spectrum dB RMS, distortion measure), what could not be matched, and how long it took (a few seconds). Use a stretch of the reference where the guitar plays alone (from_s/to_s): drums, bass, reverb or a vocal in the reference spoil the match.",
            schema: schema(
                json!({
                    "reference": file, "from_s": from, "to_s": to,
                    "target": {"type": "string", "description": "The chain to put the block on (default guitar). The block's input is that target's sound so far."},
                    "name": {"type": "string", "description": "The block's name (default 'Matched tone')."},
                    "dry": {"type": "string", "description": "Optional: a WAV of the dry guitar to fit on, instead of the target's current sound in the song."}
                }),
                &["reference"],
            ),
        },
        ToolDef {
            name: "describe_tone",
            description: "Describes a guitar tone by measurement, in words and numbers, without changing anything: how distorted (spectral flatness between the partials), dynamics (how squashed), sustain, low end, presence, top end, centroid and the third-octave spectrum. Give `file` for a recording (a reference, a take), or `target` for that target's current sound in the song (after its blocks). Note the distortion measure also rises with how many notes sound at once, so compare like with like.",
            schema: schema(json!({"file": file, "from_s": from, "to_s": to, "target": {"type": "string", "description": "Instead of a file: a target's current sound (guitar, lead, bass, ...)."}}), &[]),
        },
    ]
}

pub fn call(ctx: &mut Ctx, name: &str, a: &Value) -> Result<Out> {
    match name {
        "match_tone" => match_tone(ctx, a),
        "describe_tone" => describe_tone(ctx, a),
        other => bail!("no tone tool named '{other}'"),
    }
}

fn s(a: &Value, k: &str) -> Option<String> {
    a.get(k).and_then(|v| v.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty())
}

fn f(a: &Value, k: &str) -> Option<f64> {
    a.get(k).and_then(|v| v.as_f64())
}

fn resolve(session: &Path, p: &str) -> PathBuf {
    let p: PathBuf = match p.strip_prefix("~/") {
        Some(rest) => std::env::var_os("HOME").map(|h| PathBuf::from(h).join(rest)).unwrap_or_else(|| p.into()),
        None => p.into(),
    };
    if p.is_absolute() { p } else { session.join(p) }
}

fn slug(x: &str) -> String {
    let mut o = String::new();
    for c in x.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            o.push(c);
        } else if !o.ends_with('-') && !o.is_empty() {
            o.push('-');
        }
    }
    o.trim_end_matches('-').to_string()
}

/// A file's samples (mono, 48 kHz), cut to from_s..to_s.
fn read(ctx: &Ctx, a: &Value, key: &str) -> Result<(Vec<f32>, PathBuf)> {
    let p = s(a, key).ok_or_else(|| anyhow!("give `{key}` (a WAV file)"))?;
    let path = resolve(&ctx.session.dir, &p);
    if !path.exists() {
        bail!("no file at {}", path.display());
    }
    let x = load_wav_mono(&path, RATE)?;
    let n = x.len();
    let i0 = f(a, "from_s").map(|t| ((t.max(0.0) * RATE as f64) as usize).min(n)).unwrap_or(0);
    let i1 = f(a, "to_s").map(|t| ((t * RATE as f64) as usize).min(n)).unwrap_or(n);
    if i1 <= i0 {
        bail!("from_s/to_s leave nothing of {} ({:.1} s long)", path.display(), n as f64 / RATE as f64);
    }
    Ok((x[i0..i1].to_vec(), path))
}

/// The target's sound so far (what a new block at the end of its chain would get).
fn target_sound(ctx: &mut Ctx, target: &str) -> Result<Vec<f32>> {
    let st = ctx.session.load()?;
    let loops = ctx.loops(&st)?;
    let setup = ctx.setup(&st)?;
    let warm = setup.chains.values().any(|v| !v.is_empty());
    let tap = if target == "master" { None } else { Some(target) };
    let r = render::mix::render(&loops, &setup, tap, if warm { 2 } else { 1 }, false)?;
    Ok(render::measure::mid(&r.audio))
}

fn tone_json(t: &tone::describe::Tone) -> Value {
    let bands: Vec<Value> = tone::describe::centres().iter().zip(&t.bands_db).map(|(f, b)| json!([f.round(), (b * 10.0).round() / 10.0])).collect();
    json!({
        "character": t.character(), "distortion_flatness": t.flatness, "dynamics_db": t.dyn_db, "decay_db_250ms": t.decay_db,
        "centroid_hz": t.centroid_hz, "low_vs_lowmid_db": t.low_db, "presence_vs_mid_db": t.presence_db, "top_vs_upper_mid_db": t.top_db,
        "frame_crest_db": t.frame_crest_db, "playing_s": t.playing_s, "thirds_db": bands
    })
}

fn describe_tone(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let (x, what) = if s(a, "file").is_some() {
        let (x, p) = read(ctx, a, "file")?;
        (x, p.display().to_string())
    } else if let Some(t) = s(a, "target") {
        (target_sound(ctx, &t)?, format!("the {t} target's current sound"))
    } else {
        bail!("give `file` (a WAV) or `target`");
    };
    let t = tone::describe::describe(&x, RATE);
    if t.playing_s < 0.3 {
        bail!("{what} is silent or nearly so ({:.1} s of playing)", t.playing_s);
    }
    let bands: Vec<String> = tone::describe::centres()
        .iter()
        .zip(&t.bands_db)
        .filter(|(f, _)| tone::describe::scored(**f))
        .map(|(f, b)| format!("{}{:+.0}", if *f >= 1000.0 { format!("{:.1}k:", f / 1000.0) } else { format!("{f:.0}:") }, b))
        .collect();
    let text = format!(
        "Tone of {what} ({:.1} s long):\n{}\nThird-octave spectrum (dB, averaged to 0): {}",
        x.len() as f64 / RATE as f64,
        t.words(),
        bands.join(" ")
    );
    Ok(Out { text, data: Some(tone_json(&t)), pictures: vec![], is_error: false })
}

fn match_tone(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let target = s(a, "target").unwrap_or_else(|| "guitar".into());
    let name = s(a, "name").unwrap_or_else(|| "Matched tone".into());
    let who = s(a, "as");
    let (reference, rpath) = read(ctx, a, "reference")?;
    let dry = match s(a, "dry") {
        Some(_) => {
            let mut b = a.clone();
            b["from_s"] = Value::Null;
            b["to_s"] = Value::Null;
            read(ctx, &b, "dry")?.0
        }
        None => target_sound(ctx, &target)?,
    };
    // With `dry` the fit sees that file, but the block still goes at the end of the target's chain.
    let ahead = if s(a, "dry").is_some() {
        let st = ctx.session.load()?;
        ctx.setup(&st)?.chains.get(target.as_str()).map_or(0, |c| c.len())
    } else {
        0
    };
    let work = ctx.session.dir.join("tone-work");
    let m = tone::match_tone(&dry, &reference, RATE, &work, &name, 160)?;
    let d = m.core.drive1_db;
    let mut id = slug(&name);
    if !id.starts_with(&target) {
        id = format!("{target}-{id}");
    }
    let st = ctx.session.load()?;
    let base = id.clone();
    let mut k = 2;
    while st.find(&id).is_some() {
        id = format!("{base}-{k}");
        k += 1;
    }
    let fname = rpath.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let distorted = m.matched.flatness > 1.5 * m.dry.flatness.max(0.005);
    let intent = if distorted {
        json!({"metric": "crest_db", "direction": "down"})
    } else if m.matched.centroid_hz > m.dry.centroid_hz {
        json!({"metric": "centroid_hz", "direction": "up"})
    } else {
        json!({"metric": "centroid_hz", "direction": "down"})
    };
    let mut manifest = json!({
        "id": id, "name": name,
        "description": format!("The tone of {fname}, copied by measurement ({}). Slider: dry to the matched tone.", m.reference.character()),
        "target": target,
        "slider": {"bipolar": false, "pos_label": "more of the matched tone", "default": 1.0},
        "params": [
            {"param": "mix", "points": [[0.0, 0.0], [0.3, 1.0], [1.0, 1.0]]},
            {"param": "drive_db", "points": [[0.0, d - 12.0], [0.3, d - 9.0], [1.0, d]]}
        ],
        "options": [
            {"id": "gain", "label": "Gain", "param": "gain", "min": -12.0, "max": 12.0, "default": 0.0, "unit": "dB"},
            {"id": "brightness", "label": "Brightness", "param": "brightness", "min": -8.0, "max": 8.0, "default": 0.0, "unit": "dB"}
        ],
        "intent": intent
    });
    let mut args = json!({"code": m.code, "manifest": manifest});
    if let Some(w) = &who {
        args["as"] = json!(w);
    }
    let mut out = crate::tools::call(ctx, "create_block", &args, who.clone());
    if out.is_error && out.text.contains("intent") {
        manifest.as_object_mut().unwrap().remove("intent");
        args["manifest"] = manifest;
        out = crate::tools::call(ctx, "create_block", &args, who.clone());
    }
    let mut text = format!("match_tone on {} ({:.1} s of reference):\n{}\n", rpath.display(), reference.len() as f64 / RATE as f64, m.words());
    if m.limits.is_empty() {
        text.push_str("\nNothing measured stands out as unmatched.\n");
    } else {
        text.push_str("\nNot matched:\n");
        for l in &m.limits {
            text.push_str(&format!("- {l}\n"));
        }
    }
    if ahead > 0 {
        text.push_str(&format!("\nNote: it was fitted on the `dry` file, but {target} already has {ahead} block(s) ahead of this one, so it hears their output, not the dry sound. Bypass or remove them if the match is meant to replace them.\n"));
    }
    text.push_str("\nThese are measurements, not listening: the owner should judge it by ear.\n\n");
    text.push_str(&out.text);
    let data = json!({"match": {"core": m.core, "post": m.post, "spec_before_db": m.spec_before_db, "spec_after_db": m.spec_after_db,
        "flat_err_before": m.flat_err_before, "flat_err_after": m.flat_err_after, "fit_ms": m.ms, "evals": m.evals, "limits": m.limits,
        "reference": tone_json(&m.reference), "dry": tone_json(&m.dry), "matched": tone_json(&m.matched)}, "block": out.data});
    Ok(Out { text, data: Some(data), pictures: out.pictures, is_error: out.is_error })
}
