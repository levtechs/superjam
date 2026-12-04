//! Instruments of the project's own, written in Faust from a description: made,
//! checked, auditioned, kept or discarded like blocks. They live in
//! `<project>/instruments/<id>/v<N>/` and a song part names one `custom:<id>`.

use crate::ctx::Ctx;
use crate::tools::{Out, ToolDef};
use anyhow::{Result, anyhow, bail};
use inst::faust::{self as cf, Custom, Manifest, Stats, cents, fundamental};
use inst::{Note, midi_hz};
use kit::Stem;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Instant;

const NAMES: [&str; 7] = ["create_sound", "create_instrument", "revise_instrument", "accept_instrument", "reject_instrument", "list_instruments", "audition_instrument"];
const RATE: u32 = render::RATE;
/// Peaks above this (-0.5 dB of full scale) for a 4-note chord at full strength fail.
const CLIP: f32 = 0.944;
/// Pitch must be this close to the asked note.
const CENTS: f64 = 25.0;
/// One voice may take this share of real time.
const CPU: f64 = 0.02;
const DEFAULT_RANGE: [u8; 2] = [36, 84];

pub fn has(name: &str) -> bool {
    NAMES.contains(&name)
}

fn schema(props: Value, required: &[&str]) -> Value {
    let mut p = props;
    p["as"] = json!({"type": "string", "description": "Your name, when several agents share the session."});
    json!({"type": "object", "properties": p, "required": required})
}

pub fn defs() -> Vec<ToolDef> {
    let id = json!({"type": "string", "description": "The instrument's id, as create_instrument or list_instruments gave it (without 'custom:')."});
    let range = json!({"description": "Lowest and highest note it is meant for: [lo, hi] as MIDI numbers or names like [\"C2\", \"C6\"]. Default C2 to C6."});
    vec![
        ToolDef {
            name: "create_instrument",
            description: "Makes a new instrument for this project from a Faust program (get_guide(\"Making instruments\") has the contract and starting programs). The program takes no input and has controls freq (Hz), gain (0..1) and gate (1 while the key is down); every note gets its own voice (16 at most). It is kept only when the checks pass: it compiles, makes sound, no NaN, notes stop within 4 s of release, one voice costs under 2% of real time, and where a clear pitch is heard it is within 25 cents of the asked note. A noisy or growling sound without a clear pitch and a loud one are kept with a warning, not refused. A kept one is a draft the person keeps or discards; a song part plays it with set_part instrument \"custom:<id>\".",
            schema: schema(
                json!({
                    "name": {"type": "string", "description": "A short name the person sees, like 'Warm pad'."},
                    "description": {"type": "string", "description": "One line on how it sounds, in plain words."},
                    "code": {"type": "string", "description": "The Faust program."},
                    "range": range
                }),
                &["name", "code"],
            ),
        },
        ToolDef {
            name: "revise_instrument",
            description: "Makes a new version of a project instrument: a new program in `code`, and/or a new name, description or range. The same checks run; a failed revision leaves it as it was. The new version is a draft the person keeps or discards (discarding goes back to the last kept version).",
            schema: schema(json!({"id": id, "code": {"type": "string"}, "name": {"type": "string"}, "description": {"type": "string"}, "range": range}), &["id"]),
        },
        ToolDef {
            name: "accept_instrument",
            description: "Marks a draft instrument as kept, so it shows in the Sound picker. Normally the person decides by listening: call it only when they asked you to.",
            schema: schema(json!({"id": id}), &["id"]),
        },
        ToolDef {
            name: "reject_instrument",
            description: "Discards a draft instrument: a new one is removed, a revised one goes back to its last kept version.",
            schema: schema(json!({"id": id}), &["id"]),
        },
        ToolDef {
            name: "list_instruments",
            description: "The project's own instruments (id, name, description, range, version, draft or kept, who made it) and the built-in ones.",
            schema: schema(json!({}), &[]),
        },
        ToolDef {
            name: "audition_instrument",
            description: "Plays a project instrument alone through a short phrase, offline, and writes it to a WAV in the project's renders folder. Returns the path, measurements (level, brightness, attack, sustain, width, the pitch of each single note, how long notes ring after release) and a picture: plain sine tones of the same notes against the instrument, at matched loudness. `notes`: steps separated by spaces, chords joined with '+', like \"C3 E3 G3 C4 C3+E3+G3\" (each step half a second, the last one longer). Default: a phrase across its range, soft and loud.",
            schema: schema(json!({"id": id, "notes": {"type": "string"}}), &["id"]),
        },
        sound_def(),
    ]
}

pub fn call(ctx: &mut Ctx, name: &str, a: &Value, who: &str) -> Result<Out> {
    let project = ctx.session.dir.clone();
    inst::set_project(Some(project.clone()));
    match name {
        "create_instrument" => create(&project, a, who),
        "revise_instrument" => revise(&project, a, who),
        "accept_instrument" => accept(&project, a),
        "reject_instrument" => reject(&project, a),
        "list_instruments" => Ok(list(&project)),
        "audition_instrument" => audition(&project, a),
        "create_sound" => create_sound(&project, a),
        other => bail!("no instrument tool named '{other}'"),
    }
}

fn s(a: &Value, k: &str) -> Option<String> {
    a.get(k).and_then(|v| v.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty())
}

fn ok(text: impl Into<String>, data: Value) -> Out {
    Out { text: text.into(), data: Some(data), ..Default::default() }
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "instrument".into() } else { out }
}

fn key_name(k: u8) -> String {
    song::theory::key_name(k)
}

