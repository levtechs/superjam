//! Tools for free tracks (`docs/song-v2.md` section 5): tracks, clips, curves, buses, the project's kits and
//! samplers, whole changes from a script (`apply_song_change`, in `track_change.rs`), and reviewing and keeping parts
//! of a song draft. A change by anyone but the person makes a draft version, like every song tool.

use crate::ctx::Ctx;
use crate::tools::{Out, ToolDef};
use crate::track_check::{Checker, Kind, parse_text, sec_ids};
use crate::track_review;
use anyhow::{Result, anyhow, bail};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use song::tracks::{Bus, Clip, Curve, KitDef, Library, SamplerDef, Track, next_track_id};
use song::{Song, store};
use std::collections::BTreeSet;
use std::path::Path;

const NAMES: [&str; 17] = [
    "get_tracks", "add_track", "set_track", "remove_track", "set_clip", "remove_clip", "set_curve", "add_bus", "set_bus", "remove_bus", "add_kit", "add_sampler", "list_sounds", "list_blocks", "apply_song_change", "review_draft", "keep_draft",
];

pub fn has(name: &str) -> bool {
    NAMES.contains(&name)
}

fn schema(props: Value, required: &[&str]) -> Value {
    let mut p = props;
    p["as"] = json!({"type": "string", "description": "Your name, when several agents share the session."});
    json!({"type": "object", "properties": p, "required": required})
}

