//! `apply_song_change`: a whole change from a script (`docs/song-v2.md` sections 2 and 3), checked in full before
//! anything is written, saved as one version, answered per track and section with warnings. Keeping the person's own
//! edits through it is `song::edits`' job (the guard in `store::save`).

use crate::ctx::Ctx;
use crate::tools::Out;
use crate::track_check::Checker;
use crate::track_review;
use crate::track_tools::{blank_song, track_idx, unhook_bus, rename_bus, touched, val};
use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use song::model::Section;
use song::tracks::{Bus, Clip, Curve, KitDef, KitRow, Library, SamplerDef, Track, next_track_id};
use song::{Song, store};
use std::collections::BTreeSet;

const TRACK_KEYS: [&str; 12] = ["role", "sound", "out", "level_db", "pan", "mute", "solo", "sends", "fx", "duck", "color", "mics"];
const BUS_KEYS: [&str; 6] = ["fx", "level_db", "pan", "out", "mute", "duck"];

fn str_list(v: &Value) -> Vec<String> {
    match v {
        Value::String(t) => t.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).map(String::from).collect(),
        Value::Array(a) => a.iter().filter_map(|x| x.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        _ => vec![],
    }
}

/// A list of library items, as a list or a map by id.
fn items(v: Option<&Value>) -> Vec<Value> {
    match v {
        Some(Value::Array(a)) => a.clone(),
        Some(Value::Object(m)) => m
            .iter()
            .map(|(k, x)| {
                let mut x = x.clone();
                if x.get("id").is_none() {
                    x["id"] = json!(k);
                }
                x
            })
            .collect(),
        _ => vec![],
    }
}

/// The clips of one track's section from the change; notes may come as `text`.
/// Clips that can't be read go into `errs`; the rest come back so their own checks still run.
fn clips(chk: &Checker, song: &Song, t: &Track, sid: &str, v: &Value, errs: &mut Vec<String>) -> Result<Vec<Clip>> {
    let at = format!("track {}, section {sid}", t.name);
    let arr = v.as_array().ok_or_else(|| anyhow!("{at}: parts give a list of clips"))?;
    let mut out = Vec::with_capacity(arr.len());
    for c in arr {
        match clip(chk, song, t, sid, &at, c) {
            Ok(c) => out.push(c),
            Err(e) => errs.push(e.to_string()),
        }
    }
    Ok(out)
}

fn clip(chk: &Checker, song: &Song, t: &Track, sid: &str, at: &str, c: &Value) -> Result<Clip> {
    {
        let mut c = c.clone();
        if c.get("kind").is_none() {
            c["kind"] = json!("notes");
        }
        let id = c.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if let Some(text) = c.get("text").and_then(|x| x.as_str()).map(String::from) {
            let sec = song.section(sid).ok_or_else(|| anyhow!("{at}: there is no section '{sid}'"))?;
            let sound = c.get("sound").and_then(|x| x.as_str()).filter(|x| !x.is_empty()).unwrap_or(&t.sound).to_string();
            let kit = matches!(chk.kind(&sound), Ok(crate::track_check::Kind::Kit(_)));
            c["notes"] = val(&crate::track_check::parse_text(&text, sec, kit).map_err(|e| anyhow!("{at}, clip {id}: {e}"))?);
            c.as_object_mut().map(|o| o.remove("text"));
        }
        serde_json::from_value::<Clip>(c).map_err(|e| anyhow!("{at}, clip {id}: {e}"))
    }
}

fn curves(owner: &str, sid: &str, v: &Value) -> Result<Vec<Curve>> {
    serde_json::from_value(v.clone()).map_err(|e| anyhow!("{owner}, section {sid}, curves: {e}"))
}