fn parse_range(v: Option<&Value>, old: [u8; 2]) -> Result<[u8; 2]> {
    let Some(v) = v.filter(|v| !v.is_null()) else { return Ok(old) };
    let arr = v.as_array().filter(|x| x.len() == 2).ok_or_else(|| anyhow!("range is [lo, hi], like [36, 84] or [\"C2\", \"C6\"]"))?;
    let mut r = [0u8; 2];
    for (i, x) in arr.iter().enumerate() {
        r[i] = match x {
            Value::Number(n) => n.as_u64().filter(|n| *n <= 127).ok_or_else(|| anyhow!("range: {n} is not a MIDI note (0 to 127)"))? as u8,
            Value::String(t) => song::theory::parse_key(t)?,
            _ => bail!("range is [lo, hi], like [36, 84] or [\"C2\", \"C6\"]"),
        };
    }
    if r[1] < r[0] + 12 {
        bail!("range must span at least an octave (got {} to {})", key_name(r[0]), key_name(r[1]));
    }
    if r[0] < 12 || r[1] > 120 {
        bail!("range {} to {} is outside what can be heard as notes; keep it within C0 to C9", key_name(r[0]), key_name(r[1]));
    }
    Ok(r)
}

fn need(project: &Path, a: &Value) -> Result<cf::Entry> {
    let id = s(a, "id").ok_or_else(|| anyhow!("give the instrument's id"))?;
    let id = id.strip_prefix(cf::PREFIX).unwrap_or(&id).to_lowercase();
    cf::entry(project, &id).ok_or_else(|| {
        let have: Vec<String> = cf::entries(project).iter().map(|e| e.manifest.id.clone()).collect();
        anyhow!("no instrument '{id}' in this project{}", if have.is_empty() { ". create_instrument makes one".to_string() } else { format!(". There are: {}", have.join(", ")) })
    })
}

/// Removes a version folder, and the instrument's folder when nothing is left.
fn drop_version(project: &Path, id: &str, version: u32) {
    let _ = std::fs::remove_dir_all(cf::version_dir(project, id, version));
    if cf::versions(project, id).is_empty() {
        let _ = std::fs::remove_dir_all(cf::dir(project, id));
    }
}

// ------------------------------------------------------------------ checks

struct Checked {
    fails: Vec<String>,
    lines: Vec<String>,
    warnings: Vec<String>,
    data: Value,
}