pub fn defs() -> Vec<ToolDef> {
    let track = json!({"type": "string", "description": "The track's name or id."});
    let sec = json!({"type": "string", "description": "The section's id."});
    let fx = json!({"type": "array", "description": "Blocks in playing order: [{\"block\": \"filter\", \"name\": \"f1\" (optional, how curves name it), \"slider\": 0.4, \"options\": {\"cutoff\": 800}, \"bypass\": false}]. Replaces the whole list.", "items": {"type": "object"}});
    let duck = json!({"description": "Duck under another track's notes: {\"by\": \"Kick\", \"depth\": 0.7 (0-1), \"release\": 0.5 (beats)}; null removes it.", "type": ["object", "null"]});
    let settings = json!({
        "sound": {"type": "string", "description": "What plays the notes: a built-in instrument, custom:<id>, kit:<id> or sampler:<id> (list_sounds). Empty for audio clips only."},
        "role": {"type": "string", "description": "drums, bass, guitar, keys, lead, voice or fx."},
        "out": {"type": "string", "description": "master (default) or a bus name."},
        "level_db": {"type": "number", "description": "-60 to +12."},
        "pan": {"type": "number", "description": "-1 (left) to 1 (right)."},
        "color": {"type": "string", "description": "#rrggbb."},
        "mics": {"type": "object", "description": "kit:naked-drums only: each microphone's level in dB, e.g. {\"snare\": -3, \"room\": -6} (kick, snare, hats, toms, overheads, room)."},
    });
    let mut set_props = settings.clone();
    set_props["track"] = track.clone();
    set_props["name"] = json!({"type": "string", "description": "A new name (renames it)."});
    set_props["mute"] = json!({"type": "boolean"});
    set_props["solo"] = json!({"type": "boolean"});
    set_props["sends"] = json!({"type": "object", "description": "Bus name -> send level in dB, e.g. {\"Reverb\": -18}. Replaces all sends."});
    set_props["fx"] = fx.clone();
    set_props["duck"] = duck.clone();
    set_props["index"] = json!({"type": "integer", "description": "Moves the track to this place in the list (0 is first)."});
    let mut add_props = settings;
    add_props["name"] = json!({"type": "string"});
    add_props["after"] = json!({"type": "string", "description": "Put it after this track (default: last)."});
    let bus_props = json!({
        "name": {"type": "string"},
        "fx": fx,
        "level_db": {"type": "number"},
        "pan": {"type": "number"},
        "out": {"type": "string", "description": "master (default) or another bus."},
        "mute": {"type": "boolean"},
        "duck": duck,
        "rename": {"type": "string", "description": "set_bus: a new name."},
    });
    vec![
        ToolDef {
            name: "get_tracks",
            description: "The free tracks and buses as JSON (no prose): {rev, sections [{id, bars, tempo, meter, chords}], order, tracks, buses, library {kits, samplers}}. Times are ticks (960 per quarter) from the section's start. Give `section` to see only that section's clips and curves. apply_song_change measures 'what would it undo' from the version you last read here.",
            schema: schema(json!({"section": sec}), &[]),
        },
        ToolDef {
            name: "apply_song_change",
            description: "Applies a whole change written by a script (the `superjam` Python package writes it; format in the guide topic Tracks): song facts, sections, library kits and samplers, buses and tracks with their clips and curves per section. Only what it names changes; a (track, section) under parts or curves becomes exactly the list given. Everything is checked before anything is written; one change is one draft version (`dry`: a test run that saves nothing). Answers per track and section, with warnings. What the person edited themselves stays theirs: the answer lists what it kept instead of your version (`over` replaces it, only when they ask).",
            schema: schema(json!({"change": {"type": "object", "description": "The change object."}, "file": {"type": "string", "description": "Or a path to a JSON file holding it."}, "over": {"type": "array", "items": {"type": "string"}, "description": "Paths the person edited that you replace anyway, because they asked you to (e.g. \"track:Kick/drop-1\", \"track:Kick.level_db\", \"section:a.chords\", or \"all\"). Every song tool takes it."}, "dry": {"type": "boolean", "description": "A test run: check everything and say what would change, but save nothing (`sj run --dry`)."}}), &[]),
        },
        ToolDef { name: "add_track", description: "Adds an empty free track. Fill it with set_clip, or many at once with apply_song_change.", schema: schema(add_props, &["name"]) },
        ToolDef { name: "set_track", description: "Changes a track's settings; only what you give changes.", schema: schema(set_props, &["track"]) },
        ToolDef { name: "remove_track", description: "Removes a track and everything on it.", schema: schema(json!({"track": track.clone()}), &["track"]) },
        ToolDef {
            name: "set_clip",
            description: "Puts or replaces one clip in a track's section. Notes: `text` like '1.1 C4 1/4 90, 1.3 E4 1/8' (bar.beat[.16th], bars and beats from 1, bar 0 is a pickup; for kits the row name: '1.1 kick 1/16 110') or `notes` as [[tick, length, key, velocity], ...]. Audio: kind 'audio' (or the fields inside `audio`) with file, at (ticks, or a place like '2.1'), src_start_s, len_s, gain_db, fade_in_s, fade_out_s, semitones, played_bpm, reverse, speed [from, to], loop_bars, made_by.",
            schema: schema(
                json!({"track": track.clone(), "section": sec.clone(), "clip": {"type": "string", "description": "The clip's id, e.g. main."}, "kind": {"type": "string", "description": "notes (default) or audio."}, "text": {"type": "string"}, "notes": {"type": "array"}, "sound": {"type": "string", "description": "Notes: play this clip with another sound than the track's."}, "gain_db": {"type": "number"}, "file": {"type": "string"}, "at": {"description": "Audio: where it starts, in ticks or as '2.1'."}, "audio": {"type": "object", "description": "Audio clip fields, as another way to give them."}}),
                &["track", "section", "clip"],
            ),
        },
        ToolDef { name: "remove_clip", description: "Removes one clip from a track's section.", schema: schema(json!({"track": track.clone(), "section": sec.clone(), "clip": {"type": "string"}}), &["track", "section", "clip"]) },
        ToolDef {
            name: "set_curve",
            description: "Moves one setting over a section: param level (dB up or down from the track's own level: 0 = as set, -3 = 3 dB quieter), pan, send:<bus> (dB), fx:<block> (its slider: 0-1, or -1 to 1 for a two-way block), fx:<block>.<option> or sound:<control> (sound:pitch, semitones -48 to 48, bends any synth). A section without a curve for a param plays the track's own setting. points: [[tick, value], [tick, value, \"step\"|\"lin\"|\"exp\"], ...]; [] removes the curve. lfos: wobbles in time with the song, [{\"from\": tick, \"to\": tick, \"every\": ticks a cycle (480 = 1/8), \"shape\": \"sine\"|\"tri\"|\"saw\"|\"ramp\"|\"square\", \"lo\", \"hi\", \"phase\": 0-1}]; inside one it wins over the points.",
            schema: schema(json!({"track": track, "bus": {"type": "string"}, "section": sec, "param": {"type": "string"}, "points": {"type": "array"}, "lfos": {"type": "array"}}), &["section", "param", "points"]),
        },
        ToolDef { name: "add_bus", description: "Adds a bus: a group tracks play into (out) or a return they send to (sends), with its own blocks.", schema: schema(bus_props.clone(), &["name"]) },
        ToolDef { name: "set_bus", description: "Changes a bus; only what you give changes. name \"master\" sets the master chain everything plays through: fx (blocks made from recipes, drafts the person keeps or not; ones an agent put on before and leaves out come off) and level_db (-24 to 12).", schema: schema(bus_props, &["name"]) },
        ToolDef { name: "remove_bus", description: "Removes a bus. Tracks that played into it play to master; sends to it go.", schema: schema(json!({"name": {"type": "string"}}), &["name"]) },
        ToolDef {
            name: "add_kit",
            description: "Adds or replaces a kit in the project's library: named rows, each one sound played as recorded. rows: {\"kick\": {\"file\": \"/path/to/kick.wav\", \"gain_db\": -2, \"alt\": [round robins], \"start_s\", \"len_s\", \"pan\", \"semitones\", \"choke\": \"hat\", \"vel_amount\"}}. Or folder: a folder of sounds (a downloaded kit), one row per file named from the file name (\"Kick 01.wav\" -> kick-01); rows given as well change those rows. Files go once into the shared sound library's store (FLAC; MP3, M4A, AIFF and CAF are converted) and the kit names them store:<hash>.flac; the project holds no copies. A track plays it as kit:<id>. Not a draft: using it is.",
            schema: schema(json!({"id": {"type": "string"}, "rows": {"type": "object"}, "folder": {"type": "string", "description": "A folder of sound files: one row per file."}}), &["id"]),
        },
        ToolDef {
            name: "add_sampler",
            description: "Adds or replaces a sampler: zones of keys, each a recording moved in pitch from its root. zones: [{\"file\", \"root\": 60, \"lo\", \"hi\", \"vel_lo\", \"vel_hi\", \"gain_db\", \"start_s\", \"len_s\"}]. Or sfz: an SFZ file (a downloaded instrument; its regions become zones), or folder: sound files named by their note (C4.wav, \"Piano A#3 v80.wav\" with v80 a velocity layer, 60.wav), each covering the keys halfway to its neighbours. Files go once into the shared sound library's store (store:<hash>.flac), not into the project. A track plays it as sampler:<id>.",
            schema: schema(json!({"id": {"type": "string"}, "zones": {"type": "array"}, "sfz": {"type": "string", "description": "Path of an .sfz file."}, "folder": {"type": "string", "description": "A folder of sounds named by note."}, "release_s": {"type": "number"}, "attack_s": {"type": "number"}, "oneshot": {"type": "boolean"}}), &["id"]),
        },
        ToolDef {
            name: "list_blocks",
            description: "Every block a track, bus or the master can use in fx: the built-in recipes and the project's own blocks, each with what its slider does and its options with their ranges. These names make the curve params: fx:<block> moves the slider (-1..1 or 0..1), fx:<block>.<option> moves an option within its range. `query` narrows by words.",
            schema: schema(json!({"query": {"type": "string", "description": "Only blocks whose name or description has these words."}}), &[]),
        },
        ToolDef { name: "list_sounds", description: "Every sound a track can play: built-in instruments, the project's own instruments (custom:<id>), built-in and project kits with their rows (kit:<id>), samplers (sampler:<id>).", schema: schema(json!({}), &[]) },
        ToolDef {
            name: "review_draft",
            description: "The song draft against the person's kept song as a tree, one line per part: song, section:<id>, track:<Name>, track:<Name>/<section>, track:<Name>/<section>/<clip>, bus:<Name>. Parts marked 'undoes' would undo the person's own edits.",
            schema: schema(json!({}), &[]),
        },
        ToolDef {
            name: "keep_draft",
            description: "Keeps the chosen parts of the song draft (paths from review_draft; a part brings everything under it) and drops the rest; no paths keeps it all. Only when the person says so.",
            schema: schema(json!({"paths": {"type": "array", "items": {"type": "string"}}}), &[]),
        },
    ]
}