pub fn apply(ctx: &mut Ctx, a: &Value, who: &str) -> Result<Out> {
    let dir = ctx.session.dir.clone();
    let change: Value = match (a.get("change").filter(|v| v.is_object()), a.get("file").and_then(|v| v.as_str())) {
        (Some(c), _) => c.clone(),
        (None, Some(f)) => {
            let p = song::tracks::resolve_file(Some(&dir), f);
            let text = std::fs::read_to_string(&p).with_context(|| format!("cannot read the change file {}", p.display()))?;
            serde_json::from_str(&text).with_context(|| format!("{} is not a change (JSON)", p.display()))?
        }
        _ => bail!("give `change` (the object) or `file` (a path to it)"),
    };
    if let Some(f) = change.get("format").and_then(|v| v.as_str()) {
        if !f.starts_with("superjam-change/") {
            bail!("format '{f}' is not a SuperJam change (superjam-change/1)");
        }
    }
    let old = store::load(&dir)?.unwrap_or_else(blank_song);
    let mut song = old.clone();
    let lib0 = Library::load(&dir);
    let mut lib = lib0.clone();
    let mut lines: Vec<String> = vec![];

    // Library first: tracks may play what it adds.
    let l = change.get("library").cloned().unwrap_or(json!({}));
    let mut conv = crate::convert::Conv::new(&dir);
    let mut lib_errs: Vec<String> = vec![];
    let mut chk_notes: Vec<String> = vec![];
    let builtin: Vec<String> = crate::track_check::builtin_kits().into_iter().map(|k| k.id).collect();
    for k in items(l.get("kits")) {
        let kid = k.get("id").and_then(|x| x.as_str()).unwrap_or("?").to_string();
        let kd: KitDef = match k.get("folder").and_then(|x| x.as_str()) {
            // A downloaded kit: one row per file in the folder; rows given as well change those rows.
            Some(f) => {
                let mut kd = crate::convert::kit_from_folder(&kid, &song::tracks::resolve_file(Some(&dir), f)).map_err(|e| anyhow!("library kit {kid}: {e}"))?;
                if let Some(rows) = k.get("rows").filter(|r| r.is_object()) {
                    let extra: KitDef = serde_json::from_value(json!({"id": kid, "rows": rows})).map_err(|e| anyhow!("library kit {kid}: {e}"))?;
                    kd.rows.extend(extra.rows);
                }
                kd
            }
            None => serde_json::from_value(k.clone()).map_err(|e| anyhow!("library kit {kid}: {e}"))?,
        };
        if builtin.contains(&kd.id) {
            bail!("library kit {}: that is a built-in kit; give yours another id", kd.id);
        }
        let mut kd = kd;
        conv.kit(&mut kd).unwrap_or_else(|e| lib_errs.push(e.to_string()));
        if lib.kits.get(&kd.id) != Some(&kd) {
            lines.push(format!("Library: kit {} ({} rows){}", kd.id, kd.rows.len(), if lib.kits.contains_key(&kd.id) { " replaced" } else { " added" }));
        }
        lib.kits.insert(kd.id.clone(), kd);
    }
    for sl in items(l.get("slices")) {
        let id = sl.get("id").and_then(|x| x.as_str()).filter(|x| !x.is_empty()).ok_or_else(|| anyhow!("library slices: each needs an id"))?.to_string();
        let file = sl.get("file").and_then(|x| x.as_str()).ok_or_else(|| anyhow!("library slices {id}: give the file"))?.to_string();
        let cuts = sl.get("cuts").and_then(|x| x.as_array()).ok_or_else(|| anyhow!("library slices {id}: cuts are [[start_s, end_s, \"name\"], ...]"))?;
        let mut kd = KitDef { id: id.clone(), ..Default::default() };
        for (i, c) in cuts.iter().enumerate() {
            let (Some(s0), Some(s1)) = (c.get(0).and_then(|x| x.as_f64()), c.get(1).and_then(|x| x.as_f64())) else { bail!("library slices {id}, cut {}: [start_s, end_s, \"name\"]", i + 1) };
            if s1 <= s0 {
                bail!("library slices {id}, cut {}: the end is before the start", i + 1);
            }
            let name = c.get(2).and_then(|x| x.as_str()).map(String::from).unwrap_or_else(|| format!("s{}", i + 1));
            kd.rows.insert(name, KitRow { file: file.clone(), start_s: s0, len_s: Some(s1 - s0), vel_amount: 1.0, ..Default::default() });
        }
        conv.kit(&mut kd).unwrap_or_else(|e| lib_errs.push(format!("library slices {id}: {e}")));
        if lib.kits.get(&id) != Some(&kd) {
            lines.push(format!("Library: slices {id} ({} cuts; a track plays them as kit:{id})", kd.rows.len()));
        }
        lib.kits.insert(id, kd);
    }
    for sm in items(l.get("samplers")) {
        let sid = sm.get("id").and_then(|x| x.as_str()).unwrap_or("?").to_string();
        let from = |k: &str| sm.get(k).and_then(|x| x.as_str()).map(|f| song::tracks::resolve_file(Some(&dir), f));
        let made = if let Some(p) = from("sfz") {
            let (sd, left) = crate::convert::sampler_from_sfz(&sid, &p).map_err(|e| anyhow!("library sampler {sid}: {e}"))?;
            if !left.is_empty() {
                chk_notes.push(format!("sampler {sid}: not used from the SFZ: {}", left.join(", ")));
            }
            Some(sd)
        } else if let Some(p) = from("folder") {
            Some(crate::convert::sampler_from_folder(&sid, &p).map_err(|e| anyhow!("library sampler {sid}: {e}"))?)
        } else {
            None
        };
        let sd: SamplerDef = match made {
            Some(mut sd) => {
                if let Some(x) = sm.get("release_s").and_then(|x| x.as_f64()) {
                    sd.release_s = x as f32;
                }
                if let Some(x) = sm.get("attack_s").and_then(|x| x.as_f64()) {
                    sd.attack_s = x as f32;
                }
                if let Some(x) = sm.get("oneshot").and_then(|x| x.as_bool()) {
                    sd.oneshot = x;
                }
                sd
            }
            None => serde_json::from_value(sm.clone()).map_err(|e| anyhow!("library sampler {sid}: {e}"))?,
        };
        let mut sd = sd;
        conv.sampler(&mut sd).unwrap_or_else(|e| lib_errs.push(e.to_string()));
        if lib.samplers.get(&sd.id) != Some(&sd) {
            lines.push(format!("Library: sampler {} ({} zones){}", sd.id, sd.zones.len(), if lib.samplers.contains_key(&sd.id) { " replaced" } else { " added" }));
        }
        lib.samplers.insert(sd.id.clone(), sd);
    }
    if !items(l.get("instruments")).is_empty() {
        bail!("library instruments can't come in a change yet: make each with create_instrument (the person keeps it) and play it as custom:<id>");
    }
    let mut chk = Checker::new(ctx, lib.clone());
    chk.warnings.extend(chk_notes);
    for k in lib.kits.values().filter(|k| lib0.kits.get(&k.id) != Some(k)) {
        if let Err(e) = chk.check_kit(k) {
            lib_errs.push(e.to_string());
        }
    }
    for s in lib.samplers.values().filter(|s| lib0.samplers.get(&s.id) != Some(s)) {
        if let Err(e) = chk.check_sampler(s) {
            lib_errs.push(e.to_string());
        }
    }
    crate::track_check::gathered(lib_errs)?;

    // Song facts.
    let sf = change.get("song").cloned().unwrap_or(json!({}));
    for (k, slot) in [("title", &mut song.title), ("style", &mut song.style), ("ending", &mut song.ending)] {
        if let Some(v) = sf.get(k).and_then(|v| v.as_str()) {
            *slot = v.trim().to_string();
        }
    }
    if let Some(v) = sf.get("key").and_then(|v| v.as_str()) {
        song.key = v.trim().to_string();
        song.key_set = true;
    }
    if let Some(v) = sf.get("seed").and_then(|v| v.as_u64()) {
        song.seed = v;
    }
    let order_given = sf.get("order").map(str_list);

    // Removals.
    let rm = change.get("remove").cloned().unwrap_or(json!({}));
    let mut gone_secs: BTreeSet<String> = str_list(rm.get("sections").unwrap_or(&Value::Null)).into_iter().collect();
    for t in str_list(rm.get("tracks").unwrap_or(&Value::Null)) {
        let i = track_idx(&song, &t).map_err(|e| anyhow!("remove: {e}"))?;
        song.tracks.remove(i);
    }
    for b in str_list(rm.get("buses").unwrap_or(&Value::Null)) {
        let i = song.buses.iter().position(|x| x.name == b).ok_or_else(|| anyhow!("remove: no bus '{b}'"))?;
        song.buses.remove(i);
        unhook_bus(&mut song, &b);
    }

    // Sections.
    let replace_all = change.get("replace_all").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut named_secs = BTreeSet::new();
    if let Some(arr) = change.get("sections").and_then(|v| v.as_array()) {
        for sv in arr {
            let id = sv.get("id").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).ok_or_else(|| anyhow!("sections: each needs an id"))?;
            named_secs.insert(id.clone());
            let new = song.section(&id).is_none();
            if new {
                song.sections.push(Section::new(&id));
                if order_given.is_none() {
                    song.order.push(id.clone());
                }
            }
            let sec = song.section_mut(&id).expect("just made");
            if let Some(b) = sv.get("bars").and_then(|v| v.as_u64()) {
                sec.bars = b as u32;
            }
            if let Some(t) = sv.get("tempo").and_then(|v| v.as_f64()) {
                sec.tempo = t;
            }
            if let Some(m) = sv.get("meter") {
                sec.meter = serde_json::from_value(m.clone()).map_err(|_| anyhow!("section {id}: meter is [beats, unit], like [4, 4]"))?;
            }
            if let Some(c) = sv.get("chords").and_then(|v| v.as_str()) {
                sec.chords = c.to_string();
            }
        }
        if replace_all {
            for s in &song.sections {
                if !named_secs.contains(&s.id) {
                    gone_secs.insert(s.id.clone());
                }
            }
        }
    }
    if !gone_secs.is_empty() {
        song.sections.retain(|s| !gone_secs.contains(&s.id));
        song.order.retain(|o| !gone_secs.contains(o));
        for t in song.tracks.iter_mut() {
            t.parts.retain(|k, _| !gone_secs.contains(k));
            t.curves.retain(|k, _| !gone_secs.contains(k));
        }
        for b in song.buses.iter_mut() {
            b.curves.retain(|k, _| !gone_secs.contains(k));
        }
    }
    if let Some(o) = order_given {
        song.order = o;
    }

    // Buses, then tracks (both by name; `rename` renames).
    let mut named_buses = BTreeSet::new();
    for bv in change.get("buses").and_then(|v| v.as_array()).into_iter().flatten() {
        let name = bv.get("name").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).ok_or_else(|| anyhow!("buses: each needs a name"))?;
        let i = match song.buses.iter().position(|b| b.name == name) {
            Some(i) => i,
            None => {
                song.buses.push(Bus { name: name.clone(), out: "master".into(), ..Default::default() });
                song.buses.len() - 1
            }
        };
        if replace_all {
            // The change gives the whole bus: what it leaves out goes back to the defaults.
            song.buses[i] = Bus { name: name.clone(), out: "master".into(), ..Default::default() };
        }
        let mut v = val(&song.buses[i]);
        for k in BUS_KEYS {
            if let Some(x) = bv.get(k).filter(|x| !x.is_null() || k == "duck") {
                v[k] = x.clone();
            }
        }
        let mut b: Bus = serde_json::from_value(v).map_err(|e| anyhow!("bus {name}: {e}"))?;
        for (sid, cv) in bv.get("curves").and_then(|v| v.as_object()).into_iter().flatten() {
            let list = curves(&format!("bus {name}"), sid, cv)?;
            if list.is_empty() {
                b.curves.remove(sid);
            } else {
                b.curves.insert(sid.clone(), list);
            }
        }
        if let Some(r) = bv.get("rename").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|r| !r.is_empty() && *r != name) {
            if song.buses.iter().any(|x| x.name == r) {
                bail!("bus {name}: there is already a bus called {r}");
            }
            b.name = r.clone();
            rename_bus(&mut song, &name, &r);
        }
        named_buses.insert(b.name.clone());
        song.buses[i] = b;
    }
    let mut named_tracks = BTreeSet::new();
    let mut errs: Vec<String> = vec![];
    for tv in change.get("tracks").and_then(|v| v.as_array()).into_iter().flatten() {
        let name = tv.get("name").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).ok_or_else(|| anyhow!("tracks: each needs a name"))?;
        if !named_tracks.insert(name.clone()) {
            bail!("track {name} is named twice in the change");
        }
        let i = match song.tracks.iter().position(|t| t.name == name) {
            Some(i) => i,
            None => {
                let id = next_track_id(&song.tracks);
                song.tracks.push(Track { id, name: name.clone(), out: "master".into(), ..Default::default() });
                song.tracks.len() - 1
            }
        };
        if replace_all {
            // The change gives the whole track: settings, parts and curves it leaves out are gone.
            let was = &song.tracks[i];
            song.tracks[i] = Track { id: was.id.clone(), name: name.clone(), out: "master".into(), color: was.color.clone(), ..Default::default() };
        }
        let mut v = val(&song.tracks[i]);
        for k in TRACK_KEYS {
            if let Some(x) = tv.get(k).filter(|x| !x.is_null() || k == "duck") {
                v[k] = x.clone();
            }
        }
        let mut t: Track = serde_json::from_value(v).map_err(|e| anyhow!("track {name}: {e}"))?;
        for (sid, cv) in tv.get("parts").and_then(|v| v.as_object()).into_iter().flatten() {
            let list = match clips(&chk, &song, &t, sid, cv, &mut errs) {
                Ok(l) => l,
                Err(e) => {
                    errs.push(e.to_string());
                    continue;
                }
            };
            if list.is_empty() {
                t.parts.remove(sid);
            } else {
                t.parts.insert(sid.clone(), list);
            }
        }
        for (sid, cv) in tv.get("curves").and_then(|v| v.as_object()).into_iter().flatten() {
            let list = match curves(&format!("track {name}"), sid, cv) {
                Ok(l) => l,
                Err(e) => {
                    errs.push(e.to_string());
                    continue;
                }
            };
            if list.is_empty() {
                t.curves.remove(sid);
            } else {
                t.curves.insert(sid.clone(), list);
            }
        }
        if let Some(r) = tv.get("rename").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|r| !r.is_empty() && *r != name) {
            if song.tracks.iter().any(|x| x.name == r) {
                bail!("track {name}: there is already a track called {r}");
            }
            for x in song.tracks.iter_mut() {
                if let Some(d) = x.duck.as_mut().filter(|d| d.by == name) {
                    d.by = r.clone();
                }
            }
            if let Some(d) = t.duck.as_mut().filter(|d| d.by == name) {
                d.by = r.clone();
            }
            t.name = r.clone();
            named_tracks.insert(r);
        }
        song.tracks[i] = t;
    }
    if replace_all {
        song.tracks.retain(|t| named_tracks.contains(&t.name));
        let drop: Vec<String> = song.buses.iter().filter(|b| !named_buses.contains(&b.name)).map(|b| b.name.clone()).collect();
        for b in drop {
            song.buses.retain(|x| x.name != b);
            unhook_bus(&mut song, &b);
        }
    }

    // Every sound file named goes once into the library's store (converted when not WAV or FLAC).
    conv.song(&mut song, &mut errs);
    lines.extend(conv.lines().iter().map(|d| format!("Sounds: {d}")));

    // Every check before anything is written.
    let t = touched(&old, &song);
    if let Err(e) = chk.check_song(&song, Some(&t)) {
        errs.extend(e.to_string().lines().filter(|l| !l.ends_with("nothing was changed:")).map(String::from));
    }
    crate::track_check::gathered(errs)?;
    song.check()?;
    for tr in &song.tracks {
        for sid in tr.parts.keys() {
            if !song.order.contains(sid) && t.contains(&tr.name) {
                chk.warnings.push(format!("track {}: section {sid} is not in the order, so it won't play", tr.name));
            }
        }
    }

    let master = change.get("master").filter(|m| !m.is_null()).cloned();
    if let Some(m) = &master {
        crate::master::check(ctx, m)?;
    }
    lines.extend(crate::library_tools::pin(Some(&old), &mut song));
    // A test run: every check above has passed; say what it would do and write nothing.
    if a.get("dry").and_then(|v| v.as_bool()).unwrap_or(false) {
        let per = track_review::summary(&old, &song);
        let sec_lines: Vec<String> = track_review::tree(&old, &song).into_iter().filter(|n| n.path == "song" || n.path.starts_with("section:")).map(|n| format!("{}: {}", n.path.replace("section:", "section "), n.line)).collect();
        let mut text = if val(&old) == val(&song) && master.is_none() {
            "Test run, nothing was saved: the change matches the song as it is.".to_string()
        } else {
            "Test run, nothing was saved. All checks passed; sent for real, it would change:".to_string()
        };
        for l in lines.iter().chain(sec_lines.iter()).chain(per.iter()) {
            text.push_str(&format!("\n{l}"));
        }
        if master.is_some() {
            text.push_str("\nmaster: its blocks would change");
        }
        if !chk.warnings.is_empty() {
            text.push_str(&format!("\nWarnings:\n{}", chk.warnings.join("\n")));
        }
        return Ok(Out { text, data: Some(json!({"dry": true, "changes": per, "sections": sec_lines, "warnings": chk.warnings})), ..Default::default() });
    }
    if lib != lib0 {
        lib.save(&dir)?;
    }
    if let Some(m) = &master {
        lines.extend(crate::master::apply(ctx, m, who)?);
    }
    let who_said = change.get("as").and_then(|v| v.as_str()).unwrap_or(who);
    let mut note = change.get("note").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format!("change from {who_said}"));
    if let Some(s) = change.get("script").and_then(|v| v.as_str()) {
        note.push_str(&format!(" ({s})"));
    }
    let same = val(&old) == val(&song);
    // What was written (the person's own edits may have stayed in place of parts of it: song::edits).
    let song = if same && old.rev != 0 { song } else { store::save(&dir, song, &note)? };
    crate::library_tools::mark(&dir, &song);
    let rev = if same && old.rev != 0 { old.rev } else { song.rev };
    let same = same || rev == old.rev;
    let per = track_review::summary(&old, &song);
    let mut text = if same && master.is_some() {
        format!("The song itself is as it was (version {rev}); the master changed.")
    } else if same {
        format!("The change matches the song as it is (version {rev}); nothing new to hear.")
    } else {
        format!("Applied: version {rev}.")
    };
    let sec_lines: Vec<String> = track_review::tree(&old, &song).into_iter().filter(|n| n.path == "song" || n.path.starts_with("section:")).map(|n| format!("{}: {}", n.path.replace("section:", "section "), n.line)).collect();
    for l in lines.iter().chain(sec_lines.iter()).chain(per.iter()) {
        text.push_str(&format!("\n{l}"));
    }
    if !chk.warnings.is_empty() {
        text.push_str(&format!("\nWarnings:\n{}", chk.warnings.join("\n")));
    }
    Ok(Out { text, data: Some(json!({"rev": rev, "changes": per, "library": lines, "sections": sec_lines, "warnings": chk.warnings})), ..Default::default() })
}