fn peak(s: &Stem) -> f32 {
    s.l.iter().chain(&s.r).fold(0.0f32, |m, v| m.max(v.abs()))
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

fn mono(s: &Stem) -> Vec<f32> {
    s.l.iter().zip(&s.r).map(|(a, b)| 0.5 * (a + b)).collect()
}

fn n(start_s: f64, dur_s: f64, key: u8, vel: u8) -> Note {
    Note { start_s, dur_s, key, vel }
}

fn release_problems(st: &Stats, what: &str, fails: &mut Vec<String>) {
    if st.trapped {
        fails.push(format!("the program crashed while playing {what}"));
    }
    if st.non_finite > 0 {
        fails.push(format!("{what} produced {} invalid samples (NaN or infinity): look for a division by zero or a filter that blows up", st.non_finite));
    }
    if st.cut_releases > 0 {
        fails.push(format!("{what} still sounds 4 s after the key is let go: the release must fall to silence (multiply the output by an envelope driven by gate, and keep feedback below 1 once gate is 0)"));
    }
}

fn checks(c: &Custom, range: [u8; 2], info: &pedal::FaustInfo) -> Checked {
    let (lo, hi) = (range[0] as f64, range[1] as f64);
    let keys: Vec<u8> = [0.15, 0.5, 0.85].iter().map(|t| (lo + (hi - lo) * t).round() as u8).collect();
    let (mut fails, mut lines, mut warnings) = (vec![], vec![], vec![]);
    let mut pitches = vec![];
    let mut longest: f64 = 0.0;
    let tail = cf::TAIL_CAP_S + 0.5;
    for &k in &keys {
        let (s, st) = c.render_with(&[n(0.0, 1.0, k, 127)], RATE, 1.0 + tail, 0, false);
        longest = longest.max(st.longest_release_s);
        let nm = key_name(k);
        release_problems(&st, &nm, &mut fails);
        let m = mono(&s);
        let held = &m[..RATE as usize];
        let level = db(rms(held));
        let want = midi_hz(k as f64);
        let a = (0.25 * RATE as f64) as usize;
        let f0 = fundamental(&m[a..(a + 24000).min(m.len())], RATE, want);
        if level < -60.0 {
            fails.push(format!("{nm} makes no sound (level {level:.0} dBFS while the key is held)"));
            pitches.push(json!({"note": nm, "level_db": level, "hz": null}));
            continue;
        }
        match f0 {
            Some(f) => {
                let ce = cents(f, want);
                lines.push(format!("{nm}: {f:.1} Hz for {want:.1} Hz ({ce:+.1} cents), level {level:.1} dBFS, rings {:.2} s after release", st.longest_release_s));
                if ce.abs() > CENTS {
                    fails.push(format!("{nm} sounds at {f:.1} Hz, {ce:+.0} cents from the asked {want:.1} Hz: the pitch must follow `freq` (a delay-line string needs its own delay subtracted from the period)"));
                }
                pitches.push(json!({"note": nm, "hz": f, "want_hz": want, "cents": ce, "level_db": level, "release_s": st.longest_release_s}));
            }
            None => {
                warnings.push(format!("{nm} has no clear pitch a quarter to half a second in (noisy, a chord, or a growl that moves): fine for an effect or a growl; for a bass or a lead, make the fundamental follow `freq`"));
                pitches.push(json!({"note": nm, "hz": null, "want_hz": want, "level_db": level}));
            }
        }
    }
    // A 4-note chord at full strength.
    let mid = keys[1];
    let mut chord: Vec<u8> = [0u8, 4, 7, 12].iter().map(|d| mid + d).collect();
    while chord[3] > range[1] && chord[0] >= range[0] + 12 {
        chord.iter_mut().for_each(|k| *k -= 12);
    }
    let notes: Vec<Note> = chord.iter().map(|k| n(0.0, 1.5, *k, 127)).collect();
    let (s, st) = c.render_with(&notes, RATE, 1.5 + tail, 0, false);
    longest = longest.max(st.longest_release_s);
    release_problems(&st, "the chord", &mut fails);
    let pk = peak(&s);
    let chord_name = chord.iter().map(|k| key_name(*k)).collect::<Vec<_>>().join("+");
    lines.push(format!("chord {chord_name} at full strength: peak {:.1} dBFS", db(pk)));
    if pk > CLIP {
        warnings.push(format!("loud: a 4-note chord ({chord_name}) at full strength peaks at {:+.1} dBFS: give its track a level about {:.0} dB lower, or multiply the output by about {:.2}", db(pk), db(pk) + 3.0, 0.7 / pk));
    } else if db(pk) < -30.0 {
        warnings.push(format!("quiet: the full-strength chord peaks at only {:.0} dBFS; the part's level will need raising (or multiply the output by about {:.1})", db(pk), 0.5 / pk.max(1e-6)));
    }
    // What one voice costs: a two-second note, best of two.
    let mut best = f64::MAX;
    for _ in 0..2 {
        let t0 = Instant::now();
        let _ = c.render_with(&[n(0.0, 2.0, mid, 100)], RATE, 2.0, 0, false);
        best = best.min(t0.elapsed().as_secs_f64() / 2.0);
    }
    lines.push(format!("one voice costs {:.2}% of real time", best * 100.0));
    if best > CPU {
        fails.push(format!("one voice takes {:.1}% of real time, over 2%: sixteen notes would not keep up. Use fewer oscillators or shorter filters", best * 100.0));
    }
    lines.push(format!("longest ring after release: {longest:.2} s"));
    if !c.has_gain() {
        warnings.push("no `gain` control: every note sounds equally loud however hard it is played".into());
    }
    for (what, lic) in &info.licences {
        let l = lic.to_uppercase();
        if l.contains("GPL") && !l.contains("EXCEPTION") && !l.contains("LGPL") {
            warnings.push(format!("uses library code under a share-alike licence ({what}: {lic}); fine for your own music, but an instrument that ships with SuperJam should use other functions"));
        }
    }
    let data = json!({
        "pitches": pitches, "chord": chord_name, "chord_peak_db": db(pk), "cpu_per_voice": best,
        "longest_release_s": longest, "outputs": c.outputs(), "has_gain": c.has_gain(),
    });
    Checked { fails, lines, warnings, data }
}

/// Compiles `code` into version `version` of `m.id`, runs the checks, and keeps it
/// (as a draft unless `who` is the person) only when they pass.
fn build(project: &Path, mut m: Manifest, version: u32, code: &str, who: &str, revised: bool) -> Result<Out> {
    let dir = cf::version_dir(project, &m.id, version);
    let _ = std::fs::remove_dir_all(&dir);
    let fail = |text: String| -> Result<Out> {
        drop_version(project, &m.id, version);
        Ok(Out { text, is_error: true, ..Default::default() })
    };
    let compiled = match pedal::faust::compile(code, cf::FILE, &dir) {
        Ok(c) => c,
        Err(e) => return fail(format!("Not kept: the program does not compile.\n{}", e.message)),
    };
    let module = match pedal::DspModule::load(&compiled.wasm, &compiled.json) {
        Ok(x) => x,
        Err(e) => return fail(format!("Not kept: the compiled program does not load: {e:#}")),
    };
    let c = match Custom::new(module.clone(), &format!("{}{}", cf::PREFIX, m.id), (m.range[0], m.range[1])) {
        Ok(c) => c,
        Err(e) => return fail(format!("Not kept: {e:#}")),
    };
    let ch = checks(&c, m.range, &module.info);
    let measured = ch.lines.iter().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n");
    if !ch.fails.is_empty() {
        drop_version(project, &m.id, version);
        let mut t = format!("Not kept: '{}' failed the checks.\n", m.name);
        for f in &ch.fails {
            t.push_str(&format!("- {f}\n"));
        }
        t.push_str(&format!("Measured:\n{measured}"));
        return Ok(Out { text: t, data: Some(json!({"kept": false, "fails": ch.fails, "checks": ch.data})), is_error: true, ..Default::default() });
    }
    m.by = who.to_string();
    m.accepted = who == "human";
    cf::write_manifest(&dir, &m)?;
    let state = if m.accepted { "kept" } else { "a draft the person keeps or discards" };
    let what = if revised { format!("Version {version} of '{}'", m.name) } else { format!("Made '{}'", m.name) };
    let mut t = format!(
        "{what} ({}{}, {} to {}), {state}. Checks passed:\n{measured}\n",
        cf::PREFIX,
        m.id,
        key_name(m.range[0]),
        key_name(m.range[1])
    );
    for w in &ch.warnings {
        t.push_str(&format!("Warning: {w}\n"));
    }
    t.push_str(&format!("Hear it with audition_instrument {{\"id\": \"{}\"}}; put it in a part with set_part instrument \"{}{}\".", m.id, cf::PREFIX, m.id));
    Ok(ok(t, json!({"kept": true, "id": m.id, "instrument": format!("{}{}", cf::PREFIX, m.id), "version": version, "draft": !m.accepted, "warnings": ch.warnings, "checks": ch.data})))
}

// ------------------------------------------------------------------ tools

fn create(project: &Path, a: &Value, who: &str) -> Result<Out> {
    let name = s(a, "name").ok_or_else(|| anyhow!("give the instrument a name, like 'Warm pad'"))?;
    let code = a.get("code").and_then(|v| v.as_str()).filter(|c| !c.trim().is_empty()).ok_or_else(|| anyhow!("give the Faust program in `code`; get_guide(\"Making instruments\") has starting programs"))?;
    let range = parse_range(a.get("range"), DEFAULT_RANGE)?;
    let base = slug(&name);
    let mut id = base.clone();
    let mut k = 2;
    while cf::dir(project, &id).exists() {
        id = format!("{base}-{k}");
        k += 1;
    }
    let m = Manifest { id, name, description: s(a, "description").unwrap_or_default(), range, by: String::new(), accepted: false };
    build(project, m, 1, code, who, false)
}

fn revise(project: &Path, a: &Value, who: &str) -> Result<Out> {
    let e = need(project, a)?;
    let old_dir = cf::version_dir(project, &e.manifest.id, e.version);
    let code = match a.get("code").and_then(|v| v.as_str()).filter(|c| !c.trim().is_empty()) {
        Some(c) => c.to_string(),
        None => std::fs::read_to_string(old_dir.join(format!("{}.dsp", cf::FILE))).map_err(|x| anyhow!("cannot read the current program: {x}"))?,
    };
    let mut m = e.manifest.clone();
    if let Some(n) = s(a, "name") {
        m.name = n;
    }
    if let Some(d) = a.get("description").and_then(|v| v.as_str()) {
        m.description = d.trim().to_string();
    }
    m.range = parse_range(a.get("range"), m.range)?;
    build(project, m, e.version + 1, &code, who, true)
}

fn accept(project: &Path, a: &Value) -> Result<Out> {
    let e = need(project, a)?;
    let mut m = e.manifest.clone();
    if !e.draft() {
        return Ok(ok(format!("'{}' is already kept (version {}).", m.name, e.version), json!({"id": m.id, "version": e.version})));
    }
    m.accepted = true;
    cf::write_manifest(&cf::version_dir(project, &m.id, e.version), &m)?;
    Ok(ok(format!("Kept '{}' (version {}); it shows in the Sound picker as \"{}\".", m.name, e.version, m.name), json!({"id": m.id, "version": e.version})))
}

/// Song sections whose parts name this instrument.
fn used_in(project: &Path, id: &str) -> Vec<String> {
    let Ok(Some(song)) = song::store::load(project) else { return vec![] };
    let v = serde_json::to_value(&song).unwrap_or(Value::Null);
    let want = format!("{}{}", cf::PREFIX, id);
    let mut out = vec![];
    if let Some(secs) = v.get("sections").and_then(|s| s.as_array()) {
        for sec in secs {
            if sec.to_string().contains(&format!("\"{want}\"")) {
                out.push(sec.get("id").and_then(|x| x.as_str()).unwrap_or("?").to_string());
            }
        }
    } else if v.to_string().contains(&format!("\"{want}\"")) {
        out.push("the song".into());
    }
    out
}

fn reject(project: &Path, a: &Value) -> Result<Out> {
    let e = need(project, a)?;
    let id = e.manifest.id.clone();
    if !e.draft() {
        bail!("'{}' is kept (version {}); there is no draft to discard", e.manifest.name, e.version);
    }
    let gone: Vec<u32> = cf::versions(project, &id).into_iter().filter(|v| e.kept.is_none_or(|k| *v > k)).collect();
    for v in &gone {
        let _ = std::fs::remove_dir_all(cf::version_dir(project, &id, *v));
    }
    let text = match e.kept {
        Some(k) => {
            let m = cf::read_manifest(&cf::version_dir(project, &id, k))?;
            format!("Discarded the draft; '{}' is back to version {k}.", m.name)
        }
        None => {
            let _ = std::fs::remove_dir_all(cf::dir(project, &id));
            let used = used_in(project, &id);
            let mut t = format!("Removed '{}'.", e.manifest.name);
            if !used.is_empty() {
                t.push_str(&format!(" The song still names it in {}; those parts will not play until they get another instrument (set_part instrument).", used.join(", ")));
            }
            t
        }
    };
    Ok(ok(text, json!({"id": id, "removed_versions": gone, "back_to": e.kept})))
}

/// The data shape the window's Sound picker can read.
fn entry_json(project: &Path, e: &cf::Entry) -> Value {
    let kept = e.kept_manifest(project);
    json!({
        "id": e.manifest.id,
        "instrument": format!("{}{}", cf::PREFIX, e.manifest.id),
        "name": e.manifest.name,
        "description": e.manifest.description,
        "range": [e.manifest.range[0], e.manifest.range[1]],
        "range_names": [key_name(e.manifest.range[0]), key_name(e.manifest.range[1])],
        "version": e.version,
        "draft": e.draft(),
        "kept_version": e.kept,
        "kept_name": kept.as_ref().map(|m| m.name.clone()),
        "by": e.manifest.by,
    })
}

fn list(project: &Path) -> Out {
    let es = cf::entries(project);
    let mut t = String::new();
    if es.is_empty() {
        t.push_str("No instruments of this project's own yet (create_instrument makes one).\n");
    } else {
        t.push_str("This project's instruments:\n");
        for e in &es {
            let m = &e.manifest;
            let state = match (e.draft(), e.kept) {
                (false, _) => "kept".to_string(),
                (true, None) => "draft".to_string(),
                (true, Some(k)) => format!("draft (version {k} is kept)"),
            };
            t.push_str(&format!("  {}{}: '{}', {}, {} to {}, version {}, {state}, by {}\n", cf::PREFIX, m.id, m.name, if m.description.is_empty() { "no description" } else { &m.description }, key_name(m.range[0]), key_name(m.range[1]), e.version, if m.by.is_empty() { "?" } else { &m.by }));
        }
    }
    t.push_str("Built in: ");
    t.push_str(&inst::list().iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", "));
    let custom: Vec<Value> = es.iter().map(|e| entry_json(project, e)).collect();
    let builtin: Vec<Value> = inst::list().into_iter().map(|(n, d)| json!({"instrument": n, "description": d})).collect();
    ok(t, json!({"custom": custom, "builtin": builtin}))
}

