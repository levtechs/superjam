//! The tools an agent calls. Each returns words, optional data and optional pictures.

use crate::ctx::Ctx;
use crate::session::{BlockEntry, Slot, State, now_ms};
use crate::{faustdoc, guide};
use anyhow::{Result, anyhow, bail};
use kit::Stem;
use pedal::block::BlockDef;
use pedal::manifest::{Direction, Manifest};
use render::RATE;
use render::check::Report;
use render::measure::{METRICS, compare};
use render::mix::{Rendered, render, run_block};
use render::sources::{TARGETS, is_target, mono_target};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Default)]
pub struct Out {
    pub text: String,
    pub data: Option<Value>,
    pub pictures: Vec<(String, Vec<u8>)>,
    pub is_error: bool,
}

impl Out {
    fn ok(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }
    fn err(text: impl Into<String>) -> Self {
        Self { text: text.into(), is_error: true, ..Default::default() }
    }
}

pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: Value,
}

fn schema(props: Value, required: &[&str]) -> Value {
    let mut p = props;
    p["as"] = json!({"type": "string", "description": "Your name, when several agents share the session."});
    json!({"type": "object", "properties": p, "required": required})
}

pub fn defs() -> Vec<ToolDef> {
    let block = json!({"type": "string", "description": "A block's id, as shown by get_state."});
    let target = json!({"type": "string", "description": "kick, snare, hats, toms, overheads, room, drums (all drums together), bass, guitar, keys, lead, voice or master."});
    let mut defs = vec![
        ToolDef {
            name: "get_state",
            description: "What is playing and what is in every chain: the loop, the targets, each block with its slider, options and whether it is still a draft, and the levels. Call this first.",
            schema: schema(json!({}), &[]),
        },
        ToolDef {
            name: "get_guide",
            description: "How to write a block: the contract, the manifest format, the checks, the measurements, Faust essentials with exact function signatures, and how common words map to signal changes. Read it once before your first block. Give `topic` for one section.",
            schema: schema(json!({"topic": {"type": "string", "description": "Contract, Manifest, Checks, Measurements, Faust essentials, Words to signal or Workflow."}}), &[]),
        },
        ToolDef {
            name: "search_library",
            description: "Finds tested recipes (complete blocks you can use or adapt) and Faust library functions that match some words, such as \"punchy\", \"compressor\" or \"pitch shift\".",
            schema: schema(json!({"query": {"type": "string"}}), &["query"]),
        },
        ToolDef {
            name: "get_faust_doc",
            description: "The full text of one thing found by search_library: a recipe's program and manifest, or a Faust library function's documentation and definition (for example an.amp_follower_ar).",
            schema: schema(json!({"name": {"type": "string"}}), &["name"]),
        },
        ToolDef {
            name: "create_block",
            description: "Makes a new effect and puts it where `manifest.target` says, as a draft the human hears at once. Put it on the track or group you want to change: target a song track by name (\"Piano\"), a bus (\"Room\") or master; it is checked on that track's own sound (the looping section if it plays there, else its first section) and added last to its fx as a song draft (keep_draft keeps it; set_track/set_bus fx or the curve fx:<id> move its slider). Band targets (kick .. voice, drums) are the band parts' chains, refused when that part plays nothing in the song. Give a Faust program in `code` and a `manifest`, or name a `recipe` (with optional manifest fields to override, such as target or name). The program is compiled and run at every quarter of the slider; it is only installed when the checks pass. Returns the measured table, warnings and a before/after picture.",
            schema: schema(
                json!({
                    "code": {"type": "string", "description": "The Faust program."},
                    "manifest": {"type": "object", "description": "id, name, description, target, slider, params, options, intent. get_guide(\"Manifest\") shows the format."},
                    "recipe": {"type": "string", "description": "Use a recipe from search_library instead of writing code."},
                    "position": {"type": "integer", "description": "Place in the chain, 1 is first. Default: last."}
                }),
                &[],
            ),
        },
        ToolDef {
            name: "revise_block",
            description: "Replaces a block's program, its manifest or both with a new version, keeping its place and slider. Give only what changes: `code`, and/or `manifest` fields to overwrite. The same checks run; a failed revision leaves the block as it was. The human can reject the revision and get the previous version back.",
            schema: schema(json!({"block": block, "code": {"type": "string"}, "manifest": {"type": "object"}}), &["block"]),
        },
        ToolDef {
            name: "render_and_measure",
            description: "Renders a target offline and compares two versions at matched loudness. With `block`: that block off against on (at its current slider, or at `slider`). Without: no blocks at all against everything as it is now. Returns measurements before and after, the largest changes by frequency, and a picture.",
            schema: schema(
                json!({
                    "target": target,
                    "block": block,
                    "slider": {"type": "number", "description": "-1 to 1. Measure the block at this position instead of its current one (does not move the real slider)."},
                    "picture": {"type": "boolean", "description": "Default true."}
                }),
                &[],
            ),
        },
        ToolDef {
            name: "probe_block",
            description: "Runs one block on test signals instead of the loop: its frequency response, how its gain changes with input level, the harmonics it adds to clean tones, its delay and how long it rings. Use this to understand what a block really does.",
            schema: schema(json!({"block": block, "slider": {"type": "number", "description": "-1 to 1. Default: the current position."}}), &["block"]),
        },
        ToolDef {
            name: "set_slider",
            description: "Moves a block's slider. -1 to 1 for bipolar blocks, 0 to 1 otherwise; 0 is off.",
            schema: schema(json!({"block": block, "value": {"type": "number"}}), &["block", "value"]),
        },
        ToolDef {
            name: "set_option",
            description: "Sets one of a block's options (a knob value, or a choice by name or number).",
            schema: schema(json!({"block": block, "option": {"type": "string"}, "value": {}}), &["block", "option", "value"]),
        },
        ToolDef {
            name: "move_block",
            description: "Moves a block to another place in its chain. Order matters: saturation before a reverb is not the same as after.",
            schema: schema(json!({"block": block, "position": {"type": "integer", "description": "1 is first."}}), &["block", "position"]),
        },
        ToolDef {
            name: "remove_block",
            description: "Takes a block out of its chain. Its versions stay on disk.",
            schema: schema(json!({"block": block}), &["block"]),
        },
        ToolDef {
            name: "set_mix",
            description: "Sets a level in dB, mutes a source, pans a band part or the kit (pan -1..1), or solos one or more targets (solo: \"bass\" or [\"bass\",\"keys\"]; \"\" clears it). level_db on a source (kick, snare, bass, guitar ...) is that part's level going into its blocks, -60 to 12. level_db on 'drums' is the whole kit after its blocks, and on 'master' the whole mix just before the safety limiter (both -24 to 12, 0 is unchanged): turn 'master' down when a render says the limiter is catching many peaks.",
            schema: schema(json!({"target": target, "level_db": {"type": "number"}, "mute": {"type": "boolean"}, "pan": {"type": "number", "description": "-1 left .. 1 right, 0 the middle; a band part, a drum bus or 'drums'"}, "solo": {"description": "one target, a list of targets to solo together, or \"\" / [] to clear"}}), &[]),
        },
        ToolDef {
            name: "set_loop",
            description: "Changes the practice loop (what plays when no song section is looping): the drummer's style in words ('funk', 'slow blues shuffle'; a real recorded groove is picked; \"\" returns to the standard rock groove), the tempo in bpm (0 returns to the tempo the groove was recorded at), a WAV file to use as the guitar loop (a dry recording works best; \"\" returns to the built-in riff), a groove file, the first bar or the number of bars.",
            schema: schema(json!({"style": {"type": "string"}, "bpm": {"type": "number"}, "guitar_wav": {"type": "string"}, "groove": {"type": "string"}, "start_bar": {"type": "integer"}, "bars": {"type": "integer"}}), &[]),
        },
        ToolDef {
            name: "accept",
            description: "Marks a draft block as kept. Normally the human decides this by listening: call it yourself only when the human asked you to, or when your instructions say to accept blocks on your own.",
            schema: schema(json!({"block": block}), &["block"]),
        },
        ToolDef {
            name: "reject",
            description: "Undoes a draft: a new block is removed, a revised block goes back to its last accepted version.",
            schema: schema(json!({"block": block}), &["block"]),
        },
        ToolDef {
            name: "export_wav",
            description: "Writes one pass of a target (default: the whole mix) to a WAV file in the session's renders folder (or to `path`) and returns the path. `bypass` renders with some blocks off (a list of block ids, or true for all) without changing the session.",
            schema: schema(json!({"target": target, "name": {"type": "string"}, "path": {"type": "string", "description": "Where to write the WAV: absolute, ~/..., or relative to the session folder. Default: <name>.wav in the project's cache folder outside the project (the answer gives the path)"}, "bypass": bypass_schema()}), &[]),
        },
        ToolDef {
            name: "transport",
            description: "Presses Play or Stop in the person's SuperJam window and moves its playhead, as they could themselves. It makes sound on their computer, so use it when they ask to hear something. `play` true or false. `bar` jumps to a bar of what is playing (1 is the first bar); `at_s` jumps to a time in seconds instead. `what` picks what Play plays: 'song' for the whole song, 'loop' for the looped part (choose which part loops with set_song_loop). With nothing given it only says what the window is playing and where the playhead is. The window must be open on this project.",
            schema: schema(json!({"play": {"type": "boolean"}, "bar": {"type": "number", "description": "1 is the first bar of what plays."}, "at_s": {"type": "number", "description": "Seconds from the start of what plays."}, "what": {"type": "string", "enum": ["song", "loop"]}}), &[]),
        },
    ];
    defs.extend(crate::song_tools::defs());
    defs.extend(crate::track_tools::defs());
    defs.extend(crate::lineup_tool::defs());
    defs.extend(crate::track_measure::defs());
    defs.extend(crate::parity_tools::defs());
    defs.extend(crate::library_tools::defs());
    defs.extend(crate::band_lane_tools::defs());
    defs.extend(crate::split_tool::defs());
    defs.extend(crate::jam_tools::defs());
    defs.extend(crate::tone_tools::defs());
    defs.extend(crate::inst_tools::defs());
    defs
}

pub fn bypass_schema() -> Value {
    json!({"description": "Blocks to leave out of this render: a list of block ids, or true for every block. The session is not changed."})
}