/// A track tool run for `who`; changes by anyone but "human" leave a draft.
pub fn call_by(ctx: &mut Ctx, name: &str, a: &Value, who: &str) -> Result<Out> {
    match name {
        "get_tracks" => return get_tracks(ctx, a, who),
        "list_sounds" => return list_sounds(ctx),
        "list_blocks" => return list_blocks(ctx, a),
        "review_draft" => return review(ctx),
        "keep_draft" => return keep_draft(ctx, a, who),
        "add_kit" => return add_kit(ctx, a),
        "add_sampler" => return add_sampler(ctx, a),
        "set_bus" if [s(a, "name"), s(a, "bus")].iter().flatten().any(|n| n.eq_ignore_ascii_case("master")) => {
            let lines = crate::master::apply(ctx, a, who)?;
            return Ok(Out { text: lines.join("\n"), data: Some(json!({"master": crate::master::current(ctx), "done": lines})), ..Default::default() });
        }
        _ => {}
    }
    let dir = ctx.session.dir.clone();
    let before = store::load(&dir).ok().flatten().map(|s| s.rev).unwrap_or(0);
    let mut out = match name {
        "apply_song_change" => crate::track_change::apply(ctx, a, who)?,
        _ => edit(ctx, name, a)?,
    };
    let after = store::load(&dir).ok().flatten().map(|s| s.rev).unwrap_or(0);
    if after != before {
        song::draft::after_change(&dir, before, after, who)?;
        if who != "human" {
            reads_set(&dir, who, after);
        }
        if let Some((d, _)) = song::draft::pending(&dir)? {
            if !out.text.contains("Song draft pending") {
                out.text.push_str(&format!("\n{}", song::draft::line(&d)));
            }
        }
    }
    Ok(out)
}

// ---- helpers ----

pub fn val<T: Serialize>(x: &T) -> Value {
    serde_json::to_value(x).unwrap_or(Value::Null)
}

fn s(a: &Value, k: &str) -> Option<String> {
    a.get(k).and_then(|v| v.as_str()).map(|x| x.trim().to_string())
}

fn need_s(a: &Value, k: &str) -> Result<String> {
    s(a, k).filter(|x| !x.is_empty()).ok_or_else(|| anyhow!("give `{k}`"))
}

/// `base` with the keys of `a` named in `keys` laid over it (null only clears `duck`).
fn overlay<T: Serialize + DeserializeOwned>(base: &T, a: &Value, keys: &[&str], what: &str) -> Result<T> {
    let mut v = val(base);
    for k in keys {
        if let Some(x) = a.get(*k) {
            if x.is_null() && *k != "duck" {
                continue;
            }
            v[*k] = x.clone();
        }
    }
    serde_json::from_value(v).map_err(|e| anyhow!("{what}: {e}"))
}

pub fn blank_song() -> Song {
    Song { title: "Untitled".into(), key: "E".into(), key_set: false, style: "rock".into(), seed: 1, sections: vec![], order: vec![], ending: "ring".into(), rev: 0, parent: 0, note: String::new(), dir: None, tracks: vec![], buses: vec![], lane_names: Default::default(), format: song::model::FORMAT }
}