/// Steps of a phrase: each a list of keys.
fn parse_phrase(text: &str) -> Result<Vec<Vec<u8>>> {
    let mut steps = vec![];
    for tok in text.split(|c: char| c.is_whitespace() || c == ',' || c == '|').filter(|t| !t.is_empty()) {
        let keys = tok.split('+').filter(|k| !k.is_empty()).map(song::theory::parse_key).collect::<Result<Vec<u8>>>()?;
        if !keys.is_empty() {
            steps.push(keys);
        }
    }
    if steps.is_empty() {
        bail!("no notes in '{text}': write steps like \"C3 E3 G3 C3+E3+G3\"");
    }
    if steps.len() > 64 {
        bail!("at most 64 steps in an audition");
    }
    Ok(steps)
}

fn default_phrase(range: [u8; 2]) -> Vec<Vec<u8>> {
    let (lo, hi) = (range[0] as i32, range[1] as i32);
    let fit = |mut k: i32| {
        while k > hi {
            k -= 12;
        }
        while k < lo {
            k += 12;
        }
        k as u8
    };
    let r = (lo + (hi - lo) / 2) - ((lo + (hi - lo) / 2) % 12); // a C near the middle
    let mut v: Vec<Vec<u8>> = vec![vec![fit(lo + 2)]];
    for d in [0, 4, 7, 12, 7, 4] {
        v.push(vec![fit(r + d)]);
    }
    v.push(vec![fit(hi - 3)]);
    v.push(vec![fit(r), fit(r + 4), fit(r + 7), fit(r + 11)]);
    v
}

