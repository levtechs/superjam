//! The band lanes (drums, bass, guitar, keys, lead, voice: the rows the band plays in each section) as things the
//! person and agents can name, empty and turn into a free track. set_band_lane names or empties a lane;
//! band_to_track writes what the lane played as a free track's clips and empties the lane. Each is one song
//! version (one Undo); made by an agent it is a draft like every song change.

use crate::ctx::Ctx;
use crate::tools::{Out, ToolDef};
use anyhow::{Result, anyhow, bail, ensure};
use serde_json::{Value, json};
use song::model::{BAND_LANES, TPQ};
use song::store;
use song::tracks::{AudioClip, Clip, Fx, Key, Note, NoteClip, Track};
use std::collections::BTreeMap;
use std::path::Path;

pub const NAMES: [&str; 2] = ["set_band_lane", "band_to_track"];

pub fn has(name: &str) -> bool {
    NAMES.contains(&name)
}

fn schema(props: Value, required: &[&str]) -> Value {
    let mut p = props;
    p["as"] = json!({"type": "string", "description": "Your short name, when several agents share the project."});
    json!({"type": "object", "properties": p, "required": required})
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        ToolDef {
            name: "set_band_lane",
            description: "Names or empties one of the band's lanes (drums, bass, guitar, keys, lead, voice). name gives it the name the \
                window and the answers use (an empty name gives it back its own). remove: true takes that lane out of every section \
                (its drums or bass, its part and its takes) as one song change, one Undo. To keep what it plays as a track you can edit, \
                use band_to_track instead.",
            schema: schema(
                json!({
                    "lane": {"type": "string", "enum": BAND_LANES},
                    "name": {"type": "string", "description": "What to call the lane (\"Beat\", \"Low end\"); empty gives back its own name."},
                    "remove": {"type": "boolean", "description": "true: empty the lane in every section."}
                }),
                &["lane"],
            ),
        },
        ToolDef {
            name: "band_to_track",
            description: "Turns one band lane into a free track that plays exactly what the band played there: every note or drum hit as \
                a note in a clip per section (the drums on kit:naked-drums), the lane's instrument, its recorded takes as audio clips, its \
                level, mute and blocks. Then empties the lane in those sections. One song change, one Undo. The groove, bass style and \
                comping choices no longer apply: the notes are written out. A section that plays more than once keeps its first time.",
            schema: schema(
                json!({
                    "lane": {"type": "string", "enum": BAND_LANES},
                    "sections": {"type": "array", "items": {"type": "string"}, "description": "Only these sections (default: every section where the lane plays)."},
                    "name": {"type": "string", "description": "The track's name (default: the lane's name)."}
                }),
                &["lane"],
            ),
        },
    ]
}

pub fn call_by(ctx: &mut Ctx, name: &str, a: &Value, who: &str) -> Result<Out> {
    let dir = ctx.session.dir.clone();
    let before = store::load(&dir)?.map(|s| s.rev).ok_or_else(|| anyhow!("there is no song yet. Start with set_song and set_section."))?;
    let mut out = match name {
        "set_band_lane" => set_band_lane(&dir, a, who)?,
        "band_to_track" => band_to_track(ctx, a, who)?,
        other => bail!("no tool {other}"),
    };
    let after = store::load(&dir).ok().flatten().map(|s| s.rev).unwrap_or(before);
    if after != before {
        song::draft::after_change(&dir, before, after, who)?;
        if let Some((d, _)) = song::draft::pending(&dir)? {
            if !out.text.contains("Song draft pending") {
                out.text.push_str(&format!("\n{}", song::draft::line(&d)));
            }
        }
    }
    Ok(out)
}

fn lane_arg(a: &Value) -> Result<String> {
    let lane = a.get("lane").and_then(Value::as_str).map(|s| s.trim().to_lowercase()).unwrap_or_default();
    ensure!(BAND_LANES.contains(&lane.as_str()), "lane is one of {} (got '{lane}')", BAND_LANES.join(", "));
    Ok(lane)
}

fn by(who: &str) -> String {
    if who == "human" { "the human".into() } else { who.to_string() }
}

/// Empties `lane` in one section; says what went ("drums", "2 takes"), empty when there was nothing.
fn clear_lane(sec: &mut song::model::Section, lane: &str) -> Vec<String> {
    let mut went = vec![];
    match lane {
        "drums" => {
            if sec.drums.take().is_some() {
                went.push("drums".to_string());
            }
        }
        "bass" => {
            if sec.bass.take().is_some() {
                went.push("bass part".to_string());
            }
        }
        _ => {}
    }
    if sec.parts.remove(lane).is_some() {
        went.push(format!("{lane} part"));
    }
    let n = sec.takes.len();
    sec.takes.retain(|t| t.lane != lane);
    match n - sec.takes.len() {
        0 => {}
        1 => went.push("1 take".into()),
        k => went.push(format!("{k} takes")),
    }
    went
}