pub fn track_idx(song: &Song, key: &str) -> Result<usize> {
    song.tracks.iter().position(|t| t.name == key).or_else(|| song.tracks.iter().position(|t| t.id == key)).or_else(|| song.tracks.iter().position(|t| t.name.eq_ignore_ascii_case(key))).ok_or_else(|| {
        anyhow!("no track '{key}'. Tracks: {}", if song.tracks.is_empty() { "none yet (add_track makes one)".into() } else { song.tracks.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ") })
    })
}

fn bus_idx(song: &Song, key: &str) -> Result<usize> {
    song.buses.iter().position(|b| b.name == key).or_else(|| song.buses.iter().position(|b| b.name.eq_ignore_ascii_case(key))).ok_or_else(|| {
        anyhow!("no bus '{key}'. Buses: {}", if song.buses.is_empty() { "none yet (add_bus makes one)".into() } else { song.buses.iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(", ") })
    })
}

/// Which tracks and buses to check after a change: those that differ, and all tracks when a bus changed.
pub fn touched(old: &Song, new: &Song) -> BTreeSet<String> {
    let mut t = BTreeSet::new();
    let buses_changed = old.buses != new.buses;
    for x in &new.tracks {
        if buses_changed || old.tracks.iter().find(|o| o.id == x.id) != Some(x) {
            t.insert(x.name.clone());
        }
    }
    // A removed or renamed track may be what another ducks under.
    if new.tracks.iter().any(|x| x.duck.is_some()) && old.tracks.len() + new.tracks.len() > 0 {
        for x in &new.tracks {
            if x.duck.is_some() {
                t.insert(x.name.clone());
            }
        }
    }
    for b in &new.buses {
        if old.buses.iter().find(|o| o.name == b.name) != Some(b) || b.duck.is_some() {
            t.insert(b.name.clone());
        }
    }
    t
}

/// Who read which version last with get_tracks (`reads.json`): the base of their next change.
fn reads_path(dir: &Path) -> std::path::PathBuf {
    dir.join("track-reads.json")
}

pub fn reads_get(dir: &Path, who: &str) -> Option<u64> {
    let v: Value = serde_json::from_slice(&std::fs::read(reads_path(dir)).ok()?).ok()?;
    v.get(who)?.as_u64()
}

fn reads_set(dir: &Path, who: &str, rev: u64) {
    let mut v: Value = std::fs::read(reads_path(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
    v[who] = json!(rev);
    let _ = std::fs::write(reads_path(dir), v.to_string());
}

/// The paths a draft's last change would undo of the person's edits (`draft-undoes.json`, for the review).
pub fn undoes_set(dir: &Path, rev: u64, paths: &[String]) {
    let _ = std::fs::write(dir.join("draft-undoes.json"), json!({"rev": rev, "paths": paths}).to_string());
}

fn undoes_get(dir: &Path, rev: u64) -> Vec<String> {
    let Some(v) = std::fs::read(dir.join("draft-undoes.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return vec![] };
    if v["rev"].as_u64() != Some(rev) {
        return vec![];
    }
    v["paths"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// Checks and saves a changed song as one version; answers with what changed per track and section.
pub fn save_change(ctx: &Ctx, old: &Song, song: Song, chk: &mut Checker, note: &str, text: String) -> Result<Out> {
    let mut song = song;
    let pins = crate::library_tools::pin(Some(old), &mut song);
    let t = touched(old, &song);
    chk.check_song(&song, Some(&t))?;
    song.check()?;
    let saved = store::save(&ctx.session.dir, song, note)?;
    crate::library_tools::mark(&ctx.session.dir, &saved);
    let lines = track_review::summary(old, &saved);
    let mut text = text;
    for p in &pins {
        text.push_str(&format!("\n{p}"));
    }
    if !lines.is_empty() && lines.len() <= 12 {
        text.push_str(&format!("\n{}", lines.join("\n")));
    } else if !lines.is_empty() {
        text.push_str(&format!("\n{}\n... and {} more", lines[..12].join("\n"), lines.len() - 12));
    }
    if !chk.warnings.is_empty() {
        text.push_str(&format!("\nWarnings:\n{}", chk.warnings.join("\n")));
    }
    Ok(Out { text, data: Some(json!({"rev": saved.rev, "changes": lines, "warnings": chk.warnings})), ..Default::default() })
}

fn need_song(ctx: &Ctx) -> Result<Song> {
    store::load(&ctx.session.dir)?.ok_or_else(|| anyhow!("there is no song yet. Start with set_song and set_section, or send a whole song with apply_song_change"))
}

// ---- the small tools ----

fn edit(ctx: &Ctx, name: &str, a: &Value) -> Result<Out> {
    let old = need_song(ctx)?;
    let mut song = old.clone();
    let mut chk = Checker::new(ctx, Library::load(&ctx.session.dir));
    let mut converted: Vec<String> = vec![];
    let (note, text) = match name {
        "add_track" => {
            let n = need_s(a, "name")?;
            if song.tracks.iter().any(|t| t.name == n) {
                bail!("there is already a track called {n}; set_track changes it");
            }
            let mut t: Track = overlay(&Track { id: next_track_id(&song.tracks), name: n.clone(), out: "master".into(), ..Default::default() }, a, &["sound", "role", "out", "level_db", "pan", "color"], &format!("track {n}"))?;
            t.name = n.clone();
            let at = match s(a, "after") {
                Some(x) if !x.is_empty() => track_idx(&song, &x)? + 1,
                _ => song.tracks.len(),
            };
            let what = if t.sound.is_empty() { String::new() } else { format!(", playing {}", t.sound) };
            song.tracks.insert(at, t);
            (format!("added track {n}"), format!("Added track {n}{what}."))
        }
        "set_track" => {
            let i = track_idx(&song, &need_s(a, "track")?)?;
            let old_name = song.tracks[i].name.clone();
            let mut t: Track = overlay(&song.tracks[i], a, &["name", "sound", "role", "out", "level_db", "pan", "mute", "solo", "sends", "fx", "duck", "color", "mics"], &format!("track {old_name}"))?;
            t.id = song.tracks[i].id.clone();
            if t.name != old_name {
                if song.tracks.iter().any(|x| x.name == t.name) {
                    bail!("there is already a track called {}", t.name);
                }
                for x in song.tracks.iter_mut().chain(std::iter::empty()) {
                    if let Some(d) = x.duck.as_mut().filter(|d| d.by == old_name) {
                        d.by = t.name.clone();
                    }
                }
                for b in song.buses.iter_mut() {
                    if let Some(d) = b.duck.as_mut().filter(|d| d.by == old_name) {
                        d.by = t.name.clone();
                    }
                }
            }
            let name = t.name.clone();
            song.tracks[i] = t;
            if let Some(to) = a.get("index").and_then(|v| v.as_u64()) {
                let t = song.tracks.remove(i);
                let to = (to as usize).min(song.tracks.len());
                song.tracks.insert(to, t);
            }
            (format!("changed track {name}"), format!("Changed track {name}."))
        }
        "remove_track" => {
            let i = track_idx(&song, &s(a, "track").or_else(|| s(a, "name")).ok_or_else(|| anyhow!("give `track`, the name of the track to remove"))?)?;
            let t = song.tracks.remove(i);
            let mut freed = vec![];
            for x in song.tracks.iter_mut() {
                if x.duck.as_ref().is_some_and(|d| d.by == t.name || d.by == t.id) {
                    x.duck = None;
                    freed.push(x.name.clone());
                }
            }
            for b in song.buses.iter_mut() {
                if b.duck.as_ref().is_some_and(|d| d.by == t.name || d.by == t.id) {
                    b.duck = None;
                    freed.push(b.name.clone());
                }
            }
            (format!("removed track {}", t.name), format!("Removed track {}.{}", t.name, if freed.is_empty() { String::new() } else { format!(" {} no longer duck under it.", freed.join(", ")) }))
        }
        "set_clip" => {
            let i = track_idx(&song, &need_s(a, "track")?)?;
            let sid = need_s(a, "section")?;
            let sec = song.section(&sid).ok_or_else(|| anyhow!("no section '{sid}'. Sections: {}", sec_ids(&song)))?.clone();
            let id = need_s(a, "clip")?;
            let audio = a.get("audio").filter(|x| x.is_object());
            let kind = if audio.is_some() { "audio".to_string() } else { s(a, "kind").unwrap_or_else(|| "notes".into()) };
            let mut v = json!({"kind": kind, "id": id});
            let skip = ["track", "section", "clip", "kind", "text", "as", "audio"];
            for (k, x) in a.as_object().into_iter().flatten().chain(audio.and_then(|x| x.as_object()).into_iter().flatten()) {
                if !skip.contains(&k.as_str()) && !x.is_null() {
                    v[k] = x.clone();
                }
            }
            // `at` may come as a place in the section ("2.1", "3.2.3") instead of ticks.
            if let Some(pos) = v.get("at").and_then(|x| x.as_str()).map(String::from) {
                let n = parse_text(&format!("{pos} C4"), &sec, false).map_err(|e| anyhow!("track {}, section {sid}, clip {id}: at '{pos}': {e}", song.tracks[i].name))?;
                v["at"] = json!(n[0].at);
            }
            if kind == "notes" {
                if let Some(t) = s(a, "text") {
                    let sound = s(a, "sound").filter(|x| !x.is_empty()).unwrap_or_else(|| song.tracks[i].sound.clone());
                    let kit = matches!(chk.kind(&sound), Ok(Kind::Kit(_)));
                    v["notes"] = val(&parse_text(&t, &sec, kit).map_err(|e| anyhow!("track {}, section {sid}, clip {id}: {e}", song.tracks[i].name))?);
                } else if v.get("notes").is_none() {
                    bail!("give the notes as `text` ('1.1 C4 1/4 90, ...') or `notes` ([[tick, length, key, velocity], ...])");
                }
            } else if kind != "audio" {
                bail!("kind is notes or audio");
            }
            let mut clip: Clip = serde_json::from_value(v).map_err(|e| anyhow!("track {}, section {sid}, clip {id}: {e}", song.tracks[i].name))?;
            let mut conv = crate::convert::Conv::new(&ctx.session.dir);
            conv.clip(&mut clip).map_err(|e| anyhow!("track {}, section {sid}, {e}", song.tracks[i].name))?;
            converted = conv.lines();
            let t = &mut song.tracks[i];
            let list = t.parts.entry(sid.clone()).or_default();
            let replaced = match list.iter().position(|c| c.id() == id) {
                Some(j) => {
                    list[j] = clip;
                    true
                }
                None => {
                    list.push(clip);
                    false
                }
            };
            (format!("{} clip {id} in {} {sid}", if replaced { "replaced" } else { "added" }, t.name), format!("{} clip {id} in {} {sid}.", if replaced { "Replaced" } else { "Added" }, t.name))
        }
        "remove_clip" => {
            let i = track_idx(&song, &need_s(a, "track")?)?;
            let sid = need_s(a, "section")?;
            let id = need_s(a, "clip")?;
            let t = &mut song.tracks[i];
            let list = t.parts.get_mut(&sid).ok_or_else(|| anyhow!("track {} has nothing in {sid}", t.name))?;
            let j = list.iter().position(|c| c.id() == id).ok_or_else(|| anyhow!("track {} has no clip '{id}' in {sid}. Clips: {}", t.name, list.iter().map(|c| c.id()).collect::<Vec<_>>().join(", ")))?;
            list.remove(j);
            if list.is_empty() {
                t.parts.remove(&sid);
            }
            (format!("removed clip {id} from {} {sid}", t.name), format!("Removed clip {id} from {} {sid}.", t.name))
        }
        "set_curve" => {
            let sid = need_s(a, "section")?;
            if song.section(&sid).is_none() {
                bail!("no section '{sid}'. Sections: {}", sec_ids(&song));
            }
            let param = need_s(a, "param")?;
            let points = a.get("points").cloned().unwrap_or(json!([]));
            let lfos = a.get("lfos").cloned().unwrap_or(json!([]));
            let curve: Curve = serde_json::from_value(json!({"param": param, "points": points, "lfos": lfos})).map_err(|e| anyhow!("curve {param}: {e}"))?;
            let (owner, curves) = match (s(a, "track").filter(|x| !x.is_empty()), s(a, "bus").filter(|x| !x.is_empty())) {
                (Some(t), _) => {
                    let i = track_idx(&song, &t)?;
                    (song.tracks[i].name.clone(), &mut song.tracks[i].curves)
                }
                (None, Some(b)) => {
                    let i = bus_idx(&song, &b)?;
                    (format!("bus {}", song.buses[i].name), &mut song.buses[i].curves)
                }
                _ => bail!("give `track` or `bus`"),
            };
            let list = curves.entry(sid.clone()).or_default();
            list.retain(|c| c.param != param);
            let gone = curve.points.is_empty() && curve.lfos.is_empty();
            if !gone {
                list.push(curve);
            }
            if list.is_empty() {
                curves.remove(&sid);
            }
            let w = if gone { format!("removed curve {param} from {owner} {sid}") } else { format!("set curve {param} on {owner} {sid}") };
            (w.clone(), format!("{}{}.", w[..1].to_uppercase(), &w[1..]))
        }
        "add_bus" => {
            let n = need_s(a, "name")?;
            if song.buses.iter().any(|b| b.name == n) {
                bail!("there is already a bus called {n}; set_bus changes it");
            }
            let b: Bus = overlay(&Bus { name: n.clone(), out: "master".into(), ..Default::default() }, a, &["fx", "level_db", "pan", "out", "mute", "duck"], &format!("bus {n}"))?;
            song.buses.push(b);
            (format!("added bus {n}"), format!("Added bus {n}."))
        }
        "set_bus" => {
            let i = bus_idx(&song, &need_s(a, "name")?)?;
            let old_name = song.buses[i].name.clone();
            let mut b: Bus = overlay(&song.buses[i], a, &["fx", "level_db", "pan", "out", "mute", "duck"], &format!("bus {old_name}"))?;
            if let Some(r) = s(a, "rename").filter(|r| !r.is_empty() && *r != old_name) {
                if song.buses.iter().any(|x| x.name == r) {
                    bail!("there is already a bus called {r}");
                }
                b.name = r.clone();
                rename_bus(&mut song, &old_name, &r);
            }
            let name = b.name.clone();
            song.buses[i] = b;
            (format!("changed bus {name}"), format!("Changed bus {name}."))
        }
        "remove_bus" => {
            let i = bus_idx(&song, &need_s(a, "name")?)?;
            let b = song.buses.remove(i);
            let moved = unhook_bus(&mut song, &b.name);
            (format!("removed bus {}", b.name), format!("Removed bus {}.{}", b.name, if moved.is_empty() { String::new() } else { format!(" {} now play to master.", moved.join(", ")) }))
        }
        _ => bail!("unknown track tool {name}"),
    };
    let text = format!("{text}{}", conv_note(&converted));
    save_change(ctx, &old, song, &mut chk, &note, text)
}

pub fn rename_bus(song: &mut Song, old: &str, new: &str) {
    for t in song.tracks.iter_mut() {
        if t.out == old {
            t.out = new.into();
        }
        if let Some(v) = t.sends.remove(old) {
            t.sends.insert(new.into(), v);
        }
        for cs in t.curves.values_mut() {
            for c in cs.iter_mut() {
                if c.param == format!("send:{old}") {
                    c.param = format!("send:{new}");
                }
            }
        }
    }
    for b in song.buses.iter_mut() {
        if b.out == old {
            b.out = new.into();
        }
    }
}

/// Points everything that used a removed bus elsewhere; returns the names that now play to master.
pub fn unhook_bus(song: &mut Song, name: &str) -> Vec<String> {
    let mut moved = vec![];
    for t in song.tracks.iter_mut() {
        if t.out == name {
            t.out = "master".into();
            moved.push(t.name.clone());
        }
        t.sends.remove(name);
        for cs in t.curves.values_mut() {
            cs.retain(|c| c.param != format!("send:{name}"));
        }
        t.curves.retain(|_, v| !v.is_empty());
    }
    for b in song.buses.iter_mut() {
        if b.out == name {
            b.out = "master".into();
            moved.push(b.name.clone());
        }
    }
    moved
}

/// "Also: converted x.mp3 to FLAC." for an answer, or nothing.
fn conv_note(done: &[String]) -> String {
    if done.is_empty() { String::new() } else { format!(" Also: {}.", done.join("; ")) }
}

fn add_kit(ctx: &Ctx, a: &Value) -> Result<Out> {
    let id = need_s(a, "id")?;
    let mut k: KitDef = match s(a, "folder") {
        Some(f) => {
            let mut k = crate::convert::kit_from_folder(&id, &song::tracks::resolve_file(Some(&ctx.session.dir), &f))?;
            // Rows given too change the ones the folder made (gain, choke, ...) or add more.
            if let Some(rows) = a.get("rows").and_then(|r| r.as_object()) {
                let extra: KitDef = serde_json::from_value(json!({"id": id, "rows": rows})).map_err(|e| anyhow!("kit {id}: {e}"))?;
                k.rows.extend(extra.rows);
            }
            k
        }
        None => serde_json::from_value(json!({"id": id, "rows": a.get("rows").cloned().unwrap_or(json!({}))})).map_err(|e| anyhow!("kit {id}: {e}"))?,
    };
    let mut conv = crate::convert::Conv::new(&ctx.session.dir);
    conv.kit(&mut k)?;
    let mut lib = Library::load(&ctx.session.dir);
    let chk = Checker::new(ctx, lib.clone());
    if chk.builtin().iter().any(|b| b.id == id) {
        bail!("{id} is a built-in kit; give yours another id");
    }
    chk.check_kit(&k)?;
    let rows = k.rows.keys().cloned().collect::<Vec<_>>().join(", ");
    let had = lib.kits.insert(id.clone(), k).is_some();
    lib.save(&ctx.session.dir)?;
    Ok(Out { text: format!("{} kit {id} (rows {rows}). Tracks play it as kit:{id}.{}", if had { "Replaced" } else { "Added" }, conv_note(&conv.lines())), data: Some(json!({"id": id, "rows": rows, "converted": conv.done})), ..Default::default() })
}

fn add_sampler(ctx: &Ctx, a: &Value) -> Result<Out> {
    let id = need_s(a, "id")?;
    let mut left: Vec<String> = vec![];
    let from = |ctx: &Ctx, k: &str| s(a, k).map(|f| song::tracks::resolve_file(Some(&ctx.session.dir), &f));
    let mut sm: SamplerDef = if let Some(p) = from(ctx, "sfz") {
        let (sm, l) = crate::convert::sampler_from_sfz(&id, &p)?;
        left = l;
        sm
    } else if let Some(p) = from(ctx, "folder") {
        crate::convert::sampler_from_folder(&id, &p)?
    } else {
        let mut v = a.clone();
        if let Some(o) = v.as_object_mut() {
            o.remove("as");
        }
        serde_json::from_value(v).map_err(|e| anyhow!("sampler {id}: {e}"))?
    };
    if a.get("sfz").is_some() || a.get("folder").is_some() {
        for (k, slot) in [("release_s", &mut sm.release_s), ("attack_s", &mut sm.attack_s)] {
            if let Some(x) = a.get(k).and_then(|x| x.as_f64()) {
                *slot = x as f32;
            }
        }
        if let Some(x) = a.get("oneshot").and_then(|x| x.as_bool()) {
            sm.oneshot = x;
        }
    }
    let mut conv = crate::convert::Conv::new(&ctx.session.dir);
    conv.sampler(&mut sm)?;
    let mut lib = Library::load(&ctx.session.dir);
    Checker::new(ctx, lib.clone()).check_sampler(&sm)?;
    let n = sm.zones.len();
    let (lo, hi) = (sm.zones.iter().map(|z| z.root).min().unwrap_or(60), sm.zones.iter().map(|z| z.root).max().unwrap_or(60));
    let had = lib.samplers.insert(id.clone(), sm).is_some();
    lib.save(&ctx.session.dir)?;
    let left_txt = if left.is_empty() { String::new() } else { format!(" Not used: {}.", left.join(", ")) };
    let conv_txt = if conv.done.len() > 3 {
        let mut l = vec![format!("converted {} files", conv.done.len())];
        l.extend(conv.lines().into_iter().filter(|x| x.starts_with("copied")));
        conv_note(&l)
    } else {
        conv_note(&conv.lines())
    };
    Ok(Out {
        text: format!("{} sampler {id} ({n} zones, recorded from {} to {}). Tracks play it as sampler:{id}.{left_txt}{conv_txt}", if had { "Replaced" } else { "Added" }, song::theory::key_name(lo), song::theory::key_name(hi)),
        data: Some(json!({"id": id, "zones": n, "not_used": left, "converted": conv.done})),
        ..Default::default()
    })
}

/// One line for get_state about the song's free tracks and buses (None when it has none).
pub fn state_line(song: &Song) -> Option<String> {
    if song.tracks.is_empty() && song.buses.is_empty() {
        return None;
    }
    let names: Vec<String> = song.tracks.iter().take(12).map(|t| if t.sound.is_empty() { t.name.clone() } else { format!("{} ({})", t.name, t.sound) }).collect();
    let more = song.tracks.len().saturating_sub(12);
    let buses: Vec<&str> = song.buses.iter().map(|b| b.name.as_str()).collect();
    Some(format!(
        "Free tracks: {}{}{}. get_tracks shows them; apply_song_change or set_clip/set_curve change them.",
        if names.is_empty() { "none".to_string() } else { names.join(", ") },
        if more > 0 { format!(" and {more} more") } else { String::new() },
        if buses.is_empty() { String::new() } else { format!("; buses: {}", buses.join(", ")) }
    ))
}

fn num(v: &Value) -> String {
    let x = v.as_f64().unwrap_or(0.0);
    if x.fract() == 0.0 { format!("{x:.0}") } else { format!("{x:.2}").trim_end_matches('0').trim_end_matches('.').to_string() }
}

fn list_blocks(ctx: &Ctx, a: &Value) -> Result<Out> {
    let words: Vec<String> = s(a, "query").unwrap_or_default().to_lowercase().split_whitespace().map(String::from).collect();
    let mut found: Vec<(String, pedal::manifest::Manifest)> = crate::guide::RECIPES.iter().map(|r| ("recipe".to_string(), r.parsed())).collect();
    if let Ok(st) = ctx.session.load() {
        for (id, b) in &st.blocks {
            let p = ctx.session.block_dir(id, b.versions).join("manifest.json");
            if let Some(mut m) = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<pedal::manifest::Manifest>(&t).ok()) {
                m.id = id.clone();
                found.push((format!("project block on {}", b.target), m));
            }
        }
    }
    let n = |x: Option<f32>| x.map(|v| if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v}") }).unwrap_or_else(|| "?".into());
    let mut text = String::new();
    let mut data = vec![];
    for (from, m) in &found {
        let hay = format!("{} {} {}", m.id, m.name, m.description).to_lowercase();
        if !words.iter().all(|w| hay.contains(w)) {
            continue;
        }
        let sl = &m.slider;
        let slider = if sl.bipolar { format!("slider -1..1 ({} .. {})", if sl.neg_label.is_empty() { "less" } else { &sl.neg_label }, if sl.pos_label.is_empty() { "more" } else { &sl.pos_label }) } else { format!("slider 0..1 ({})", sl.label) };
        text.push_str(&format!("{} ({from}): {}\n    fx:{} = {slider}\n", m.id, m.description.lines().next().unwrap_or(""), m.id));
        let mut opts = vec![];
        for o in &m.options {
            let range = if o.choices.is_empty() {
                format!("{}..{}{}{}", n(o.min), n(o.max), if o.unit.is_empty() { String::new() } else { format!(" {}", o.unit) }, o.default.map(|d| format!(", starts at {}", n(Some(d)))).unwrap_or_default())
            } else {
                format!("a choice: {}", o.choices.iter().enumerate().map(|(i, c)| format!("{i}={c}")).collect::<Vec<_>>().join(", "))
            };
            text.push_str(&format!("    fx:{}.{} = {} ({range})\n", m.id, o.id, o.label));
            opts.push(json!({"id": o.id, "label": o.label, "min": o.min, "max": o.max, "default": o.default, "unit": o.unit, "choices": o.choices}));
        }
        data.push(json!({"id": m.id, "from": from, "description": m.description, "slider": {"bipolar": sl.bipolar, "label": sl.label}, "options": opts}));
    }
    if data.is_empty() {
        bail!("no block matches '{}'. Try fewer words, or list_blocks with no query", words.join(" "));
    }
    text.push_str("In a curve, an option's values are in its own units (a cutoff in Hz); the slider runs as above.");
    Ok(Out { text, data: Some(json!({"blocks": data})), ..Default::default() })
}

fn list_sounds(ctx: &Ctx) -> Result<Out> {
    let dir = &ctx.session.dir;
    let lib = Library::load(dir);
    let chk = Checker::new(ctx, lib.clone());
    let inst: Vec<Value> = inst::list_for(dir)
        .into_iter()
        .map(|(n, d)| {
            let controls: Vec<Value> = chk.controls(&n).unwrap_or_default().into_iter().map(|c| json!({"name": c.name, "min": c.min, "max": c.max, "init": c.init})).collect();
            json!({"name": n, "about": d, "controls": controls})
        })
        .collect();
    let mut kits: Vec<Value> = chk.builtin().iter().map(|k| json!({"sound": format!("kit:{}", k.id), "builtin": true, "rows": k.rows.keys().collect::<Vec<_>>()})).collect();
    kits.extend(lib.kits.values().map(|k| json!({"sound": format!("kit:{}", k.id), "builtin": false, "rows": k.rows.keys().collect::<Vec<_>>()})));
    let samplers: Vec<Value> = lib.samplers.values().map(|s| json!({"sound": format!("sampler:{}", s.id), "zones": s.zones.len()})).collect();
    let mut text = String::from("Instruments:\n");
    for i in &inst {
        text.push_str(&format!("  {}: {}\n", i["name"].as_str().unwrap_or(""), i["about"].as_str().unwrap_or("")));
        let cs: Vec<String> = i["controls"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| format!("{} {}-{} (starts at {})", c["name"].as_str().unwrap_or(""), num(&c["min"]), num(&c["max"]), num(&c["init"])))
            .collect();
        if !cs.is_empty() {
            text.push_str(&format!("    curves move sound:<control>: {}\n", cs.join(", ")));
        }
    }
    text.push_str("Kits (notes name a row):\n");
    for k in &kits {
        let rows: Vec<&str> = k["rows"].as_array().map(|r| r.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        text.push_str(&format!("  {}{}: {}\n", k["sound"].as_str().unwrap_or(""), if k["builtin"] == true { "" } else { " (this project)" }, rows.join(", ")));
    }
    text.push_str(&format!("Samplers: {}", if samplers.is_empty() { "none yet (add_sampler)".to_string() } else { samplers.iter().map(|s| s["sound"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join(", ") }));
    let shared = crate::library_tools::list_line();
    if let Some(l) = &shared {
        text.push_str(&format!("\n{l}"));
    }
    Ok(Out { text, data: Some(json!({"instruments": inst, "kits": kits, "samplers": samplers, "library": shared})), ..Default::default() })
}

fn get_tracks(ctx: &Ctx, a: &Value, who: &str) -> Result<Out> {
    let dir = &ctx.session.dir;
    let song = store::load(dir)?.unwrap_or_else(blank_song);
    let only = s(a, "section").filter(|x| !x.is_empty());
    if let Some(o) = &only {
        if song.section(o).is_none() {
            bail!("no section '{o}'. Sections: {}", sec_ids(&song));
        }
    }
    let mut tracks = song.tracks.clone();
    let mut buses = song.buses.clone();
    if let Some(o) = &only {
        for t in tracks.iter_mut() {
            t.parts.retain(|k, _| k == o);
            t.curves.retain(|k, _| k == o);
        }
        for b in buses.iter_mut() {
            b.curves.retain(|k, _| k == o);
        }
    }
    let lib = Library::load(dir);
    let sections: Vec<Value> = song.sections.iter().map(|x| json!({"id": x.id, "bars": x.bars, "tempo": x.tempo, "meter": x.meter, "chords": x.chords})).collect();
    let data = json!({
        "rev": song.rev,
        "song": {"title": song.title, "key": song.key, "style": song.style, "ending": song.ending},
        "sections": sections,
        "order": song.order,
        "tracks": tracks,
        "buses": buses,
        "library": {"kits": lib.kits, "samplers": lib.samplers},
    });
    if who != "human" {
        reads_set(dir, who, song.rev);
    }
    Ok(Out { text: data.to_string(), data: Some(data), ..Default::default() })
}

/// The person's kept song and the draft playing now; None when there is no draft.
fn kept_and_draft(dir: &Path) -> Result<Option<(Song, Song)>> {
    let Some(cur) = store::load(dir)? else { return Ok(None) };
    let Some(acc) = song::draft::load(dir) else { return Ok(None) };
    if acc.rev == cur.rev {
        return Ok(None);
    }
    let kept = song::draft::version(dir, acc.rev).unwrap_or_else(blank_song);
    Ok(Some((kept, cur)))
}

fn review(ctx: &Ctx) -> Result<Out> {
    let dir = &ctx.session.dir;
    let Some((kept, cur)) = kept_and_draft(dir)? else {
        return Ok(Out { text: "There is no song draft: what plays is what the person kept.".into(), data: Some(json!({"nodes": []})), ..Default::default() });
    };
    let undoes = undoes_get(dir, cur.rev);
    let nodes = track_review::tree(&kept, &cur);
    let by = song::draft::load(dir).and_then(|a| a.by).unwrap_or_else(|| "someone".into());
    let mut text = format!("Draft version {} by {by} against the kept version {}:\n", cur.rev, kept.rev);
    let mut list = vec![];
    for n in &nodes {
        let u = undoes.iter().any(|p| p == &n.path || n.path.starts_with(&format!("{p}/")));
        let depth = n.path.matches('/').count();
        text.push_str(&format!("{}{}: {}{}\n", "  ".repeat(depth), n.path, n.line, if u { " (undoes the person's edit)" } else { "" }));
        list.push(json!({"path": n.path, "line": n.line, "undoes": u, "adds": track_review::adds(&kept, &n.path)}));
    }
    if nodes.is_empty() {
        text.push_str("nothing differs.\n");
    }
    text.push_str("keep_draft with paths keeps those parts and drops the rest; without paths it keeps everything.");
    Ok(Out { text, data: Some(json!({"rev": cur.rev, "kept_rev": kept.rev, "nodes": list})), ..Default::default() })
}

fn keep_draft(ctx: &Ctx, a: &Value, who: &str) -> Result<Out> {
    let dir = &ctx.session.dir;
    let Some((kept, cur)) = kept_and_draft(dir)? else { bail!("there is no song draft to keep") };
    let paths: Vec<String> = match a.get("paths") {
        Some(Value::Array(v)) => v.iter().filter_map(|x| x.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        Some(Value::String(t)) => t.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        _ => vec![],
    };
    let by = if who == "human" { String::new() } else { format!(" (kept by {who})") };
    if paths.is_empty() {
        let (_, now) = song::draft::accept(dir)?;
        return Ok(Out { text: format!("Kept the whole draft: version {now} is the kept song{by}."), data: Some(json!({"rev": now})), ..Default::default() });
    }
    let (song, notes) = track_review::keep(&kept, &cur, &paths)?;
    song.check()?;
    let n = paths.len();
    let saved = song::draft::keep(dir, song, &format!("kept {n} parts of the draft (version {})", cur.rev))?;
    // What the person left out is their choice: an agent re-running the same thing does not bring it back.
    if song::edits::is_person(who) {
        if let Err(e) = song::edits::refuse(dir, &cur, &saved) {
            eprintln!("superjam: could not record the parts left out: {e:#}");
        }
        if let Err(e) = song::edits::kept(dir, &kept, &cur, &saved) {
            eprintln!("superjam: could not record the parts kept: {e:#}");
        }
    }
    let mut text = format!("Kept {}: {}. The rest of the draft is dropped; version {} plays{by}. undo_song brings the draft back.", if n == 1 { "1 part".to_string() } else { format!("{n} parts") }, paths.join(", "), saved.rev);
    if !notes.is_empty() {
        text.push_str(&format!("\n{}", notes.join("\n")));
    }
    Ok(Out { text, data: Some(json!({"rev": saved.rev, "kept": paths, "notes": notes})), ..Default::default() })
}