fn tones(notes: &[Note], frames: usize) -> Stem {
    let mut l = vec![0.0f32; frames];
    for nt in notes {
        let a = (nt.start_s * RATE as f64) as usize;
        let len = (nt.dur_s * RATE as f64) as usize;
        let w = 2.0 * std::f64::consts::PI * midi_hz(nt.key as f64) / RATE as f64;
        let g = 0.2 * nt.vel as f32 / 127.0;
        for i in 0..len.min(frames.saturating_sub(a)) {
            let env = (i as f32 / 240.0).min(1.0) * ((len - i) as f32 / 2400.0).min(1.0);
            l[a + i] += g * env * (w * i as f64).sin() as f32;
        }
    }
    Stem { r: l.clone(), l }
}

fn audition(project: &Path, a: &Value) -> Result<Out> {
    let e = need(project, a)?;
    let m = &e.manifest;
    let c = cf::load_from(project, &m.id)?;
    let steps = match s(a, "notes") {
        Some(t) => parse_phrase(&t)?,
        None => default_phrase(m.range),
    };
    let vels = [96u8, 64, 80, 110, 72, 100, 60, 120];
    let step_s = 0.5;
    let mut notes = vec![];
    for (i, keys) in steps.iter().enumerate() {
        let last = i + 1 == steps.len();
        let dur = if last { 1.5 } else { step_s * 0.9 };
        for k in keys {
            notes.push(n(i as f64 * step_s, dur, *k, if a.get("notes").is_none() { vels[i % vels.len()] } else { 100 }));
        }
    }
    let end = (steps.len() - 1) as f64 * step_s + 1.5;
    let total = end + 2.5;
    let (stem, st) = c.render_with(&notes, RATE, total, 1, true);
    let frames = stem.l.len();
    let path = song::cache::renders_dir(project).join(format!("instrument-{}.wav", m.id));
    std::fs::create_dir_all(path.parent().unwrap_or(project))?;
    render::sources::write_wav(&path, &stem, RATE)?;
    let ms = render::measure::measures(&stem, RATE);
    let mut lines = vec![];
    let out_of_range: Vec<String> = notes.iter().filter(|x| x.key < m.range[0] || x.key > m.range[1]).map(|x| key_name(x.key)).collect();
    let mut pitch = vec![];
    for (i, keys) in steps.iter().enumerate() {
        if keys.len() != 1 {
            continue;
        }
        let k = keys[0];
        let a0 = ((i as f64 * step_s + 0.08) * RATE as f64) as usize;
        let a1 = ((i as f64 * step_s + 0.44) * RATE as f64) as usize;
        let mo = mono(&Stem { l: stem.l[a0..a1.min(frames)].to_vec(), r: stem.r[a0..a1.min(frames)].to_vec() });
        let want = midi_hz(k as f64);
        let got = fundamental(&mo, RATE, want);
        pitch.push(match got {
            Some(f) => format!("{} {:+.0}", key_name(k), cents(f, want)),
            None => format!("{} ?", key_name(k)),
        });
    }
    let g = |k: &str| ms.get(k).copied().unwrap_or(0.0);
    lines.push(format!("peak {:.1} dBFS, loudness {:.1} LUFS, brightness (centroid) {:.0} Hz, attack {:.0} ms, sustain {:.0} ms, width {:.2}", g("peak_db"), g("lufs"), g("centroid_hz"), g("attack_ms"), g("sustain_ms"), g("width")));
    if !pitch.is_empty() {
        lines.push(format!("pitch of single notes, cents off: {}", pitch.join(", ")));
    }
    lines.push(format!("most voices at once {}, longest ring after release {:.2} s{}", st.most_voices, st.longest_release_s, if st.cut_releases > 0 { format!(", {} cut at 4 s", st.cut_releases) } else { String::new() }));
    if st.non_finite > 0 || st.trapped {
        lines.push(format!("PROBLEM: {} invalid samples{}", st.non_finite, if st.trapped { ", the program crashed" } else { "" }));
    }
    if !out_of_range.is_empty() {
        lines.push(format!("outside its range: {}", out_of_range.join(", ")));
    }
    let plain = tones(&notes, frames);
    let cmp = render::measure::compare(&plain, &stem, RATE);
    let png = render::picture::compare_png(&plain, &cmp.matched, RATE, 60.0 / step_s, &format!("{}: plain tones / the instrument", m.name), "plain sine tones", &m.name);
    let phrase = steps.iter().map(|k| k.iter().map(|x| key_name(*x)).collect::<Vec<_>>().join("+")).collect::<Vec<_>>().join(" ");
    let text = format!("Auditioned '{}'{} on {phrase} ({total:.1} s). Wrote {}.\n{}", m.name, if e.draft() { " (draft)" } else { "" }, path.display(), lines.join("\n"));
    Ok(Out {
        text,
        data: Some(json!({"path": path.display().to_string(), "phrase": phrase, "measures": ms, "stats": {"most_voices": st.most_voices, "stolen": st.stolen, "longest_release_s": st.longest_release_s, "cut_releases": st.cut_releases, "non_finite": st.non_finite, "trapped": st.trapped}, "pitch": pitch})),
        pictures: vec![(format!("{}: plain sine tones of the same notes against the instrument, at matched loudness", m.name), png)],
        is_error: false,
    })
}