/// A copy of the state with the blocks named by `bypass` taken out of their chains,
/// and the names of the blocks taken out.
pub fn bypassed(st: &State, a: &Value) -> Result<(State, Vec<String>)> {
    let mut st = st.clone();
    let all = matches!(a.get("bypass"), Some(Value::Bool(true)));
    let ids: Vec<String> = match a.get("bypass") {
        None | Some(Value::Null) | Some(Value::Bool(_)) => vec![],
        Some(Value::String(x)) => vec![x.clone()],
        Some(Value::Array(v)) => v.iter().map(|x| x.as_str().map(String::from).ok_or_else(|| anyhow!("bypass is a list of block ids, or true for all"))).collect::<Result<_>>()?,
        _ => bail!("bypass is a list of block ids, or true for all"),
    };
    for id in &ids {
        if st.find(id).is_none() {
            bail!("bypass: no block '{id}' in any chain. get_state lists them");
        }
    }
    let mut gone = vec![];
    for chain in st.chains.values_mut() {
        chain.retain(|sl| {
            let off = all || ids.contains(&sl.block);
            if off {
                gone.push(sl.block.clone());
            }
            !off
        });
    }
    Ok((st, gone))
}

fn s(a: &Value, k: &str) -> Option<String> {
    a.get(k).and_then(|v| v.as_str()).map(String::from)
}
fn f(a: &Value, k: &str) -> Option<f32> {
    a.get(k).and_then(|v| v.as_f64()).map(|v| v as f32)
}
fn pct(v: f32) -> String {
    if v.abs() < 0.0005 { "0%".into() } else { format!("{:+.0}%", v * 100.0) }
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
    out.trim_end_matches('-').to_string()
}
fn merge(base: &mut Value, over: &Value) {
    if let (Some(b), Some(o)) = (base.as_object_mut(), over.as_object()) {
        for (k, v) in o {
            if k == "slider" && v.is_object() && b.get(k).is_some_and(|x| x.is_object()) {
                merge(b.get_mut(k).unwrap(), v);
            } else {
                b.insert(k.clone(), v.clone());
            }
        }
    }
}

fn seen_path(ctx: &Ctx, who: &str) -> std::path::PathBuf {
    ctx.session.dir.join(format!("seen-{}.json", slug(who)))
}

/// Arguments as agents tend to write them, turned into the form the tools read:
/// `name` or `id` for a new section, a take given by its file alone, and a
/// block's manifest fields written beside `code` in place of inside `manifest`.
fn tidy(name: &str, args: &Value) -> Value {
    let mut a = args.clone();
    let Some(o) = a.as_object_mut() else { return a };
    let has = |o: &serde_json::Map<String, Value>, k: &str| o.get(k).and_then(|v| v.as_str()).is_some_and(|v| !v.is_empty());
    if name == "set_section" && !has(o, "section") {
        if let Some(v) = ["id", "name"].iter().find_map(|k| o.get(*k).filter(|v| v.is_string()).cloned()) {
            o.insert("section".into(), v);
        }
    }
    if name == "set_take" && !has(o, "take") {
        let stem = o.get("file").and_then(|v| v.as_str()).and_then(|f| std::path::Path::new(f).file_stem().map(|s| s.to_string_lossy().to_string()));
        if let Some(stem) = stem {
            o.insert("take".into(), json!(stem));
        }
    }
    if name == "create_block" && !o.contains_key("manifest") && (o.contains_key("slider") || o.contains_key("params")) {
        let mut m = serde_json::Map::new();
        for k in ["id", "name", "description", "target", "slider", "params", "options", "intent", "match_loudness"] {
            if let Some(v) = o.remove(k) {
                m.insert(k.into(), v);
            }
        }
        o.insert("manifest".into(), Value::Object(m));
    }
    a
}