fn set_band_lane(dir: &Path, a: &Value, who: &str) -> Result<Out> {
    let lane = lane_arg(a)?;
    let mut song = store::load(dir)?.ok_or_else(|| anyhow!("there is no song yet"))?;
    let old_name = song.lane_name(&lane);
    let mut said = vec![];
    if let Some(n) = a.get("name").and_then(Value::as_str) {
        let n = n.trim();
        if n.is_empty() || n == lane {
            if song.lane_names.remove(&lane).is_some() {
                said.push(format!("The {lane} lane is called {lane} again."));
            }
        } else if song.lane_name(&lane) != n {
            if let Some(other) = BAND_LANES.iter().find(|l| **l != lane && song.lane_name(l).eq_ignore_ascii_case(n)) {
                bail!("the {other} lane is already called \"{n}\"; pick another name");
            }
            song.lane_names.insert(lane.clone(), n.to_string());
            said.push(format!("The {lane} lane is now called \"{n}\" (it was \"{old_name}\")."));
        }
    }
    let mut removed: Vec<(String, Vec<String>)> = vec![];
    if a.get("remove").and_then(Value::as_bool).unwrap_or(false) {
        for sec in song.sections.iter_mut() {
            let went = clear_lane(sec, &lane);
            if !went.is_empty() {
                removed.push((sec.id.clone(), went));
            }
        }
        if removed.is_empty() {
            said.push(format!("\"{}\" had nothing in any section, so there was nothing to take out.", song.lane_name(&lane)));
        } else {
            said.push(format!(
                "Took \"{}\" out of every section: {}.",
                song.lane_name(&lane),
                removed.iter().map(|(s, w)| format!("{s} ({})", w.join(", "))).collect::<Vec<_>>().join("; ")
            ));
        }
    }
    if said.is_empty() {
        return Ok(Out { text: format!("Nothing to change: give name or remove: true. The {lane} lane is called \"{old_name}\"."), ..Default::default() });
    }
    let changed = !removed.is_empty() || song.lane_names != store::load(dir)?.map(|s| s.lane_names).unwrap_or_default();
    let mut text = said.join(" ");
    if changed {
        let note = format!("{} {} the {lane} lane", by(who), if removed.is_empty() { "named" } else { "emptied" });
        let saved = store::save(dir, song, &note)?;
        text.push_str(&format!(" Song version {} (undo_song brings it back).", saved.rev));
    }
    let data = json!({"lane": lane, "removed": removed.iter().map(|(s, w)| json!({"section": s, "went": w})).collect::<Vec<_>>()});
    Ok(Out { text, data: Some(data), ..Default::default() })
}

fn ticks(p: &song::perform::Placed, t_s: f64) -> i64 {
    ((t_s - p.start_s) * p.tempo / 60.0 * TPQ as f64).round() as i64
}

fn len_ticks(p: &song::perform::Placed, dur_s: f64) -> i64 {
    (dur_s * p.tempo / 60.0 * TPQ as f64).round().max(1.0) as i64
}

/// The level a lane plays at in the mix (its own level, and the kit's for the drums) and whether it is muted.
/// Returns (level before the lane's blocks, level after them, muted, the drum microphones' levels relative to
/// the loudest one, for the track's `mics`; empty when they are all the same or the lane is not the drums).
fn lane_level(st: &crate::session::State, lane: &str) -> (f32, f32, bool, std::collections::BTreeMap<String, f32>) {
    let g = |s: &str| st.gains_db.get(s).copied().unwrap_or_else(|| render::sources::default_gain_db(s));
    if lane == "drums" {
        let parts: Vec<(&str, f32)> = render::sources::DRUM_BUSES.iter().map(|b| (*b, g(b))).collect();
        let hi = parts.iter().map(|p| p.1).fold(f32::MIN, f32::max);
        let kit = st.gains_db.get("drums").copied().unwrap_or(0.0);
        let muted = st.mute.contains("drums") || render::sources::DRUM_BUSES.iter().all(|b| st.mute.contains(*b));
        let mics = parts.iter().filter(|p| (p.1 - hi).abs() > 0.05).map(|(b, d)| (b.to_string(), d - hi)).collect();
        return (hi, kit, muted, mics);
    }
    (g(lane), 0.0, st.mute.contains(lane), Default::default())
}