// ------------------------------------------------------------------ one-shot sounds

/// Longest one-shot sound: a long riser or impact tail fits.
const SOUND_MAX_S: f64 = 12.0;
/// How long `gate` stays 1 at the start: a trigger, not a held key.
const TRIGGER_S: f64 = 0.01;

fn sound_def() -> ToolDef {
    ToolDef {
        name: "create_sound",
        description: "Makes a one-shot sound (a drum, a hit, a riser, a zap, any effect) from a Faust program and adds it to a kit of this project, so a track plays it as a row: kit:<kit>, row <row>. The program takes no input and has no pitch: `gate` is 1 for the first 10 ms (a trigger: use en.ar(attack, decay, gate) or a decay driven by it), `length` (if the program has it) is set to the length in seconds, and `gain` (if it has it) to 1. Other controls can be set with `controls` to make variants of one program. It is kept only when the checks pass: it compiles, makes sound (peak above -40 dBFS), ends (the last 2% of `length`, at least 10 ms, is 60 dB below its peak), has no DC offset, peaks under -0.3 dBFS, no NaN. The program is kept in the project (programs/<kit>/<row>.dsp) and the sound in the shared library's store (store:<hash>.flac); making it again with the same kit and row replaces it. get_guide(\"Making instruments\") has starting programs.",
        schema: schema(
            json!({
                "name": {"type": "string", "description": "What it is, like 'Laser zap'. The row is named from it unless `row` is given."},
                "code": {"type": "string", "description": "The Faust program."},
                "length": {"type": "number", "description": "Seconds the sound lasts, 0.05 to 12. Default 1."},
                "kit": {"type": "string", "description": "The project kit it joins (made if new). Default 'sounds' (played as kit:sounds)."},
                "row": {"type": "string", "description": "The row name in the kit. Default: from the name."},
                "controls": {"type": "object", "description": "Values for the program's other controls, like {\"tune\": 52}."},
                "description": {"type": "string"}
            }),
            &["name", "code"],
        ),
    }
}