pub fn call(ctx: &mut Ctx, name: &str, args: &Value, default_as: Option<String>) -> Out {
    let tidied = tidy(name, args);
    let args = &tidied;
    let who = s(args, "as").or(default_as).unwrap_or_else(|| "agent".to_string());
    let news = human_news(ctx, &who);
    // The song's own news (what others changed since this caller last saw it) and the guard that keeps the
    // person's edits through this call's saves (song::edits).
    let dir = ctx.session.dir.clone();
    let before = song::store::load(&dir).ok().flatten();
    let song_news = before.as_ref().and_then(|b| song::edits::news(&dir, &who, b));
    let over: Vec<String> = match args.get("over") {
        Some(Value::String(x)) => vec![x.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => vec![],
    };
    song::edits::begin(&who, over);
    let t0 = Instant::now();
    let mut out = match dispatch(ctx, name, args, &who) {
        Ok(o) => o,
        Err(e) => Out::err(format!("{e:#}")),
    };
    let (kept, keep_failed) = song::edits::end();
    let after = song::store::load(&dir).ok().flatten();
    if let Some(a) = &after {
        if before.as_ref().map(|b| b.rev) != Some(a.rev) {
            match song::edits::record(&dir, before.as_ref(), a, &who, song::edits::is_decision(name)) {
                // Paths the agent replaced on the person's word: the review leaves them unticked.
                Ok(over) if !over.is_empty() => {
                    let mut paths: Vec<String> = over.iter().map(|k| k.review_path()).collect();
                    paths.dedup();
                    crate::track_tools::undoes_set(&dir, a.rev, &paths);
                }
                Ok(_) => {}
                Err(e) => eprintln!("superjam: could not record who changed what: {e:#}"),
            }
        }
        song::edits::mark_seen(&dir, &who, a.rev);
    }
    if !kept.is_empty() {
        // For the window: which of the person's edits stayed (lines read "- <path>: kept theirs ...").
        let split = |l: &String| l.strip_prefix("- ").and_then(|x| x.split_once(": kept theirs")).map(|(p, rest)| (p.to_string(), rest.contains("left your change out")));
        let (left, own): (Vec<_>, Vec<_>) = kept.iter().filter_map(split).partition(|(_, left)| *left);
        song::draft::note_kept(&dir, &song::draft::KeptTheirs {
            rev: after.as_ref().map(|a| a.rev).unwrap_or(0),
            by: who.clone(),
            paths: own.into_iter().map(|x| x.0).collect(),
            left_out: left.into_iter().map(|x| x.0).collect(),
        });
        // Two kinds: what the person changed with their own hands, and what they left out of an earlier draft.
        let left_line = |l: &&String| l.contains("left your change out");
        let (lines_left, lines_own): (Vec<&String>, Vec<&String>) = kept.iter().partition(left_line);
        if !lines_own.is_empty() {
            out.text.push_str(&format!("\nThe person edited these themselves, so their version stays:\n{}", lines_own.iter().map(|l| l.as_str()).collect::<Vec<_>>().join("\n")));
        }
        if !lines_left.is_empty() {
            out.text.push_str(&format!("\nThe person left these out when they chose what to keep of your earlier draft, so they stay as the person has them:\n{}", lines_left.iter().map(|l| l.as_str()).collect::<Vec<_>>().join("\n")));
        }
        out.text.push_str("\nPass `over` with a path (or [\"all\"]) only when they ask you to redo it.");
        if let Some(d) = out.data.as_mut().and_then(|d| d.as_object_mut()) {
            d.insert("kept_theirs".into(), json!(kept));
        }
    }
    if let Some(f) = keep_failed {
        out.text.push_str(&format!("\n{f}"));
    }
    // One line per call, so a session can be replayed and timed afterwards.
    ctx.session.log(&json!({"t": now_ms() as u64, "call": name, "by": who, "error": out.is_error, "ms": t0.elapsed().as_millis() as u64,
        "query": args.get("query").or(args.get("name")).or(args.get("topic")).or(args.get("block")).or(args.get("id")).cloned().unwrap_or(Value::Null),
        "block": args.get("block").cloned().unwrap_or(Value::Null), "section": args.get("section").cloned().unwrap_or(Value::Null), "rename": args.get("rename").cloned().unwrap_or(Value::Null),
        "why": if out.is_error { Value::String(out.text.lines().next().unwrap_or("").chars().take(200).collect()) } else { Value::Null }}));
    if let Ok(st) = ctx.session.load() {
        let _ = std::fs::write(seen_path(ctx, &who), serde_json::to_string(&st).unwrap_or_default());
    }
    let news: Vec<String> = [song_news, news].into_iter().flatten().collect();
    if !news.is_empty() {
        let n = news.join("\n\n");
        if let Some(d) = out.data.as_mut().and_then(|d| d.as_object_mut()) {
            d.insert("news".into(), json!(n));
        }
        out.text = format!("{n}\n\n{}", out.text);
    }
    out
}

fn dispatch(ctx: &mut Ctx, name: &str, a: &Value, who: &str) -> Result<Out> {
    match name {
        "get_state" => get_state(ctx),
        "get_guide" => Ok(match s(a, "topic") {
            Some(t) => match guide::topic(&t) {
                Some(x) => Out::ok(x),
                None => Out::err(format!("No section '{t}'. Sections: {}", guide::topics().iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(", "))),
            },
            None => Out::ok(guide::GUIDE),
        }),
        "search_library" => search(a),
        "get_faust_doc" => doc(a),
        "create_block" => create(ctx, a, who),
        "revise_block" => revise(ctx, a, who),
        "render_and_measure" | "probe_block" if exp("no_feedback") => bail!("measurements are not available in this session"),
        "render_and_measure" => measure(ctx, a),
        "probe_block" => probe(ctx, a),
        "set_slider" => set_slider(ctx, a),
        "set_option" => set_option(ctx, a),
        "move_block" => move_block(ctx, a),
        "remove_block" => remove_block(ctx, a),
        "set_mix" => set_mix(ctx, a),
        "set_loop" => set_loop(ctx, a),
        "accept" => accept(ctx, a),
        "reject" => reject(ctx, a),
        "export_wav" => export(ctx, a),
        "transport" => transport(ctx, a, who),
        other if crate::song_tools::has(other) => crate::song_tools::call_by(ctx, other, a, who),
        other if crate::track_tools::has(other) => crate::track_tools::call_by(ctx, other, a, who),
        other if crate::lineup_tool::has(other) => crate::lineup_tool::call_by(ctx, a, who),
        other if crate::track_measure::has(other) => crate::track_measure::call(ctx, a),
        other if crate::parity_tools::has(other) => crate::parity_tools::call_by(ctx, other, a, who),
        other if crate::library_tools::has(other) => crate::library_tools::call_by(ctx, other, a, who),
        other if crate::band_lane_tools::has(other) => crate::band_lane_tools::call_by(ctx, other, a, who),
        other if crate::split_tool::has(other) => crate::split_tool::call_by(ctx, other, a, who),
        other if crate::jam_tools::has(other) => crate::jam_tools::call(ctx, other, a),
        other if crate::tone_tools::has(other) => crate::tone_tools::call(ctx, other, a),
        other if crate::inst_tools::has(other) => crate::inst_tools::call(ctx, other, a, who),
        other => bail!("no tool named '{other}'. Tools: {}", defs().iter().map(|d| d.name).collect::<Vec<_>>().join(", ")),
    }
}

// ---------------------------------------------------------------- news

fn slots(st: &State) -> BTreeMap<String, (String, usize, Slot)> {
    let mut m = BTreeMap::new();
    for (t, v) in &st.chains {
        for (i, sl) in v.iter().enumerate() {
            m.insert(sl.block.clone(), (t.clone(), i, sl.clone()));
        }
    }
    m
}

/// What changed between two states, in words.
pub fn diff(old: &State, new: &State) -> Vec<String> {
    let name = |id: &str| new.blocks.get(id).or_else(|| old.blocks.get(id)).map(|b| b.name.clone()).unwrap_or_else(|| id.to_string());
    let (o, n) = (slots(old), slots(new));
    let mut out = Vec::new();
    for (id, (_, _, sl)) in &o {
        if !n.contains_key(id) {
            out.push(if sl.accepted.is_none() { format!("rejected {} ({id}); it is gone", name(id)) } else { format!("removed {} ({id})", name(id)) });
        }
    }
    for (id, (t, i, sl)) in &n {
        match o.get(id) {
            None => out.push(format!("added {} ({id}) on {t}", name(id))),
            Some((ot, oi, osl)) => {
                if ot != t || oi != i {
                    out.push(format!("moved {} ({id}) to place {} on {t}", name(id), i + 1));
                }
                if sl.version < osl.version {
                    out.push(format!("rejected the latest change to {} ({id}); it is back at version {}", name(id), sl.version));
                } else if sl.version > osl.version {
                    out.push(format!("{} ({id}) was revised to version {}", name(id), sl.version));
                }
                if osl.is_draft() && !sl.is_draft() {
                    out.push(format!("accepted {} ({id})", name(id)));
                }
                if (sl.slider - osl.slider).abs() > 0.005 {
                    out.push(format!("moved the {} ({id}) slider from {} to {}", name(id), pct(osl.slider), pct(sl.slider)));
                }
                for (k, v) in &sl.options {
                    if osl.options.get(k).is_none_or(|x| (x - v).abs() > 1e-6) {
                        out.push(format!("set {} ({id}) option {k} to {v}", name(id)));
                    }
                }
            }
        }
    }
    for t in TARGETS.iter() {
        let (a, b) = (old.gains_db.get(*t), new.gains_db.get(*t));
        if a != b {
            if let Some(b) = b {
                out.push(format!("set the {t} level to {b:+.1} dB"));
            }
        }
        if old.mute.contains(*t) != new.mute.contains(*t) {
            out.push(format!("{} {t}", if new.mute.contains(*t) { "muted" } else { "unmuted" }));
        }
    }
    for t in old.pans.keys().chain(new.pans.keys()).collect::<std::collections::BTreeSet<_>>() {
        let (a, b) = (old.pans.get(t).copied().unwrap_or(0.0), new.pans.get(t).copied().unwrap_or(0.0));
        if (a - b).abs() > 0.005 {
            out.push(format!("panned {t} {}", pan_words(b as f64)));
        }
    }
    if old.solo != new.solo {
        out.push(match &new.solo {
            Some(t) => format!("soloed {}", t.replace(",", " and ")),
            None => "cleared the solo".to_string(),
        });
    }
    if old.loop_cfg != new.loop_cfg {
        out.push("changed the loop (get_state describes it)".to_string());
    }
    out
}

fn human_news(ctx: &Ctx, who: &str) -> Option<String> {
    let seen: State = serde_json::from_str(&std::fs::read_to_string(seen_path(ctx, who)).ok()?).ok()?;
    let now = ctx.session.load().ok()?;
    if seen.rev == now.rev {
        return None;
    }
    // Blocks this agent put in itself (for example through a song script under the same name) are not news.
    let own: Vec<String> = slots(&now).into_iter().filter(|(id, (_, _, sl))| sl.by == who && !slots(&seen).contains_key(id)).map(|(id, _)| format!("({id}) on ")).collect();
    let lines: Vec<String> = diff(&seen, &now).into_iter().filter(|l| !(l.starts_with("added ") && own.iter().any(|o| l.contains(o.as_str())))).collect();
    if lines.is_empty() {
        return None;
    }
    let since = std::fs::metadata(seen_path(ctx, who)).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
    let others = authors_since(&ctx.session.dir.join("log.jsonl"), since, who);
    let head = if others.is_empty() {
        "the person in the window (or another agent)".to_string()
    } else {
        let names: Vec<String> = others.iter().map(|b| if b == "human" { "the person in the window".to_string() } else { format!("'{b}'") }).collect();
        names.join(" and ")
    };
    let hint = if !others.is_empty() && others.iter().all(|b| b != "human") {
        format!("\n(If that was you under another name, pass the same `as` (\"{who}\") everywhere, `sj run --as {who}` too.)")
    } else {
        String::new()
    };
    Some(format!("Since your last call, {head}:\n{}{hint}", lines.iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n")))
}

/// Who made changes (calls that did not fail) after `since` (ms), other than `who`, from the project's log, in
/// the order they first appear.
fn authors_since(log: &std::path::Path, since: u64, who: &str) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(log) else { return vec![] };
    let mut out: Vec<String> = Vec::new();
    for line in text.lines().rev() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if v["t"].as_u64().unwrap_or(0) <= since {
            break;
        }
        if v["error"].as_bool() == Some(true) || (v.get("call").is_none() && v.get("window").is_none()) {
            continue;
        }
        if let Some(b) = v["by"].as_str()
            && b != who
            && !out.iter().any(|o| o == b)
        {
            out.push(b.to_string());
        }
    }
    out.reverse();
    out
}

// ---------------------------------------------------------------- reading

fn describe_slot(ctx: &mut Ctx, st: &State, sl: &Slot) -> (String, Value) {
    let entry = st.blocks.get(&sl.block);
    let name = entry.map(|b| b.name.clone()).unwrap_or_else(|| sl.block.clone());
    let mut text = format!("{name} [{} v{}{}] slider {}", sl.block, sl.version, if sl.is_draft() { ", draft" } else { "" }, pct(sl.slider));
    let mut data = json!({"block": sl.block, "name": name, "version": sl.version, "draft": sl.is_draft(), "slider": sl.slider, "by": sl.by});
    if let Ok(def) = ctx.def(&sl.block, sl.version) {
        let m = serde_json::to_value(&def.manifest).unwrap_or(json!({}));
        let sv = &m["slider"];
        let pos = sv["pos_label"].as_str().unwrap_or("more");
        if def.manifest.slider.bipolar {
            text.push_str(&format!(" ({} .. {pos})", sv["neg_label"].as_str().unwrap_or("less")));
        } else {
            text.push_str(&format!(" (off .. {pos})"));
        }
        if let Some(opts) = m["options"].as_array() {
            for o in opts {
                let id = o["id"].as_str().unwrap_or("");
                let cur = sl.options.get(id).copied().or_else(|| o["default"].as_f64().map(|v| v as f32)).unwrap_or(0.0);
                let choices: Vec<&str> = o["choices"].as_array().map(|c| c.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
                if choices.is_empty() {
                    let n = |v: &Value| format!("{}", v.as_f64().unwrap_or(0.0) as f32);
                    let unit = o["unit"].as_str().unwrap_or("");
                    text.push_str(&format!("; {id} = {cur}{}{unit} ({} to {})", if unit.is_empty() { "" } else { " " }, n(&o["min"]), n(&o["max"])));
                } else {
                    text.push_str(&format!("; {id} = {} (one of {})", choices.get(cur.round() as usize).unwrap_or(&"?"), choices.join(", ")));
                }
            }
        }
        if !def.manifest.description.is_empty() {
            text.push_str(&format!("\n       {}", def.manifest.description));
        }
        data["manifest"] = m;
    }
    (text, data)
}

fn get_state(ctx: &mut Ctx) -> Result<Out> {
    let st = ctx.session.load()?;
    let loops = ctx.loops(&st)?;
    let mut text = format!("Loop: {}\n\nTargets: kick, snare, hats, toms, overheads, room (the drum kit's microphone groups), drums (all drums together), bass, guitar, keys, lead, voice (sung takes), master (everything).\n\nChains:\n", loops.about);
    let mut chains = serde_json::Map::new();
    let mut any = false;
    for t in TARGETS.iter() {
        let Some(v) = st.chains.get(*t) else { continue };
        if v.is_empty() {
            continue;
        }
        any = true;
        text.push_str(&format!("  {t}:\n"));
        let mut arr = Vec::new();
        for (i, sl) in v.iter().enumerate() {
            let (line, data) = describe_slot(ctx, &st, sl);
            text.push_str(&format!("    {}. {line}\n", i + 1));
            arr.push(data);
        }
        chains.insert(t.to_string(), Value::Array(arr));
    }
    if !any {
        text.push_str("  (all empty: every sound is dry)\n");
    }
    let mut lv = Vec::new();
    for src in render::sources::SOURCES.iter() {
        let g = st.gains_db.get(*src).copied().unwrap_or_else(|| render::sources::default_gain_db(src));
        lv.push(format!("{src} {g:+.0}{}", if st.mute.contains(*src) { " (muted)" } else { "" }));
    }
    text.push_str(&format!("\nLevels (dB): {}\n", lv.join(", ")));
    if let Some(sv) = &st.solo {
        text.push_str(&format!("Solo: {sv}\n"));
    }
    let song_now = song::store::load(&ctx.session.dir).ok().flatten();
    let song_rev = song_now.as_ref().map(|s| s.rev);
    let song_draft = song::draft::pending(&ctx.session.dir).ok().flatten().map(|(d, _)| d);
    let mut text = text;
    if let Some(line) = song_now.as_ref().and_then(crate::track_tools::state_line) {
        text.push_str(&format!("\n{line}"));
    }
    if let Some(line) = song_now.as_ref().map(crate::song_tools::lane_names_line).filter(|l| !l.is_empty()) {
        text.push_str(&format!("\n{line}"));
    }
    if let Some(d) = &song_draft {
        text.push_str(&format!("\n{}", song::draft::line(d)));
    }
    let window = crate::transport::window_open(&ctx.session.dir);
    text.push_str(&match &window {
        Some(w) => format!("\nWindow: {}", crate::transport::describe(w)),
        None => "\nWindow: not open on this project, so nothing can be played to the person right now.".to_string(),
    });
    Ok(Out { text, data: Some(json!({"rev": st.rev, "window": window, "song_rev": song_rev, "song_draft": song_draft, "bpm": loops.bpm, "beats": loops.beats, "seconds": loops.frames as f64 / loops.rate as f64, "chains": chains})), ..Default::default() })
}

/// Presses Play or Stop in the person's window and moves its playhead.
fn transport(ctx: &mut Ctx, a: &Value, who: &str) -> Result<Out> {
    use crate::transport as tp;
    use std::time::Duration;
    let dir = ctx.session.dir.clone();
    let Some(mut w) = tp::window_open(&dir) else {
        return Ok(Out::err("The SuperJam window is not open on this project, so nothing can be played. Ask the person to open SuperJam: your tools follow the project they have open."));
    };
    // A window that has only just opened the project needs a moment before it knows what plays.
    let t_open = Instant::now();
    while tp::opening(&w) && t_open.elapsed() < Duration::from_millis(5000) {
        std::thread::sleep(Duration::from_millis(100));
        match tp::window_open(&dir) {
            Some(n) => w = n,
            None => break,
        }
    }
    let play = a.get("play").and_then(Value::as_bool);
    let bar = a.get("bar").and_then(Value::as_f64);
    let at_s = a.get("at_s").and_then(Value::as_f64);
    let what = s(a, "what");
    if let Some(x) = &what {
        if x != "song" && x != "loop" {
            bail!("`what` is 'song' (the whole song) or 'loop' (the looped part). To choose which part loops, use set_song_loop.");
        }
    }
    if bar.is_some_and(|b| b < 1.0) {
        bail!("bars are counted from 1");
    }
    if at_s.is_some_and(|t| t < 0.0) {
        bail!("`at_s` cannot be negative");
    }
    if bar.is_some() && at_s.is_some() {
        bail!("give `bar` or `at_s`, not both");
    }
    if play.is_none() && bar.is_none() && at_s.is_none() && what.is_none() {
        return Ok(Out { text: tp::describe(&w), data: Some(json!({"window": w})), ..Default::default() });
    }
    if what.as_deref() == Some("song") && song::store::load(&dir).ok().flatten().is_none_or(|s| s.sections.is_empty()) {
        bail!("there is no song to play yet: write its parts first (set_section), then try again");
    }
    let seq = tp::read_request(&dir).map(|r| r.seq).unwrap_or(0).max(w.seq_done) + 1;
    tp::write_request(&dir, &tp::Request { seq, play, at_s, bar, what: what.clone(), by: who.to_string(), t_ms: tp::now_ms() })?;
    let t0 = Instant::now();
    let mut last = w;
    while t0.elapsed() < Duration::from_millis(4000) && last.seq_done < seq {
        std::thread::sleep(Duration::from_millis(50));
        if let Some(n) = tp::window_open(&dir) {
            last = n;
        }
    }
    if last.seq_done < seq {
        return Ok(Out::err("The window did not answer within 4 seconds. It may be busy: call transport with nothing given to see what it is doing."));
    }
    // One more look, so the answer shows the playhead after the jump.
    std::thread::sleep(Duration::from_millis(200));
    if let Some(n) = tp::window_open(&dir) {
        last = n;
    }
    // Say when what was asked for is past the end, so the agent learns the real length.
    let mut text = tp::describe(&last);
    if !last.getting_ready && !tp::opening(&last) {
        let name = tp::what_name(&last);
        let bars = last.bars.round() as i64;
        if let Some(b) = bar {
            if bars >= 1 && b.floor() as i64 > bars {
                let how = if last.what == "song" { "It went to the last bar instead." } else { "A loop wraps round, so it landed on the bar given below." };
                text = format!("There is no bar {}: {name} has {bars} bar{}. {how} {text}", b.floor() as i64, if bars == 1 { "" } else { "s" });
            }
        }
        if let Some(t) = at_s {
            if last.len_s > 0.0 && t >= last.len_s {
                let how = if last.what == "song" { "It went to the end instead." } else { "A loop wraps round, so it landed on the place given below." };
                text = format!("{name} is only {:.0} seconds long, so there is no second {:.0}. {how} {text}", last.len_s, t);
            }
        }
    }
    // One line for the Agents panel, in a person's words.
    let mut did: Vec<&str> = Vec::new();
    match what.as_deref() {
        Some("song") => did.push("switched the window to the whole song"),
        Some("loop") => did.push("switched the window back to the loop"),
        _ => {}
    }
    if bar.is_some() || at_s.is_some() {
        did.push("moved the playhead");
    }
    match play {
        Some(true) => did.push("pressed Play"),
        Some(false) => did.push("pressed Stop"),
        None => {}
    }
    if !did.is_empty() {
        let line = match did.len() {
            1 => did[0].to_string(),
            n => format!("{} and {}", did[..n - 1].join(", "), did[n - 1]),
        };
        ctx.session.log(&json!({"t": crate::session::now_ms() as u64, "by": who, "window": line}));
    }
    Ok(Out { text, data: Some(json!({"window": last})), ..Default::default() })
}

/// Switches used only to measure how much each part of the design helps:
/// `SJ_EXP=no_recipes` hides the recipes, `SJ_EXP=no_feedback` hides every
/// measurement and installs whatever compiles.
fn exp(name: &str) -> bool {
    std::env::var("SJ_EXP").is_ok_and(|v| v.split(',').any(|x| x == name))
}

fn search(a: &Value) -> Result<Out> {
    let q = s(a, "query").ok_or_else(|| anyhow!("give `query`"))?;
    let mut text = String::new();
    let rs = if exp("no_recipes") { Vec::new() } else { guide::search_recipes(&q) };
    if exp("no_recipes") {
    } else if rs.is_empty() {
        text.push_str(&format!("No recipe matches. All recipes: {}\n", guide::RECIPES.iter().map(|r| r.id).collect::<Vec<_>>().join(", ")));
    } else {
        text.push_str("Recipes (tested blocks; use with create_block {\"recipe\": id} or read with get_faust_doc and adapt):\n");
        for r in rs.iter().take(5) {
            let m = r.parsed();
            text.push_str(&format!("- {}: \"{}\", made for {}. {} How: {}\n", r.id, m.name, m.target, m.description, r.how()));
        }
    }
    let ds = faustdoc::search(&q, 12);
    if !ds.is_empty() {
        text.push_str("\nFaust library functions:\n");
        for d in ds {
            text.push_str(&format!("- {}: {}  Usage: {}\n", d.full_name(), d.summary(), d.usage()));
        }
    }
    Ok(Out::ok(text))
}

fn doc(a: &Value) -> Result<Out> {
    let n = s(a, "name").ok_or_else(|| anyhow!("give `name`"))?;
    if let Some(r) = guide::recipe(&n).filter(|_| !exp("no_recipes")) {
        return Ok(Out::ok(format!("Recipe {}\n\nProgram:\n```faust\n{}```\n\nManifest:\n```json\n{}```", r.id, r.code, r.manifest)));
    }
    match faustdoc::find(&n) {
        Some(d) => Ok(Out::ok(format!("{} (from {})\n\n{}\nDefinition:\n```faust\n{}```", d.full_name(), d.lib, d.text, d.code))),
        None => {
            let near: Vec<String> = faustdoc::search(&n, 6).iter().map(|d| d.full_name()).collect();
            Ok(Out::err(format!("Nothing named '{n}'.{}", if near.is_empty() { String::new() } else { format!(" Close: {}", near.join(", ")) })))
        }
    }
}

// ---------------------------------------------------------------- making blocks

fn hint(msg: &str) -> &'static str {
    if msg.contains("undefined symbol") {
        "That name does not exist in the libraries. search_library finds the right one."
    } else if msg.contains("number of outputs") || msg.contains("number of inputs") {
        "This is a wire count. Count the inputs and outputs on both sides of the `:` it names; `<:` and `:>` need matching multiples."
    } else if msg.contains("syntax error") {
        "Check for a missing semicolon, an unclosed bracket, or `-x` at the start of an expression (write `0 - x`)."
    } else if msg.contains("endless evaluation") || msg.contains("stack overflow") {
        "A definition refers to itself. Feedback must be written with `~`."
    } else {
        ""
    }
}

fn table(rep: &Report, m: &Manifest) -> String {
    let intent = m.intent.as_ref().map(|i| i.metric.clone());
    let mut cols: Vec<(&str, &str)> = vec![("punch_db", "punch"), ("crest_db", "crest"), ("sustain_ms", "sustain"), ("centroid_hz", "centre Hz"), ("band_low_db", "low"), ("band_presence_db", "presence"), ("band_air_db", "air"), ("width", "width")];
    cols.retain(|(k, _)| Some(k.to_string()) != intent);
    let mut out = format!("{:>7} {:>8}", "slider", "level");
    if let Some(i) = &intent {
        out.push_str(&format!(" {:>14}", format!("{i}*")));
    }
    for (_, h) in &cols {
        out.push_str(&format!(" {h:>9}"));
    }
    out.push_str(&format!(" {:>9} {:>6}\n", "max band", "cost"));
    for p in &rep.points {
        out.push_str(&format!("{:>7} {:>+8.1}", pct(p.slider), p.level_change_db));
        if intent.is_some() {
            out.push_str(&match p.intent_value {
                Some(v) => format!(" {v:>14.2}"),
                None => format!(" {:>14}", "-"),
            });
        }
        for (k, _) in &cols {
            let v = p.delta.get(*k).copied().unwrap_or(0.0);
            out.push_str(&if *k == "width" { format!(" {v:>+9.2}") } else if k.ends_with("_hz") || k.ends_with("_ms") { format!(" {v:>+9.0}") } else { format!(" {v:>+9.1}") });
        }
        out.push_str(&format!(" {:>9.1} {:>5.1}%\n", p.max_band_change_db, p.load * 100.0));
    }
    out.push_str("level: loudness change in dB before the host matches it. Other columns: change from the dry sound at matched loudness");
    if let Some(i) = &intent {
        out.push_str(&format!(", except {i}* which is the measured value (the intent)"));
    }
    out.push_str(". max band: largest change in any third-octave band, dB.\n");
    out
}

enum Place {
    New(Option<usize>),
    Existing(usize),
}

/// The signal a block at `index` of `target`'s chain receives.
fn input_at(ctx: &mut Ctx, st: &State, target: &str, index: usize) -> Result<(Stem, bool)> {
    let loops = ctx.loops(st)?;
    let mut setup = ctx.setup(st)?;
    let mut stereo_before = false;
    if let Some(v) = setup.chains.get_mut(target) {
        v.truncate(index);
        stereo_before = v.iter().any(|c| c.def.is_stereo());
    }
    let warm = setup.chains.values().any(|v| !v.is_empty());
    let tap = if target == "master" { None } else { Some(target) };
    let r = render(&loops, &setup, tap, if warm { 2 } else { 1 }, false)?;
    let mono = mono_target(target) && !stereo_before && render::sources::same_both_sides(&r.audio);
    Ok((r.audio, mono))
}

/// Something to check a block on when its sound does not play in the loop: the practice loop's own
/// part for that sound, or a short line on the built-in instrument for bass, lead and voice.
fn stand_in(target: &str) -> Result<Option<(Stem, bool)>> {
    let stem = match target {
        "bass" | "lead" | "voice" => {
            let (keys, dur): (&[u8], f64) = match target {
                "bass" => (&[40, 40, 43, 45, 40, 40, 47, 45], 0.5),
                "lead" => (&[64, 67, 69, 71, 69, 67, 64, 62], 0.5),
                _ => (&[60, 62, 64, 62, 60, 64, 67, 64], 1.0),
            };
            let player = inst::load(target)?;
            let n = keys.len() * 2;
            let notes: Vec<inst::Note> = (0..n).map(|i| inst::Note { start_s: i as f64 * dur, dur_s: dur * 0.9, key: keys[i % keys.len()], vel: 96 }).collect();
            let mut x = player.render(&notes, RATE, n as f64 * dur, 1);
            let g = pedal::db_to_lin(render::sources::default_gain_db(target));
            x.l.iter_mut().chain(x.r.iter_mut()).for_each(|v| *v *= g);
            x
        }
        _ => {
            let loops = crate::ctx::load_loops(&render::sources::LoopSpec::standard())?;
            render(&loops, &render::mix::Setup::default(), if target == "master" { None } else { Some(target) }, 1, false)?.audio
        }
    };
    if render::measure::db(render::measure::rms(&render::measure::mid(&stem))) < -75.0 {
        return Ok(None);
    }
    let mono = mono_target(target) && render::sources::same_both_sides(&stem);
    Ok(Some((stem, mono)))
}

#[allow(clippy::too_many_arguments)]
fn build(ctx: &mut Ctx, st: &State, mut manifest: Manifest, code: &str, version: u32, place: Place, who: &str, tool: &str) -> Result<Out> {
    let t0 = Instant::now();
    let id = manifest.id.clone();
    if id.is_empty() || slug(&id) != id {
        bail!("the id '{id}' must be lower case letters, digits and dashes, for example \"kick-punch\"");
    }
    // A track or bus of the song, or one of the band's chains.
    let song = song::store::load(&ctx.session.dir).ok().flatten();
    let in_chain = matches!(place, Place::Existing(_)) && st.find(&id).is_some();
    let spot = match &song {
        Some(sg) if !in_chain && (!sg.tracks.is_empty() || !sg.buses.is_empty()) => {
            let band = is_target(&manifest.target);
            let plays = band && crate::block_spot::band_plays(sg, &manifest.target);
            match crate::block_spot::find(sg, &manifest.target) {
                // A track named like a band lane ("Bass") wins when that lane plays nothing.
                Some(x) if !band || !plays => Some(x),
                _ if band && !plays && !sg.tracks.is_empty() && who != "human" => bail!("{}", crate::block_spot::silent_lane(sg, &manifest.target)),
                _ => None,
            }
        }
        _ => None,
    };
    if spot.is_none() && !is_target(&manifest.target) {
        let names: Vec<String> = song.as_ref().map(|sg| sg.tracks.iter().map(|t| t.name.clone()).chain(sg.buses.iter().map(|b| b.name.clone())).collect()).unwrap_or_default();
        if names.is_empty() {
            bail!("'{}' is not a target. Targets: {}", manifest.target, TARGETS.join(", "));
        }
        bail!("'{}' is not a track, a bus or a target. The song's tracks and buses: {}; or master", manifest.target, names.join(", "));
    }
    if let Some(sp) = &spot {
        manifest.target = sp.name.clone();
        if matches!(place, Place::New(_)) {
            if let Some(other) = song.as_ref().and_then(|sg| crate::block_spot::holding(sg, &id)) {
                bail!("a block with the id '{id}' is already on the {} '{}'. Use revise_block to change it, or choose another id", other.what(), other.name);
            }
            if guide::recipe(&id).is_some() {
                bail!("'{id}' is the name of a ready-made block; give this one its own id (for example \"{}-{id}\"), or put the recipe on the {} as it is with set_{} fx", slug(&sp.name), sp.what(), sp.what());
            }
        }
    }
    let log = |ctx: &Ctx, stage: &str, ok: bool, extra: Value| {
        ctx.session.log(&json!({"t": now_ms() as u64, "tool": tool, "by": who, "block": id, "version": version, "target": manifest.target, "stage": stage, "ok": ok, "ms": t0.elapsed().as_millis() as u64, "extra": extra, "code_bytes": code.len(),
            "recipe": guide::RECIPES.iter().find(|r| r.code.trim() == code.trim()).map(|r| r.id)}));
    };
    if let Some(i) = &manifest.intent {
        if !METRICS.iter().any(|(n, _)| *n == i.metric) {
            bail!("the intent metric '{}' does not exist. Measurements: {}", i.metric, METRICS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", "));
        }
    }
    let tmp = ctx.session.dir.join("tmp").join(format!("{id}-{}", now_ms()));
    let compiled = match pedal::faust::compile(code, "block", &tmp) {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&tmp);
            log(ctx, "compile", false, json!({"error": e.message}));
            let h = hint(&e.message);
            return Ok(Out::err(format!("The Faust program did not compile. Nothing was installed.\n\n{}\n{}{}", e.message.trim(), if h.is_empty() { "" } else { "\n" }, h)));
        }
    };
    let _ = std::fs::remove_dir_all(&tmp);
    let compile_ms = compiled.ms;
    let def = match BlockDef::from_parts(manifest.clone(), &compiled) {
        Ok(d) => d,
        Err(e) => {
            log(ctx, "load", false, json!({"error": format!("{e:#}")}));
            return Ok(Out::err(format!("The program compiled but could not be loaded: {e:#}")));
        }
    };
    let manifest_warns = match manifest.validate(def.info()) {
        Ok(w) => w,
        Err(problems) => {
            log(ctx, "manifest", false, json!({"problems": problems}));
            return Ok(Out::err(format!(
                "The manifest does not fit the program. Nothing was installed.\n{}\n\nThe program has {} input(s), {} output(s) and these controls: {}",
                problems.iter().map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n"),
                def.info().inputs,
                def.info().outputs,
                def.info().names().join(", ")
            )));
        }
    };
    let chain_len = st.chains.get(&manifest.target).map(|v| v.len()).unwrap_or(0);
    let index = match &place {
        Place::New(p) => p.map(|p| p.saturating_sub(1).min(chain_len)).unwrap_or(chain_len),
        Place::Existing(i) => *i,
    };
    let mut measured_in = String::new();
    let (mut input, mut mono) = match (&spot, &song) {
        (Some(sp), Some(sg)) => {
            let (x, sec) = crate::block_spot::audio(&ctx.session.dir, sg, sp, &id, st.loop_cfg.section.as_deref(), RATE, 12.0)?;
            measured_in = sec;
            (x, false)
        }
        _ => input_at(ctx, st, &manifest.target, index)?,
    };
    // A sound that does not play in this loop (a guitar amp wanted before any guitar is kept, for
    // live playing) is checked on a stand-in instead of being refused.
    let mut stood_in = false;
    if spot.is_none() && render::measure::db(render::measure::rms(&render::measure::mid(&input))) < -75.0 {
        if let Some((x, m)) = stand_in(&manifest.target)? {
            input = x;
            mono = m;
            stood_in = true;
        }
    }
    let rep = render::check::check_block_on(&def, &input, mono, RATE, spot.as_ref().map(|sp| render::check::OnTrack { name: &sp.name, group: sp.bus }))?;
    let mut warns = manifest_warns;
    warns.extend(rep.warns.iter().cloned());
    if stood_in {
        warns.push(format!("'{}' does not play in this loop, so the checks and the picture used a stand-in {}; measure again once it plays", manifest.target, manifest.target));
    }
    let blind = exp("no_feedback");
    let broken = rep.points.iter().any(|p| p.fault.is_some());
    // A ready-made block is a vetted design: when it is safe but does little on this particular
    // sound, it is installed with that said, not refused.
    let ready_made = guide::RECIPES.iter().any(|r| r.code.trim() == code.trim());
    let lenient = ready_made && !rep.passed && !broken && !rep.fails.is_empty() && rep.fails.len() == rep.soft.len();
    if lenient {
        for f in &rep.soft {
            warns.push(format!("on this sound it does little of what its name says: {f}"));
        }
    }
    if !rep.passed && blind && !broken {
        log(ctx, "check_hidden", false, json!({"fails": rep.fails, "warns": warns}));
    } else if !rep.passed && !lenient {
        log(ctx, "check", false, json!({"fails": rep.fails, "warns": warns}));
        let mut text = format!("The program compiled ({compile_ms} ms) but did not pass the checks. Nothing was installed.\n\nFailed:\n{}\n", rep.fails.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n"));
        if !warns.is_empty() {
            text.push_str(&format!("\nWarnings:\n{}\n", warns.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n")));
        }
        if !rep.points.is_empty() {
            text.push_str(&format!("\nMeasured on {}:\n{}", manifest.target, table(&rep, &manifest)));
        }
        return Ok(Out { text, is_error: true, data: Some(json!({"fails": rep.fails, "warns": warns})), ..Default::default() });
    }
    // Install.
    if manifest.match_loudness {
        manifest.comp_db = rep.comp_db.clone();
    }
    let dir = ctx.session.block_dir(&id, version);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("block.dsp"), code)?;
    std::fs::write(dir.join("block.wasm"), &compiled.wasm)?;
    std::fs::write(dir.join("block.json"), &compiled.json)?;
    std::fs::write(dir.join("manifest.json"), serde_json::to_string_pretty(&manifest)?)?;
    let def = BlockDef { manifest: manifest.clone(), module: def.module.clone() };
    ctx.put_def(&id, version, def.clone());
    let mv = serde_json::to_value(&manifest)?;
    let lo = if manifest.slider.bipolar { -1.0 } else { 0.0 };
    let mut start = mv["slider"]["default"].as_f64().unwrap_or(0.0) as f32;
    if start.abs() < 0.05 {
        start = 0.5;
    }
    let start = start.clamp(lo, 1.0);
    let name = manifest.name.clone();
    let target = manifest.target.clone();
    let slider_now = ctx.session.update(|s| {
        let e = s.blocks.entry(id.clone()).or_insert_with(BlockEntry::default);
        e.name = name.clone();
        e.target = target.clone();
        e.versions = e.versions.max(version);
        if let Some(sp) = &spot {
            // On a song's track or bus the block lives in its fx, not in a chain.
            return Ok(sp.fx.iter().find(|f| f.block == id).and_then(|f| f.slider).unwrap_or(start).clamp(lo, 1.0));
        }
        let chain = s.chains.entry(target.clone()).or_default();
        match &place {
            Place::New(_) => {
                let at = index.min(chain.len());
                chain.insert(at, Slot { block: id.clone(), version, accepted: None, slider: start, options: BTreeMap::new(), by: who.to_string() });
                Ok(start)
            }
            Place::Existing(_) => {
                let sl = chain.iter_mut().find(|x| x.block == id).ok_or_else(|| anyhow!("the block left its chain while it was being revised"))?;
                sl.version = version;
                sl.by = who.to_string();
                let keep: Vec<String> = mv["options"].as_array().map(|a| a.iter().filter_map(|o| o["id"].as_str().map(String::from)).collect()).unwrap_or_default();
                sl.options.retain(|k, _| keep.contains(k));
                sl.slider = sl.slider.clamp(lo, 1.0);
                Ok(sl.slider)
            }
        }
    })?;
    if let Some(sp) = &spot {
        if matches!(place, Place::New(_)) {
            let (tool, key) = if sp.bus { ("set_bus", "name") } else { ("set_track", "track") };
            let out = call(ctx, tool, &json!({key: sp.name, "fx": crate::block_spot::fx_with(sp, &id, slider_now)}), Some(who.to_string()));
            if out.is_error {
                bail!("the block passed its checks but could not go on the {} '{}': {}", sp.what(), sp.name, out.text);
            }
        }
    }
    log(ctx, "ok", true, json!({"warns": warns, "compile_ms": compile_ms as u64, "check_s": rep.seconds, "checks_passed": rep.passed, "fails": rep.fails}));
    if blind {
        return Ok(Out::ok(format!("Installed \"{name}\" ({id}, version {version}) on {target} as a draft with the slider at {}. It compiled and runs.", pct(slider_now))));
    }
    // The picture: the block's input against its output where the slider now sits.
    let show = if slider_now.abs() < 0.05 { 1.0 } else { slider_now };
    let loops = ctx.loops(st)?;
    let mut pictures = Vec::new();
    if let Ok(run) = run_block(&def, RATE, show, &BTreeMap::new(), &input, mono, 0, false, None, true) {
        let mut out = run.out;
        out.l.truncate(input.l.len());
        out.r.truncate(input.r.len());
        let cmp = compare(&input, &out, RATE);
        let png = render::picture::compare_png(&input, &cmp.matched, RATE, loops.bpm, &format!("{target}: {name} at {}", pct(show)), "before", "after");
        pictures.push((format!("{target} before and after {name} at {}, at matched loudness", pct(show)), png));
    }
    let verb = if matches!(place, Place::New(_)) { "Created" } else { "Revised" };
    let verdict = if lenient { "It is safe, but on this sound it does little of what its name says (see Warnings)." } else { "All checks passed." };
    let mut text = match &spot {
        Some(sp) => {
            let (tool, key) = if sp.bus { ("set_bus", "name") } else { ("set_track", "track") };
            format!(
                "{verb} \"{name}\" ({id}, version {version}) on the {} '{target}', {}, with the slider at {}; measured on its sound in '{measured_in}'. Compiled in {compile_ms} ms, checked in {:.1} s. {verdict}\n{}\n\n{}",
                sp.what(),
                if matches!(place, Place::New(_)) { format!("last in its blocks, as a song change the person keeps or drops (keep_draft)") } else { "where it was".to_string() },
                pct(slider_now),
                rep.seconds,
                format!("Move its slider with {tool} {{\"{key}\": \"{target}\", \"fx\": [... {{\"block\": \"{id}\", \"slider\": 0.7}}]}} (the whole list), or over time with a curve \"fx:{id}\" (set_curve, or curve() in a script). revise_block changes its program."),
                table(&rep, &manifest)
            )
        }
        None => format!(
            "{verb} \"{name}\" ({id}, version {version}) on {target}, place {} of its chain, as a draft with the slider at {}. Compiled in {compile_ms} ms, checked in {:.1} s. {verdict}\n\n{}",
            index + 1,
            pct(slider_now),
            rep.seconds,
            table(&rep, &manifest)
        ),
    };
    if let Some(i) = &manifest.intent {
        let vals: Vec<f32> = rep.points.iter().filter_map(|p| p.intent_value).collect();
        if let (Some(a), Some(b)) = (vals.first(), vals.last()) {
            text.push_str(&format!("Intent: {} goes {} with the slider, from {a:.2} to {b:.2}.\n", i.metric, if matches!(i.direction, Direction::Up) { "up" } else { "down" }));
        }
    }
    if !warns.is_empty() {
        text.push_str(&format!("\nWarnings:\n{}\n", warns.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n")));
    }
    if rep.latency_ms > 0.05 {
        text.push_str(&format!("Delay: {:.1} ms.\n", rep.latency_ms));
    }
    text.push_str("\nThe human hears it now and decides whether to keep it. Passing the checks means it is safe and points the right way, not that it sounds good.");
    Ok(Out { text, data: Some(json!({"block": id, "version": version, "target": target, "slider": slider_now, "warns": warns, "comp_db": manifest.comp_db})), pictures, is_error: false })
}

fn create(ctx: &mut Ctx, a: &Value, who: &str) -> Result<Out> {
    let mut mv = a.get("manifest").cloned().unwrap_or(json!({}));
    if !mv.is_object() {
        bail!("`manifest` must be an object");
    }
    let mut code = s(a, "code");
    if let Some(rid) = s(a, "recipe") {
        if exp("no_recipes") {
            bail!("recipes are not available in this session; write the program yourself");
        }
        let r = guide::recipe(&rid).ok_or_else(|| anyhow!("no recipe named '{rid}'. Recipes: {}", guide::RECIPES.iter().map(|r| r.id).collect::<Vec<_>>().join(", ")))?;
        let mut base: Value = serde_json::from_str(r.manifest)?;
        let had_id = mv.get("id").is_some();
        let renamed = mv.get("name").is_some() || mv.get("target").is_some();
        merge(&mut base, &mv);
        if !had_id && renamed {
            let n = base["name"].as_str().unwrap_or(&rid).to_string();
            let t = base["target"].as_str().unwrap_or("").to_string();
            let t = slug(&t);
            base["id"] = json!(if slug(&n).starts_with(&t) || t.is_empty() { slug(&n) } else { format!("{t}-{}", slug(&n)) });
        }
        mv = base;
        if code.is_none() {
            code = Some(r.code.to_string());
        }
    }
    for k in ["id", "name", "target", "description"] {
        if let Some(v) = s(a, k) {
            mv[k] = json!(v);
        }
    }
    let code = code.ok_or_else(|| anyhow!("give `code` (a Faust program) with a `manifest`, or name a `recipe`"))?;
    if mv.get("id").is_none() {
        if let Some(n) = mv.get("name").and_then(|v| v.as_str()) {
            mv["id"] = json!(slug(n));
        }
    }
    let manifest: Manifest = serde_json::from_value(mv).map_err(|e| anyhow!("the manifest does not fit the format: {e}. get_guide with topic \"Manifest\" shows a full example"))?;
    let st = ctx.session.load()?;
    if st.find(&manifest.id).is_some() {
        bail!("a block with the id '{}' is already in a chain. Use revise_block to change it, or choose another id", manifest.id);
    }
    let version = st.blocks.get(&manifest.id).map(|b| b.versions).unwrap_or(0) + 1;
    let position = a.get("position").and_then(|v| v.as_u64()).map(|p| p as usize);
    build(ctx, &st, manifest, &code, version, Place::New(position), who, "create_block")
}

fn revise(ctx: &mut Ctx, a: &Value, who: &str) -> Result<Out> {
    let id = s(a, "block").ok_or_else(|| anyhow!("give `block`"))?;
    let st = ctx.session.load()?;
    let (target, index, cur) = match st.find(&id) {
        Some((t, i)) => {
            let v = st.chains[&t][i].version;
            (t, i, v)
        }
        None => {
            // A block on one of the song's tracks or buses.
            let sg = song::store::load(&ctx.session.dir).ok().flatten();
            let sp = sg.as_ref().and_then(|sg| crate::block_spot::holding(sg, &id)).filter(|_| ctx.session.dir.join("blocks").join(&id).is_dir()).ok_or_else(|| missing(&id))?;
            let v = st.blocks.get(&id).map(|b| b.versions).filter(|v| *v > 0 && ctx.session.block_dir(&id, *v).is_dir()).ok_or_else(|| missing(&id))?;
            (sp.name, 0, v)
        }
    };
    let dir = ctx.session.block_dir(&id, cur);
    let code = match s(a, "code") {
        Some(c) => c,
        None => std::fs::read_to_string(dir.join("block.dsp"))?,
    };
    let mut mv: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("manifest.json"))?)?;
    if let Some(over) = a.get("manifest") {
        if over.get("target").and_then(|v| v.as_str()).is_some_and(|t| t != target) {
            bail!("a revision cannot change the target. Remove the block and create it on the other target");
        }
        if over.get("id").and_then(|v| v.as_str()).is_some_and(|i| i != id) {
            bail!("a revision cannot change the id");
        }
        merge(&mut mv, over);
    }
    if s(a, "code").is_none() && a.get("manifest").is_none() {
        bail!("give `code`, `manifest` or both");
    }
    mv["comp_db"] = json!([]);
    let manifest: Manifest = serde_json::from_value(mv).map_err(|e| anyhow!("the manifest does not fit the format: {e}"))?;
    let version = st.blocks.get(&id).map(|b| b.versions).unwrap_or(cur) + 1;
    build(ctx, &st, manifest, &code, version, Place::Existing(index), who, "revise_block")
}

// ---------------------------------------------------------------- measuring

fn render_target(ctx: &mut Ctx, st: &State, target: &str) -> Result<Rendered> {
    let loops = ctx.loops(st)?;
    let setup = ctx.setup(st)?;
    let master = target == "master";
    render(&loops, &setup, if master { None } else { Some(target) }, 2, master)
}

const SHOWN: [&str; 15] = ["lufs", "peak_db", "crest_db", "range_db", "centroid_hz", "tilt_db_oct", "bass_db", "band_sub_db", "band_low_db", "band_lowmid_db", "band_mid_db", "band_presence_db", "band_air_db", "punch_db", "sustain_ms"];

fn measure(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let st = ctx.session.load()?;
    let block = s(a, "block");
    let (mut before_st, mut after_st) = (st.clone(), st.clone());
    let (target, before_name, after_name);
    match &block {
        Some(id) => {
            let (t, i) = st.find(id).ok_or_else(|| anyhow!("no block '{id}' in any chain. get_state lists them"))?;
            let name = st.blocks.get(id).map(|b| b.name.clone()).unwrap_or_else(|| id.clone());
            let at = f(a, "slider").unwrap_or(st.chains[&t][i].slider).clamp(-1.0, 1.0);
            before_st.slot_mut(id).unwrap().slider = 0.0;
            after_st.slot_mut(id).unwrap().slider = at;
            target = s(a, "target").unwrap_or(t);
            before_name = format!("{name} off");
            after_name = format!("{name} at {}", pct(at));
        }
        None => {
            before_st.chains.clear();
            target = s(a, "target").unwrap_or_else(|| "master".to_string());
            before_name = "dry".to_string();
            after_name = "now".to_string();
        }
    }
    if !is_target(&target) {
        bail!("'{target}' is not a target. Targets: {}", TARGETS.join(", "));
    }
    let rb = render_target(ctx, &before_st, &target)?;
    let ra = render_target(ctx, &after_st, &target)?;
    let cmp = compare(&rb.audio, &ra.audio, RATE);
    let mut text = format!("{target}: {before_name} against {after_name}.\nLoudness change: {:+.1} dB (the comparison below is at matched loudness).\n\n{:>18} {:>10} {:>10} {:>9}\n", cmp.level_change_db, "", "before", "after", "change");
    for k in SHOWN {
        let (b, aft) = (cmp.before.get(k).copied().unwrap_or(0.0), cmp.after.get(k).copied().unwrap_or(0.0));
        if k == "lufs" {
            // Show the real loudness, not the matched one.
            text.push_str(&format!("{k:>18} {b:>10.1} {:>10.1} {:>+9.1}\n", b + cmp.level_change_db, cmp.level_change_db));
        } else if k.ends_with("_hz") || k.ends_with("_ms") {
            text.push_str(&format!("{k:>18} {b:>10.0} {aft:>10.0} {:>+9.0}\n", aft - b));
        } else {
            text.push_str(&format!("{k:>18} {b:>10.2} {aft:>10.2} {:>+9.2}\n", aft - b));
        }
    }
    let (wb, wa) = (cmp.before.get("width").copied().unwrap_or(0.0), cmp.after.get("width").copied().unwrap_or(0.0));
    text.push_str(&format!("{:>18} {wb:>10.2} {wa:>10.2} {:>+9.2}\n", "width", wa - wb));
    let mut thirds = cmp.thirds_delta.clone();
    thirds.sort_by(|x, y| y.1.abs().partial_cmp(&x.1.abs()).unwrap_or(std::cmp::Ordering::Equal));
    let top: Vec<String> = thirds.iter().take(5).filter(|(_, d)| d.abs() >= 0.5).map(|(hz, d)| format!("{d:+.1} dB at {}", if *hz >= 1000.0 { format!("{:.1} kHz", hz / 1000.0) } else { format!("{hz:.0} Hz") })).collect();
    text.push_str(&format!("\nLargest changes by frequency: {}\n", if top.is_empty() { "none above 0.5 dB".to_string() } else { top.join(", ") }));
    text.push_str(&format!("Difference signal: {:.0} dB relative to before (below -40 means almost no change).\n", cmp.residual_db));
    if target == "master" {
        text.push_str(&format!("Master limiter: touched {} samples before, {} after{}.\n", rb.limiter_hits, ra.limiter_hits, if ra.limiter_hits > 2000 { " (too hot: lower levels or the offending block)" } else { "" }));
    }
    for (t, b, fault) in &ra.faults {
        text.push_str(&format!("FAULT: block {b} on {t} was bypassed: {}.\n", fault.text()));
    }
    let total: f32 = ra.loads.iter().map(|l| l.2).sum();
    if !ra.loads.is_empty() {
        text.push_str(&format!("Cost of all blocks: {:.1}% of one core ({}).\n", total * 100.0, ra.loads.iter().map(|(_, b, m, _)| format!("{b} {:.1}%", m * 100.0)).collect::<Vec<_>>().join(", ")));
    }
    let mut pictures = Vec::new();
    if a.get("picture").and_then(|v| v.as_bool()).unwrap_or(true) {
        let loops = ctx.loops(&st)?;
        let png = render::picture::compare_png(&rb.audio, &cmp.matched, RATE, loops.bpm, &format!("{target}: {before_name} / {after_name}"), &before_name, &after_name);
        pictures.push((format!("{target}: {before_name} against {after_name}, at matched loudness"), png));
    }
    Ok(Out { text, data: Some(json!({"target": target, "level_change_db": cmp.level_change_db, "before": cmp.before, "after": cmp.after, "delta": cmp.delta})), pictures, is_error: false })
}

fn probe(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let id = s(a, "block").ok_or_else(|| anyhow!("give `block`"))?;
    let st = ctx.session.load()?;
    let (t, i) = st.find(&id).ok_or_else(|| anyhow!("no block '{id}' in any chain. get_state lists them"))?;
    let sl = &st.chains[&t][i];
    let at = f(a, "slider").unwrap_or(sl.slider).clamp(-1.0, 1.0);
    let def = ctx.def(&id, sl.version)?;
    let p = render::probe::probe(&def, RATE, at, &sl.options, false)?;
    let mut text = format!("{id} at {} on test signals.\n\nFrequency response (pink noise at -18 dB): ", pct(at));
    text.push_str(&p.response_db.iter().map(|(hz, d)| format!("{} {d:+.1}", if *hz >= 1000.0 { format!("{:.0}k", hz / 1000.0) } else { format!("{hz:.0}") })).collect::<Vec<_>>().join(", "));
    text.push_str(" dB.\nGain against input level (1 kHz bursts): ");
    text.push_str(&p.level_curve_db.iter().map(|(l, g)| format!("in {l:.0} dB: {g:+.1}")).collect::<Vec<_>>().join(", "));
    text.push_str(".\n  Equal gains mean no level-dependent behaviour; falling gain with rising level is compression or saturation.\nHarmonics added to clean tones: ");
    text.push_str(&p.tones.iter().map(|t| format!("{:.0} Hz at {:.0} dB: {:.0} dB (2nd {:.0}, 3rd {:.0})", t.hz, t.level_db, t.harmonics_db, t.second_db, t.third_db)).collect::<Vec<_>>().join("; "));
    text.push_str(&format!(".\n  Below -60 dB is clean. A strong 2nd reads as warm, a strong 3rd as hard.\nDelay: {:.1} ms. Rings for {:.0} ms after the input stops.\n", p.latency_ms, p.tail_ms));
    if let Some(fl) = &p.fault {
        text.push_str(&format!("FAULT: {fl}\n"));
    }
    Ok(Out { text, data: Some(serde_json::to_value(&p)?), ..Default::default() })
}

// ---------------------------------------------------------------- changing

fn need_block(a: &Value) -> Result<String> {
    s(a, "block").ok_or_else(|| anyhow!("give `block`"))
}

fn missing(id: &str) -> anyhow::Error {
    anyhow!("no block '{id}' in any chain. get_state lists them")
}

fn set_slider(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let id = need_block(a)?;
    let v = f(a, "value").ok_or_else(|| anyhow!("give `value` between -1 and 1"))?;
    let st = ctx.session.load()?;
    let (t, i) = st.find(&id).ok_or_else(|| missing(&id))?;
    let def = ctx.def(&id, st.chains[&t][i].version)?;
    let lo = if def.manifest.slider.bipolar { -1.0 } else { 0.0 };
    if !(-1.0..=1.0).contains(&v) {
        bail!("the slider runs from {lo} to 1 (not percent). You gave {v}");
    }
    let c = v.clamp(lo, 1.0);
    ctx.session.update(|s| {
        s.slot_mut(&id).ok_or_else(|| missing(&id))?.slider = c;
        Ok(())
    })?;
    Ok(Out::ok(format!("{} slider is at {}.{}", def.manifest.name, pct(c), if c != v { " This block has no negative half, so it was set to off." } else { "" })))
}

fn set_option(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let id = need_block(a)?;
    let opt = s(a, "option").ok_or_else(|| anyhow!("give `option`"))?;
    let st = ctx.session.load()?;
    let (t, i) = st.find(&id).ok_or_else(|| missing(&id))?;
    let def = ctx.def(&id, st.chains[&t][i].version)?;
    let mv = serde_json::to_value(&def.manifest)?;
    let opts = mv["options"].as_array().cloned().unwrap_or_default();
    // The option's id, its label or its Faust control name (or the start of it: "hp" for "hp_hz") all work.
    let eq = |o: &Value, k: &str| o[k].as_str().map(|x| x.eq_ignore_ascii_case(opt.trim())).unwrap_or(false);
    let by_prefix: Vec<&Value> = opts.iter().filter(|o| o["param"].as_str().map(|x| x.to_lowercase().starts_with(&opt.trim().to_lowercase())).unwrap_or(false)).collect();
    let o = opts
        .iter()
        .find(|o| eq(o, "id"))
        .or_else(|| opts.iter().find(|o| eq(o, "label")))
        .or_else(|| opts.iter().find(|o| eq(o, "param")))
        .or_else(|| if by_prefix.len() == 1 { Some(by_prefix[0]) } else { None })
        .ok_or_else(|| {
            anyhow!(
                "{} has no option '{opt}'. Options (id, label, Faust control): {}",
                def.manifest.name,
                opts.iter().map(|o| format!("{} ({}, {})", o["id"].as_str().unwrap_or(""), o["label"].as_str().unwrap_or(""), o["param"].as_str().unwrap_or(""))).collect::<Vec<_>>().join("; ")
            )
        })?;
    let opt = o["id"].as_str().unwrap_or(&opt).to_string();
    let choices: Vec<String> = o["choices"].as_array().map(|c| c.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let raw = a.get("value").ok_or_else(|| anyhow!("give `value`"))?;
    let (v, shown) = if choices.is_empty() {
        let x = raw.as_f64().ok_or_else(|| anyhow!("`value` must be a number"))? as f32;
        let (lo, hi) = (o["min"].as_f64().unwrap_or(0.0) as f32, o["max"].as_f64().unwrap_or(1.0) as f32);
        if x < lo.min(hi) || x > lo.max(hi) {
            bail!("{opt} runs from {lo} to {hi}. You gave {x}");
        }
        (x, format!("{x} {}", o["unit"].as_str().unwrap_or("")))
    } else {
        let idx = match raw {
            Value::String(name) => choices.iter().position(|c| c.eq_ignore_ascii_case(name)).ok_or_else(|| anyhow!("{opt} is one of: {}", choices.join(", ")))?,
            // A number picks by position (0, 1, ...); 1.0 counts as 1.
            other => other
                .as_f64()
                .filter(|n| n.fract() == 0.0 && *n >= 0.0 && (*n as usize) < choices.len())
                .ok_or_else(|| anyhow!("{opt} is one of: {} (or its number, 0 to {})", choices.join(", "), choices.len() - 1))? as usize,
        };
        (idx as f32, choices[idx].clone())
    };
    ctx.session.update(|s| {
        s.slot_mut(&id).ok_or_else(|| missing(&id))?.options.insert(opt.clone(), v);
        Ok(())
    })?;
    Ok(Out::ok(format!("{} {opt} is {}.", def.manifest.name, shown.trim())))
}

fn move_block(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let id = need_block(a)?;
    let pos = a.get("position").and_then(|v| v.as_u64()).ok_or_else(|| anyhow!("give `position` (1 is first)"))? as usize;
    let (t, at, n) = ctx.session.update(|s| {
        let (t, i) = s.find(&id).ok_or_else(|| missing(&id))?;
        let chain = s.chains.get_mut(&t).unwrap();
        let sl = chain.remove(i);
        let at = pos.saturating_sub(1).min(chain.len());
        chain.insert(at, sl);
        Ok((t, at, chain.len()))
    })?;
    Ok(Out::ok(format!("{id} is now at place {} of {n} on {t}.", at + 1)))
}

fn remove_block(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let id = need_block(a)?;
    let t = ctx.session.update(|s| {
        let (t, i) = s.find(&id).ok_or_else(|| missing(&id))?;
        s.chains.get_mut(&t).unwrap().remove(i);
        Ok(t)
    })?;
    Ok(Out::ok(format!("Removed {id} from {t}.")))
}

/// "30% left", "in the middle", "all the way right".
fn pan_words(p: f64) -> String {
    let side = if p < 0.0 { "left" } else { "right" };
    match (p.abs() * 100.0).round() as i64 {
        0 => "in the middle".into(),
        100 => format!("all the way {side}"),
        n => format!("{n}% {side}"),
    }
}

fn set_mix(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let target = s(a, "target");
    let mut said = Vec::new();
    ctx.session.update(|st| {
        if let Some(p) = f(a, "pan") {
            let t = target.clone().ok_or_else(|| anyhow!("give `target` with `pan`"))?;
            if t == "master" || (t != "drums" && render::sources::source_index(&t).is_none()) {
                bail!("pan belongs to a source ({}) or to 'drums' (the whole kit); the song's own tracks are panned with set_track", render::sources::SOURCES.join(", "));
            }
            if !(-1.0..=1.0).contains(&p) {
                bail!("pan runs from -1 (left) to 1 (right); 0 is the middle");
            }
            if p.abs() < 0.005 {
                st.pans.remove(&t);
            } else {
                st.pans.insert(t.clone(), p);
            }
            said.push(format!("{t} is panned {}", pan_words(p as f64)));
        }
        if let Some(db) = f(a, "level_db") {
            let t = target.clone().ok_or_else(|| anyhow!("give `target` with `level_db`"))?;
            if t == "drums" || t == "master" {
                if !(-24.0..=12.0).contains(&db) {
                    bail!("level_db for '{t}' runs from -24 to 12 (0 leaves it as it is)");
                }
                st.gains_db.insert(t.clone(), db);
                said.push(if t == "drums" { format!("the whole kit's level is {db:+.1} dB (after its blocks)") } else { format!("the whole mix's level is {db:+.1} dB (before the safety limiter)") });
            } else {
                if render::sources::source_index(&t).is_none() {
                    bail!("levels belong to sources ({}), to 'drums' (the whole kit) or to 'master' (the whole mix)", render::sources::SOURCES.join(", "));
                }
                if !(-60.0..=12.0).contains(&db) {
                    bail!("level_db runs from -60 to 12");
                }
                st.gains_db.insert(t.clone(), db);
                said.push(format!("{t} level is {db:+.1} dB"));
            }
        }
        if let Some(m) = a.get("mute").and_then(|v| v.as_bool()) {
            let t = target.clone().ok_or_else(|| anyhow!("give `target` with `mute`"))?;
            // "drums" mutes the whole kit: its six microphone groups.
            let group: Vec<String> = if t == "drums" {
                render::sources::DRUM_BUSES.iter().map(|b| b.to_string()).collect()
            } else if render::sources::source_index(&t).is_some() {
                vec![t.clone()]
            } else {
                bail!("only sources (or 'drums' for the whole kit) can be muted: {}", render::sources::SOURCES.join(", "));
            };
            for g in group {
                if m {
                    st.mute.insert(g);
                } else {
                    st.mute.remove(&g);
                }
            }
            said.push(format!("{t} is {}", if m { "muted" } else { "unmuted" }));
        }
        // One target, several (a list, or names joined by commas), or "" / [] to clear.
        let solo: Option<Vec<String>> = match a.get("solo") {
            Some(Value::String(t)) => Some(t.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()),
            Some(Value::Array(v)) => Some(v.iter().filter_map(|x| x.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()),
            _ => None,
        };
        if let Some(so) = solo {
            if so.is_empty() {
                st.solo = None;
                said.push("solo cleared".to_string());
            } else {
                if let Some(bad) = so.iter().find(|t| !is_target(t)) {
                    bail!("'{bad}' is not a target");
                }
                st.solo = Some(so.join(","));
                said.push(format!("{} {} soloed", so.join(" and "), if so.len() == 1 { "is" } else { "are" }));
            }
        }
        if said.is_empty() {
            bail!("give level_db, pan, mute or solo");
        }
        Ok(())
    })?;
    Ok(Out::ok(format!("{}.", said.join("; "))))
}

fn set_loop(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let mut st = ctx.session.load()?;
    st.loop_cfg.section = None;
    if let Some(p) = s(a, "guitar_wav") {
        st.loop_cfg.guitar_wav = if p.is_empty() { None } else { Some(p) };
    }
    if let Some(p) = s(a, "groove") {
        st.loop_cfg.groove = if p.is_empty() { None } else { Some(p) };
    }
    if let Some(n) = a.get("start_bar").and_then(|v| v.as_u64()) {
        st.loop_cfg.start_bar = n as u32;
    }
    if let Some(n) = a.get("bars").and_then(|v| v.as_u64()) {
        if !(1..=16).contains(&n) {
            bail!("bars runs from 1 to 16");
        }
        st.loop_cfg.bars = n as u32;
    }
    if let Some(b) = a.get("bpm").and_then(|v| v.as_f64()) {
        if b == 0.0 {
            st.loop_cfg.bpm = None;
        } else if (40.0..=240.0).contains(&b) {
            st.loop_cfg.bpm = Some((b * 10.0).round() / 10.0);
        } else {
            bail!("bpm runs from 40 to 240 (0 for the tempo the groove was recorded at)");
        }
    }
    let mut picked = String::new();
    if let Some(words) = s(a, "style") {
        if words.trim().is_empty() {
            st.loop_cfg.style = None;
            st.loop_cfg.groove = None;
            st.loop_cfg.start_bar = 0;
        } else {
            // A real groove in that style, as near the wanted tempo as the library has.
            let ix = song::perform::index()?;
            let tempo = st.loop_cfg.bpm.map(|b| format!(" {b:.0}")).unwrap_or_default();
            let (found, _) = band::follow::search_words(ix, &format!("{words} 4/4{tempo}"), 1);
            let Some(c) = found.first() else { bail!("no recorded groove fits '{words}'. Try a style such as rock, funk, jazz, latin, blues, soul, reggae, punk, pop, hiphop or country.") };
            let f = &ix.files[c.file];
            st.loop_cfg.groove = Some(band::dataset::default_groove_dir().join(&f.entry.midi).to_string_lossy().to_string());
            st.loop_cfg.start_bar = c.loop_start;
            st.loop_cfg.style = Some(words.trim().to_string());
            picked = format!(" Drummer: a {} groove recorded at {:.0} bpm.", f.entry.full_style, f.entry.bpm);
        }
    }
    // Build it first, so a bad file leaves the session as it was.
    let loops = ctx.loops(&st)?;
    let cfg = st.loop_cfg.clone();
    ctx.session.update(|s| {
        s.loop_cfg = cfg;
        Ok(())
    })?;
    Ok(Out::ok(format!("The practice loop now plays at {:.0} bpm.{picked} {}", loops.bpm, loops.about)))
}

fn accept(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let id = need_block(a)?;
    let v = ctx.session.update(|s| {
        let sl = s.slot_mut(&id).ok_or_else(|| missing(&id))?;
        sl.accepted = Some(sl.version);
        Ok(sl.version)
    })?;
    Ok(Out::ok(format!("{id} version {v} is accepted.")))
}

fn reject(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let id = need_block(a)?;
    let msg = ctx.session.update(|s| {
        let (t, i) = s.find(&id).ok_or_else(|| missing(&id))?;
        let chain = s.chains.get_mut(&t).unwrap();
        match chain[i].accepted {
            Some(v) if v != chain[i].version => {
                chain[i].version = v;
                Ok(format!("{id} is back at version {v}."))
            }
            Some(_) => bail!("{id} has no draft to reject. Use remove_block to take it out"),
            None => {
                chain.remove(i);
                Ok(format!("{id} was a new draft and is removed from {t}."))
            }
        }
    })?;
    Ok(Out::ok(msg))
}

fn export(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let st = ctx.session.load()?;
    let target = s(a, "target").unwrap_or_else(|| "master".to_string());
    if !is_target(&target) {
        bail!("'{target}' is not a target. Targets: {}", TARGETS.join(", "));
    }
    let (st, gone) = bypassed(&st, a)?;
    let r = render_target(ctx, &st, &target)?;
    let name = slug(&s(a, "name").unwrap_or_else(|| format!("{target}-{}", now_ms())));
    let path = match s(a, "path") {
        Some(p) => crate::song_tools::out_path(&ctx.session.dir, &p)?,
        None => ctx.session.renders_dir().join(format!("{name}.wav")),
    };
    render::sources::write_wav(&path, &r.audio, RATE)?;
    let off = if gone.is_empty() { String::new() } else { format!(" with {} off", gone.join(", ")) };
    Ok(Out {
        text: format!("Wrote one pass of {target}{off} ({:.1} s) to {}", r.audio.l.len() as f32 / RATE as f32, path.display()),
        data: Some(json!({"path": path, "target": target, "bypassed": gone, "seconds": r.audio.l.len() as f64 / RATE as f64})),
        ..Default::default()
    })
}