fn band_to_track(ctx: &mut Ctx, a: &Value, who: &str) -> Result<Out> {
    let dir = ctx.session.dir.clone();
    let lane = lane_arg(a)?;
    let mut song = store::load(&dir)?.ok_or_else(|| anyhow!("there is no song yet"))?;
    let lane_name = song.lane_name(&lane);
    let name = a.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| {
        let mut c = lane_name.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    });
    if song.tracks.iter().any(|t| t.name.eq_ignore_ascii_case(&name)) {
        bail!("there is already a track called \"{name}\". Give band_to_track another name (\"name\": \"{name} 2\")");
    }
    let has_lane = |s: &song::model::Section| -> bool {
        (lane == "drums" && s.drums.is_some()) || (lane == "bass" && s.bass.is_some()) || s.parts.contains_key(&lane) || s.takes.iter().any(|t| t.lane == lane)
    };
    let wanted: Vec<String> = match a.get("sections").and_then(Value::as_array) {
        Some(list) => {
            let mut v = vec![];
            for x in list {
                let id = x.as_str().unwrap_or_default().to_string();
                ensure!(song.section(&id).is_some(), "no section '{id}'. Sections: {}", song.sections.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(", "));
                v.push(id);
            }
            v
        }
        None => song.sections.iter().filter(|s| has_lane(s)).map(|s| s.id.clone()).collect(),
    };
    ensure!(
        wanted.iter().any(|id| song.section(id).is_some_and(|s| has_lane(s))),
        "\"{lane_name}\" plays nothing in {}, so there is nothing to make a track from",
        if a.get("sections").is_some() { wanted.join(", ") } else { "any section".to_string() }
    );
    let perf = song::perform(&song)?;
    let st = ctx.session.load()?;

    // The instrument most of the lane's notes use is the track's sound; others are set on their clips.
    let voices: Vec<(&String, &(String, Vec<inst::Note>))> = perf.notes.iter().filter(|(k, _)| song::perform::lane_of(k) == lane).collect();
    let sound = if lane == "drums" {
        "kit:naked-drums".to_string()
    } else {
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for (_, (inst, ns)) in &voices {
            *count.entry(inst.as_str()).or_default() += ns.len();
        }
        count.into_iter().max_by_key(|x| x.1).map(|x| x.0.to_string()).unwrap_or_default()
    };

    // A part can start a little before its section (a pickup or a fill into it). When the section before has no
    // part of this lane, those notes belong to this one: they go in as pickup notes (up to one bar early).
    let starts = |q: &song::perform::Placed| -> f64 {
        let i = perf.placed.iter().position(|x| std::ptr::eq(x, q)).unwrap_or(0);
        let before_has = i > 0 && song.section(&perf.placed[i - 1].id).is_some_and(|s| has_lane(s));
        if before_has { q.start_s } else { q.start_s - q.len_s / q.bars.max(1) as f64 }
    };
    let inside = |q: &song::perform::Placed, t: f64| t >= starts(q) - 1e-6 && t < q.start_s + q.len_s - 1e-6;
    let mut parts: BTreeMap<String, Vec<Clip>> = BTreeMap::new();
    let mut per_sec: Vec<(String, String)> = vec![];
    let mut left: Vec<String> = vec![];
    let mut varied: Vec<String> = vec![];
    let mut total_notes = 0usize;
    for sid in &wanted {
        let sec = song.section(sid).unwrap().clone();
        if !has_lane(&sec) {
            continue;
        }
        let places: Vec<&song::perform::Placed> = perf.placed.iter().filter(|p| &p.id == sid).collect();
        let mut clips: Vec<Clip> = vec![];
        let mut n_here = 0usize;
        let bar_ticks = sec.bar_ticks() as f64;
        if let Some(p) = places.first() {
            let count_in = |q: &song::perform::Placed| -> usize {
                if lane == "drums" {
                    perf.drums.iter().filter(|h| inside(q, h.time_s)).count()
                } else {
                    voices.iter().map(|(_, (_, ns))| ns.iter().filter(|n| inside(q, n.start_s)).count()).sum()
                }
            };
            let first = count_in(p);
            if places.iter().skip(1).any(|q| count_in(q) != first) {
                varied.push(sid.clone());
            }
            if lane == "drums" {
                // One clip per drum level (a section's drums can carry their own level).
                let mut by_db: Vec<(f32, Vec<Note>)> = vec![];
                for (h, db) in perf.drums.iter().zip(&perf.drum_db).filter(|(h, _)| inside(p, h.time_s)) {
                    let note = Note { at: ticks(p, h.time_s), len: (TPQ / 4) as i64, key: Key::Row(song::track_render::naked_row(h.key)), vel: h.vel.max(1), glide: 0 };
                    match by_db.iter_mut().find(|x| (x.0 - *db).abs() < 1e-3) {
                        Some(x) => x.1.push(note),
                        None => by_db.push((*db, vec![note])),
                    }
                }
                for (i, (db, notes)) in by_db.into_iter().enumerate() {
                    n_here += notes.len();
                    let id = if i == 0 { format!("{lane}-{sid}") } else { format!("{lane}-{sid}-{}", i + 1) };
                    clips.push(Clip::Notes(NoteClip { id, notes, sound: String::new(), gain_db: db }));
                }
            } else {
                for (i, (voice, (inst, ns))) in voices.iter().enumerate() {
                    let notes: Vec<Note> = ns
                        .iter()
                        .filter(|n| inside(p, n.start_s))
                        .map(|n| Note { at: ticks(p, n.start_s), len: len_ticks(p, n.dur_s), key: Key::Pitch(n.key), vel: n.vel.max(1), glide: 0 })
                        .collect();
                    if notes.is_empty() {
                        continue;
                    }
                    n_here += notes.len();
                    let id = if clips.is_empty() { format!("{lane}-{sid}") } else { format!("{lane}-{sid}-{}", i + 1) };
                    clips.push(Clip::Notes(NoteClip {
                        id,
                        notes,
                        sound: if *inst == sound { String::new() } else { inst.clone() },
                        gain_db: song::perform::voice_db(voice),
                    }));
                }
            }
        } else if sec.drums.is_some() || sec.bass.is_some() || sec.parts.contains_key(&lane) {
            // Not in the order: nothing was played to copy, so the section keeps its band part.
            left.push(sid.clone());
            continue;
        }
        // Takes: each one an audio clip playing the same cut of the same file.
        let mut takes_here = 0;
        for t in sec.takes.iter().filter(|t| t.lane == lane) {
            let k = song::takes::stretch_of(t, &sec);
            let bar_s = sec.bar_ticks() as f64 * sec.tick_s();
            let mut clip = AudioClip {
                id: format!("take-{}", t.id),
                file: t.file.clone(),
                at: (t.at_bar * bar_ticks).round() as i64,
                src_start_s: t.src_start_s,
                gain_db: t.gain_db,
                semitones: t.semitones,
                played_bpm: t.played_bpm.filter(|b| *b != sec.tempo),
                ..Default::default()
            };
            if t.looped {
                let file_len = song::takes::check(t, Some(&dir))?;
                let avail = (file_len - t.src_start_s) * k;
                let loop_s = (avail / bar_s).round().max(1.0) * bar_s;
                clip.len_s = Some(loop_s / k);
                clip.loop_bars = Some(t.len_bars.unwrap_or_else(|| (sec.seconds() - t.at_bar * bar_s).max(0.0) / bar_s));
            } else if let Some(l) = t.len_bars {
                clip.len_s = Some(l * bar_s / k);
            }
            if !t.name.is_empty() {
                clip.made_by = format!("recorded take \"{}\"", t.name);
            }
            clips.push(Clip::Audio(clip));
            takes_here += 1;
        }
        total_notes += n_here;
        let what = match (n_here, takes_here) {
            (0, 0) => "empty".to_string(),
            (n, 0) => format!("{n} {}", if lane == "drums" { "hits" } else { "notes" }),
            (0, t) => format!("{t} take{}", if t == 1 { "" } else { "s" }),
            (n, t) => format!("{n} {} and {t} take{}", if lane == "drums" { "hits" } else { "notes" }, if t == 1 { "" } else { "s" }),
        };
        per_sec.push((sid.clone(), what));
        parts.insert(sid.clone(), clips);
    }
    ensure!(!parts.is_empty(), "\"{lane_name}\" is in no section that plays (sections not in the order cannot be copied: {})", left.join(", "));

    let (pre_db, post_db, mute, mics) = lane_level(&st, &lane);
    let chain_target = if lane == "drums" { "drums" } else { lane.as_str() };
    let mut fx = vec![];
    let mut not_carried = vec![];
    for slot in st.chains.get(chain_target).into_iter().flatten() {
        if dir.join("blocks").join(&slot.block).is_dir() {
            fx.push(Fx { block: slot.block.clone(), name: String::new(), slider: Some(slot.slider), options: slot.options.clone(), bypass: false });
        } else {
            not_carried.push(slot.block.clone());
        }
    }
    if lane == "drums" {
        for b in render::sources::DRUM_BUSES {
            for slot in st.chains.get(b).into_iter().flatten() {
                not_carried.push(format!("{} (on the {b} only)", slot.block));
            }
        }
    }
    // The band turns a lane down before its blocks (and the kit after its own blocks); a track after its blocks.
    // With blocks, the level before them goes on the clips so the blocks are driven as hard as before.
    // The band also trims what its instruments play (not recorded takes) so they sit together; a track plays its
    // sound as made, so the trim goes on the note clips. (The drum kit's trims are per drum, in the kit sound.)
    let trim = if lane == "drums" { 0.0 } else { song::render::trim_db(&lane) };
    let level_db = if fx.is_empty() { pre_db + post_db } else { post_db };
    let clip_db = if fx.is_empty() { 0.0 } else { pre_db };
    for clips in parts.values_mut() {
        for c in clips.iter_mut() {
            match c {
                Clip::Notes(n) => n.gain_db += clip_db + trim,
                Clip::Audio(au) => au.gain_db += clip_db,
            }
        }
    }
    let track = Track {
        id: song::tracks::next_track_id(&song.tracks),
        name: name.clone(),
        role: lane.clone(),
        sound: sound.clone(),
        out: "master".into(),
        level_db,
        mute,
        fx,
        parts,
        mics: mics.clone(),
        ..Default::default()
    };
    let done: Vec<String> = per_sec.iter().map(|(s, _)| s.clone()).collect();
    for sid in &done {
        if let Some(sec) = song.section_mut(sid) {
            clear_lane(sec, &lane);
        }
    }
    let fx_names: Vec<String> = track.fx.iter().map(|f| f.block.clone()).collect();
    // The names the person sees in Blocks and the Mixer (the block's own name, else its id).
    let fx_titles: Vec<String> = {
        let st = ctx.session.load().ok();
        track
            .fx
            .iter()
            .map(|f| {
                st.as_ref()
                    .and_then(|st| st.blocks.get(&f.block))
                    .and_then(|e| std::fs::read_to_string(ctx.session.block_dir(&f.block, e.versions).join("manifest.json")).ok())
                    .and_then(|t| serde_json::from_str::<pedal::manifest::Manifest>(&t).ok())
                    .map(|m| m.name)
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| f.block.clone())
            })
            .collect()
    };
    song.tracks.push(track);
    let note = format!("{} turned the {lane} lane into track {name}", by(who));
    let saved = store::save(&dir, song, &note)?;

    let mut text = format!(
        "Made track \"{name}\" ({}{}, level {level_db:+.1} dB{}) from \"{lane_name}\": {}. \"{lane_name}\" is now empty in {}. \
         Its notes are now yours to edit; the groove and style choices no longer apply to it.",
        if sound.is_empty() { "recordings".to_string() } else { sound.clone() },
        if fx_names.is_empty() { String::new() } else { format!(", with {}; its clips carry the lane's level so the blocks are driven as before", fx_names.join(", ")) },
        if mute { ", muted as the lane was" } else { "" },
        per_sec.iter().map(|(s, w)| format!("{s} {w}")).collect::<Vec<_>>().join(", "),
        done.join(", ")
    );
    if !varied.is_empty() {
        text.push_str(&format!(
            " {} played differently on a repeat (a fill or a change); the track plays its first time every time, so change the clip if you want the difference back.",
            varied.join(", ")
        ));
    }
    if !left.is_empty() {
        text.push_str(&format!(" {} are not in the order, so nothing was played there to copy; they keep their band part.", left.join(", ")));
    }
    if !mics.is_empty() {
        let m: Vec<String> = mics.iter().map(|(b, d)| format!("{b} {d:+.1}")).collect();
        text.push_str(&format!(" The kit's microphones keep the band's balance (mics: {} dB; set_track mics changes them).", m.join(", ")));
    }
    if !not_carried.is_empty() {
        text.push_str(&format!(" These blocks did not come along: {}; put them back with set_track fx if you want them.", not_carried.join(", ")));
    }
    if !fx_titles.is_empty() {
        text.push_str(&format!(" In the window, {} now {} on the track \"{name}\" (Mixer: its Effects menu).", fx_titles.join(", "), if fx_titles.len() == 1 { "sits" } else { "sit" }));
    }
    text.push_str(&format!(" Song version {} (undo_song brings the lane back).", saved.rev));
    let data = json!({
        "track": name, "sound": sound, "level_db": level_db, "mute": mute, "notes": total_notes,
        "sections": per_sec.iter().map(|(s, w)| json!({"section": s, "what": w})).collect::<Vec<_>>(),
        "varied": varied, "not_in_order": left, "blocks_left_behind": not_carried, "blocks_moved": fx_titles, "rev": saved.rev
    });
    Ok(Out { text, data: Some(data), ..Default::default() })
}