/// Renders a one-shot program: gate as a trigger, `length`, `gain` and the given controls set.
fn render_shot(module: &pedal::DspModule, length: f64, controls: &serde_json::Map<String, Value>) -> Result<(Stem, usize, bool)> {
    let info = &module.info;
    if info.inputs > 0 {
        bail!("a sound takes no input, but this program has {} (its `process` must start from nothing, like `process = no.noise * en.ar(0.001, 0.2, gate)`)", info.inputs);
    }
    if info.outputs == 0 || info.outputs > 2 {
        bail!("a sound gives one (mono) or two (stereo) outputs; this program gives {}", info.outputs);
    }
    let gate = info.find("gate").map(|p| p.index).ok_or_else(|| anyhow!("the program has no `gate` control (write `gate = button(\"gate\");` and start the sound from it, like en.ar(0.001, 0.3, gate): Faust leaves out a control the sound does not use)"))?;
    let mut d = pedal::Dsp::new(module, RATE)?;
    if let Some(p) = info.find("length") {
        d.set_param(p.index, length as f32);
    }
    if let Some(p) = info.find("gain") {
        d.set_param(p.index, 1.0);
    }
    for (k, v) in controls {
        let x = v.as_f64().ok_or_else(|| anyhow!("controls: {k} needs a number"))? as f32;
        let p = info.params.iter().find(|p| p.shortname.eq_ignore_ascii_case(k)).ok_or_else(|| {
            let names: Vec<&str> = info.params.iter().map(|p| p.shortname.as_str()).filter(|n| !matches!(*n, "gate" | "gain" | "length")).collect();
            anyhow!("the program has no control '{k}'{}", if names.is_empty() { String::new() } else { format!(". Controls: {}", names.join(", ")) })
        })?;
        if x < p.min.min(p.max) || x > p.max.max(p.min) {
            bail!("control {k} runs from {} to {} (got {x})", p.min, p.max);
        }
        d.set_param(p.index, x);
    }
    let total = (length * RATE as f64).round() as usize;
    let off = ((TRIGGER_S * RATE as f64) as usize).max(1);
    let (mut l, mut r) = (Vec::with_capacity(total), Vec::with_capacity(total));
    let n_out = info.outputs;
    let mut bufs = vec![vec![0.0f32; pedal::host::MAX_FRAMES]; n_out];
    let mut pos = 0;
    let mut bad = 0;
    let mut trapped = false;
    d.set_param(gate, 1.0);
    while pos < total {
        let mut n = (total - pos).min(pedal::host::MAX_FRAMES);
        if pos < off {
            n = n.min(off - pos);
        } else if pos == off {
            d.set_param(gate, 0.0);
        }
        let mut outs: Vec<&mut [f32]> = bufs.iter_mut().map(|b| &mut b[..n]).collect();
        if !d.process(&[], &mut outs) {
            trapped = true;
            break;
        }
        for i in 0..n {
            let a = bufs[0][i];
            let b = if n_out > 1 { bufs[1][i] } else { a };
            for x in [a, b] {
                if !x.is_finite() {
                    bad += 1;
                }
            }
            l.push(if a.is_finite() { a } else { 0.0 });
            r.push(if b.is_finite() { b } else { 0.0 });
        }
        pos += n;
    }
    Ok((Stem { l, r }, bad, trapped))
}

fn create_sound(project: &Path, a: &Value) -> Result<Out> {
    let name = s(a, "name").ok_or_else(|| anyhow!("give the sound a name, like 'Laser zap'"))?;
    let code = a.get("code").and_then(|v| v.as_str()).filter(|c| !c.trim().is_empty()).ok_or_else(|| anyhow!("give the Faust program in `code`; get_guide(\"Making instruments\") has starting programs for sounds"))?;
    let length = a.get("length").and_then(|v| v.as_f64()).unwrap_or(1.0);
    if !(0.05..=SOUND_MAX_S).contains(&length) {
        bail!("length runs from 0.05 to {SOUND_MAX_S} seconds (got {length})");
    }
    let kit_id = slug(&s(a, "kit").unwrap_or_else(|| "sounds".into()));
    if crate::track_check::builtin_kits().iter().any(|k| k.id == kit_id) || kit_id == "naked-drums" {
        bail!("{kit_id} is a built-in kit; put your sounds in a kit of your own (kit: \"sounds\", or any other name)");
    }
    let row = slug(&s(a, "row").unwrap_or_else(|| name.clone()));
    let controls = a.get("controls").and_then(|v| v.as_object()).cloned().unwrap_or_default();
    // The program (and its settings) stay in the project, beside nothing else: the sound itself goes into the
    // shared library's store, as every sound a song plays does.
    let dir = project.join("programs").join(&kit_id);
    let tmp = song::cache::project_dir(project).join("build").join(format!("{kit_id}-{row}"));
    let _ = std::fs::remove_dir_all(&tmp);
    let fail = |text: String| -> Result<Out> {
        let _ = std::fs::remove_dir_all(song::cache::project_dir(project).join("build").join(format!("{kit_id}-{row}")));
        Ok(Out { text, is_error: true, ..Default::default() })
    };
    let compiled = match pedal::faust::compile(code, "sound", &tmp) {
        Ok(c) => c,
        Err(e) => return fail(format!("Not kept: the program does not compile.\n{}", e.message)),
    };
    let module = match pedal::DspModule::load(&compiled.wasm, &compiled.json) {
        Ok(x) => x,
        Err(e) => return fail(format!("Not kept: the compiled program does not load: {e:#}")),
    };
    let t0 = Instant::now();
    let (mut stem, bad, trapped) = match render_shot(&module, length, &controls) {
        Ok(x) => x,
        Err(e) => return fail(format!("Not kept: {e:#}")),
    };
    let took = t0.elapsed().as_secs_f64();
    // The checks.
    let (mut fails, mut warnings) = (vec![], vec![]);
    if trapped {
        fails.push("the program crashed while playing".to_string());
    }
    if bad > 0 {
        fails.push(format!("it produced {bad} invalid samples (NaN or infinity): look for a division by zero or a filter that blows up"));
    }
    let pk = peak(&stem);
    let frames = stem.l.len().max(1);
    let end_n = ((frames as f64 * 0.02) as usize).max((0.01 * RATE as f64) as usize).min(frames);
    let end_pk = stem.l[frames - end_n..].iter().chain(&stem.r[frames - end_n..]).fold(0.0f32, |m, v| m.max(v.abs()));
    let dc = stem.l.iter().chain(&stem.r).map(|v| *v as f64).sum::<f64>() / (2 * frames) as f64;
    let m = mono(&stem);
    // Where it sounds: from the first sample within 40 dB of the peak to the last.
    let thr = pk * 0.01;
    let first = m.iter().position(|v| v.abs() >= thr).unwrap_or(0);
    let last = m.iter().rposition(|v| v.abs() >= thr * 0.1).unwrap_or(0);
    let rms_all = db(rms(&m[first..last.max(first + 1).min(m.len())]));
    if db(pk) < -40.0 {
        fails.push(format!("it makes almost no sound (peak {:.0} dBFS): the trigger must start it (gate is 1 for the first 10 ms only), and the level must reach at least -40 dBFS", db(pk)));
    } else if db(end_pk) - db(pk) > -60.0 {
        fails.push(format!(
            "it does not end within its {length} s: the last {:.0} ms are only {:.0} dB below the peak (they must be 60 dB below). Make the decay shorter, or ask for a longer `length`",
            end_n as f64 * 1000.0 / RATE as f64,
            db(pk) - db(end_pk)
        ));
    }
    if dc.abs() > 0.01 && dc.abs() as f32 > 0.05 * pk {
        fails.push(format!("it has a DC offset (the average sits at {dc:+.3}): put fi.dcblocker at the end, or centre what drives it"));
    }
    if pk > 0.966 {
        fails.push(format!("it peaks at {:+.1} dBFS, over -0.3: multiply the output by about {:.2}", db(pk), 0.8 / pk));
    } else if db(pk) < -18.0 && db(pk) >= -40.0 {
        warnings.push(format!("quiet: it peaks at {:.0} dBFS; multiply the output by about {:.1}, or the row will need a gain_db", db(pk), 0.7 / pk.max(1e-6)));
    }
    for (what, lic) in &module.info.licences {
        let l = lic.to_uppercase();
        if l.contains("GPL") && !l.contains("EXCEPTION") && !l.contains("LGPL") {
            warnings.push(format!("uses library code under a share-alike licence ({what}: {lic}); fine for your own music"));
        }
    }
    let ms = render::measure::measures(&stem, RATE);
    let g = |k: &str| ms.get(k).copied().unwrap_or(0.0);
    let measured = format!(
        "  peak {:.1} dBFS, loudness while it sounds {rms_all:.1} dB RMS, brightness (centroid) {:.0} Hz, width {:.2}\n  starts at {:.0} ms, falls 40 dB below its peak at {:.2} s, the end is {:.0} dB below the peak\n  rendering took {:.0} ms",
        db(pk),
        g("centroid_hz"),
        g("width"),
        first as f64 * 1000.0 / RATE as f64,
        last as f64 / RATE as f64,
        db(pk) - db(end_pk),
        took * 1000.0
    );
    let checks = json!({"peak_db": db(pk), "end_db_below_peak": db(pk) - db(end_pk), "dc": dc, "starts_s": first as f64 / RATE as f64, "sounds_until_s": last as f64 / RATE as f64, "centroid_hz": g("centroid_hz"), "width": g("width")});
    if !fails.is_empty() {
        let _ = std::fs::remove_dir_all(&tmp);
        let mut t = format!("Not kept: '{name}' failed the checks.\n");
        for f in &fails {
            t.push_str(&format!("- {f}\n"));
        }
        t.push_str(&format!("Measured:\n{measured}"));
        return Ok(Out { text: t, data: Some(json!({"kept": false, "fails": fails, "checks": checks})), is_error: true, ..Default::default() });
    }
    // A short fade so the last sample is zero.
    let fade = ((0.003 * RATE as f64) as usize).min(frames);
    for i in 0..fade {
        let g = i as f32 / fade as f32;
        let k = frames - 1 - i;
        stem.l[k] *= g;
        stem.r[k] *= g;
    }
    let wav = tmp.join(format!("{row}.wav"));
    render::sources::write_wav(&wav, &stem, RATE)?;
    let mut file = wav.to_string_lossy().into_owned();
    let mut conv = crate::convert::Conv::new(project);
    conv.file(&mut file)?;
    drop(conv);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("{row}.dsp")), code)?;
    std::fs::write(
        dir.join(format!("{row}.json")),
        serde_json::to_vec_pretty(&json!({"name": name, "description": s(a, "description").unwrap_or_default(), "length": length, "controls": controls}))?,
    )?;
    let _ = std::fs::remove_dir_all(&tmp);
    let mut lib = song::tracks::Library::load(project);
    let kit = lib.kits.entry(kit_id.clone()).or_insert_with(|| song::tracks::KitDef { id: kit_id.clone(), rows: Default::default() });
    let had = kit.rows.contains_key(&row);
    let entry: song::tracks::KitRow = serde_json::from_value(json!({"file": file}))?;
    kit.rows.insert(row.clone(), entry);
    let rows = kit.rows.keys().cloned().collect::<Vec<_>>().join(", ");
    lib.save(project)?;
    let mut t = format!(
        "{} '{name}': row \"{row}\" of kit:{kit_id} ({length} s; the program is in programs/{kit_id}/{row}.dsp, the sound in the shared sound library as {file}). Checks passed:\n{measured}\n",
        if had { "Replaced" } else { "Made" }
    );
    for w in &warnings {
        t.push_str(&format!("Warning: {w}\n"));
    }
    t.push_str(&format!("The kit's rows: {rows}. A track with sound \"kit:{kit_id}\" plays it with a hit on row \"{row}\"; the hit's strength sets its level."));
    Ok(ok(t, json!({"kept": true, "kit": format!("kit:{kit_id}"), "row": row, "file": file, "replaced": had, "warnings": warnings, "checks": checks})))
}
