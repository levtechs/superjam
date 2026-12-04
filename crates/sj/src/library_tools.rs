//! The shared sound library from the agent's side: search_sounds, save_sound, gather_sounds, and pinning
//! `lib:<name>` to a version when a song is stored (`song::library` holds the library itself).

use crate::ctx::Ctx;
use crate::tools::{Out, ToolDef};
use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use song::library::{self as lib, Def, Entry, Meta, NewDef};
use song::model::Song;
use song::store;
use song::tracks::{Clip, Library};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const NAMES: [&str; 3] = ["search_sounds", "save_sound", "gather_sounds"];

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
            name: "search_sounds",
            description: "Searches the shared sound library: kits, samplers, instruments and single sounds any song on this Mac can play \
                as sound \"lib:<name>\". Look here before making or downloading a sound. Each hit says its kind, tags, what it is and how \
                to use it. Downloads not yet saved as sounds are listed too (save them with save_sound).",
            schema: schema(
                json!({
                    "words": {"type": "string", "description": "What you want: \"violins long\", \"808 kick\", \"talkbox\". Empty lists everything."},
                    "kind": {"type": "string", "enum": lib::KINDS, "description": "Only this kind."}
                }),
                &[],
            ),
        },
        ToolDef {
            name: "save_sound",
            description: "Puts a sound into the shared library so other songs can play it, and points this song's tracks at it \
                (one song change). from: a project kit, sampler or instrument (kit:x, sampler:x, custom:x) or the path of a sound file. \
                Saving a name that a song already plays makes its next version; songs keep the version they were made with.",
            schema: schema(
                json!({
                    "from": {"type": "string", "description": "kit:<id>, sampler:<id>, custom:<id>, or a sound file's path."},
                    "name": {"type": "string", "description": "Library name: lowercase words with dashes, like \"warm-rhodes\"."},
                    "tags": {"type": "array", "items": {"type": "string"}},
                    "description": {"type": "string", "description": "One line: what it sounds like and what it suits."},
                    "source": {"type": "string", "description": "Where it came from (a web address, \"made with create_instrument\")."},
                    "licence": {"type": "string", "description": "Its licence, for downloads (CC0, CC BY 4.0, ...)."}
                }),
                &["from", "name"],
            ),
        },
        ToolDef {
            name: "gather_sounds",
            description: "Copies the library sounds this song plays into the project and points its tracks at the copies \
                (kit:, sampler:, custom:), so the project plays the same on a Mac without this library. Use it before sending the \
                project to someone. One song change.",
            schema: schema(json!({}), &[]),
        },
    ]
}

pub fn call_by(ctx: &mut Ctx, name: &str, a: &Value, who: &str) -> Result<Out> {
    let dir = ctx.session.dir.clone();
    let before = store::load(&dir)?.map(|s| s.rev);
    let mut out = match name {
        "search_sounds" => search(a)?,
        "save_sound" => save(&dir, a)?,
        "gather_sounds" => gather(&dir)?,
        other => return Err(anyhow!("no tool {other}")),
    };
    let after = store::load(&dir).ok().flatten().map(|s| s.rev);
    if let (Some(b), Some(af)) = (before, after)
        && b != af
    {
        song::draft::after_change(&dir, b, af, who)?;
        if let Some((d, _)) = song::draft::pending(&dir)?
            && !out.text.contains("Song draft pending")
        {
            out.text.push_str(&format!("\n{}", song::draft::line(&d)));
        }
    }
    Ok(out)
}

fn text(a: &Value, k: &str) -> String {
    a.get(k).and_then(|v| v.as_str()).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// How a track plays an entry.
pub fn usage(e: &Entry) -> String {
    match e.kind.as_str() {
        "kit" => format!("sound: {}{} (notes are its rows)", lib::PREFIX, e.name),
        "sound" => format!("sound: {}{} (notes on row \"hit\")", lib::PREFIX, e.name),
        _ => format!("sound: {}{}", lib::PREFIX, e.name),
    }
}

/// One line for an entry.
pub fn line(e: &Entry) -> String {
    let mut d = e.description.clone();
    if d.chars().count() > 110 {
        d = d.chars().take(107).collect::<String>() + "...";
    }
    let tags = if e.tags.is_empty() { String::new() } else { format!("; {}", e.tags.join(", ")) };
    format!("{}{}@{} ({}{tags}) {d} -- {}", lib::PREFIX, e.name, e.version, e.kind, usage(e))
}

/// Download folders whose name or SOURCE.md matches the words and that no entry names as its source.
fn downloads(words: &str, cat: &lib::Catalog) -> Vec<String> {
    let ws: Vec<String> = words.split_whitespace().map(|w| w.to_lowercase()).collect();
    let mut v = vec![];
    let Ok(rd) = std::fs::read_dir(lib::root().join("downloads")) else { return v };
    let mut ds: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    ds.sort();
    for d in ds {
        let name = d.file_name().unwrap_or_default().to_string_lossy().to_string();
        let src = std::fs::read_to_string(d.join("SOURCE.md")).unwrap_or_default();
        let hay = format!("{name} {src}").to_lowercase();
        if !ws.is_empty() && !ws.iter().any(|w| hay.contains(w.trim_end_matches('s'))) {
            continue;
        }
        let used = cat.names().into_iter().filter(|e| e.source.to_lowercase().contains(&name.to_lowercase())).count();
        let first = src.lines().map(|l| l.trim_start_matches('#').trim()).find(|l| !l.is_empty()).unwrap_or("").to_string();
        v.push(format!("{} ({first}{})", d.display(), if used > 0 { format!("; {used} library sounds come from it") } else { String::new() }));
    }
    v
}

fn search(a: &Value) -> Result<Out> {
    let words = text(a, "words");
    let kind = a.get("kind").and_then(|v| v.as_str()).filter(|k| !k.is_empty());
    if let Some(k) = kind
        && !lib::KINDS.contains(&k)
    {
        bail!("kind is one of {}", lib::KINDS.join(", "));
    }
    let cat = lib::catalog()?;
    let hits = lib::search(&cat, &words, kind);
    let dl = downloads(&words, &cat);
    let mut t = if cat.entries.is_empty() {
        format!("The sound library ({}) is empty. save_sound adds to it.", lib::root().display())
    } else if hits.is_empty() {
        format!("Nothing in the sound library matches '{words}' ({} sounds there). Try fewer or other words, or search_sounds with no words to see them all.", cat.names().len())
    } else {
        let n = hits.len();
        let shown: Vec<String> = hits.iter().take(20).map(line).collect();
        format!("{} sound{} in the library{}:\n{}{}", n, if n == 1 { "" } else { "s" }, if words.is_empty() { String::new() } else { format!(" for '{words}'") }, shown.join("\n"), if n > 20 { format!("\n... and {} more: use more words", n - 20) } else { String::new() })
    };
    if !dl.is_empty() {
        t.push_str(&format!("\nDownloaded files (make a kit or sampler from them with add_kit/add_sampler folder or sfz, then save_sound):\n{}", dl.join("\n")));
    }
    t.push_str("\nA song stores the version it uses, so it keeps sounding the same when an entry gets a new one.");
    let data: Vec<Value> = hits.iter().take(50).map(|e| json!({"name": e.name, "version": e.version, "kind": e.kind, "tags": e.tags, "description": e.description, "source": e.source, "licence": e.licence, "sound": format!("{}{}", lib::PREFIX, e.name)})).collect();
    Ok(Out { text: t, data: Some(json!({"hits": data, "downloads": dl, "root": lib::root()})), ..Default::default() })
}

// ---------------------------------------------------------------- pinning

fn sounds_mut(song: &mut Song) -> Vec<&mut String> {
    let mut v = vec![];
    for t in song.tracks.iter_mut() {
        v.push(&mut t.sound);
        for clips in t.parts.values_mut() {
            for c in clips.iter_mut() {
                if let Clip::Notes(n) = c {
                    v.push(&mut n.sound);
                }
            }
        }
    }
    v
}

/// Every library sound a song plays.
pub fn lib_sounds(song: &Song) -> Vec<String> {
    let mut s = song.clone();
    let mut v: Vec<String> = sounds_mut(&mut s).into_iter().filter(|x| lib::is_lib(x)).map(|x| x.trim().to_string()).collect();
    v.sort();
    v.dedup();
    v
}

/// Turns each bare `lib:<name>` into `lib:<name>@<version>`: the version `old` already plays when it plays one,
/// else the newest. Returns one line per new pin.
pub fn pin(old: Option<&Song>, song: &mut Song) -> Vec<String> {
    let mut had: BTreeMap<String, u32> = BTreeMap::new();
    if let Some(o) = old {
        for s in lib_sounds(o) {
            if let Some((n, Some(v))) = lib::parse(&s) {
                had.insert(n, v);
            }
        }
    }
    let mut lines = vec![];
    for s in sounds_mut(song) {
        let Some((n, None)) = lib::parse(s) else { continue };
        let to = match had.get(&n) {
            Some(v) => Some(format!("{}{n}@{v}", lib::PREFIX)),
            None => lib::pin(s),
        };
        if let Some(to) = to {
            {
                let l = if had.contains_key(&n) {
                    format!("{}{n} is stored as {to}, the version this song already plays.", lib::PREFIX)
                } else {
                    format!("{}{n} is stored as {to}, so it keeps sounding the same when the library gets a newer one.", lib::PREFIX)
                };
                if !lines.contains(&l) {
                    lines.push(l);
                }
            }
            *s = to;
        }
    }
    lines
}

/// After a song is stored: marks its library versions as used (they never change after this).
pub fn mark(dir: &Path, song: &Song) {
    let s = lib_sounds(song);
    if !s.is_empty() {
        let _ = lib::mark_used(&s, dir);
    }
}

// ---------------------------------------------------------------- save_sound

fn save(dir: &Path, a: &Value) -> Result<Out> {
    let from = text(a, "from");
    let name = text(a, "name");
    if from.is_empty() || name.is_empty() {
        bail!("give `from` (kit:<id>, sampler:<id>, custom:<id> or a sound file) and `name`");
    }
    lib::check_name(&name)?;
    let meta = Meta {
        tags: a.get("tags").and_then(|t| t.as_array()).map(|v| v.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_lowercase())).collect()).unwrap_or_default(),
        description: text(a, "description"),
        source: text(a, "source"),
        licence: text(a, "licence"),
    };
    let plib = Library::load(dir);
    let bare = from.split_once(':').map(|(_, b)| b).unwrap_or(&from).to_string();
    let path = PathBuf::from(&from);
    let (e, fresh, old_names) = if from.starts_with("kit:") || (!from.contains(':') && !from.contains('/') && plib.kits.contains_key(&bare)) {
        let k = plib.kits.get(&bare).ok_or_else(|| anyhow!("this project has no kit '{bare}'. Its kits: {}", names(plib.kits.keys())))?;
        let (e, f) = lib::add(&lib::root(), &name, NewDef::Kit(k), Some(dir), meta)?;
        (e, f, vec![format!("kit:{bare}")])
    } else if from.starts_with("sampler:") || (!from.contains(':') && !from.contains('/') && plib.samplers.contains_key(&bare)) {
        let s = plib.samplers.get(&bare).ok_or_else(|| anyhow!("this project has no sampler '{bare}'. Its samplers: {}", names(plib.samplers.keys())))?;
        let (e, f) = lib::add(&lib::root(), &name, NewDef::Sampler(s), Some(dir), meta)?;
        (e, f, vec![format!("sampler:{bare}")])
    } else if from.starts_with(inst::faust::PREFIX) || (!from.contains('/') && inst::faust::current(dir, &bare).is_some()) {
        let v = inst::faust::current(dir, &bare).ok_or_else(|| {
            let have: Vec<String> = inst::faust::entries(dir).into_iter().map(|e| format!("{}{}", inst::faust::PREFIX, e.manifest.id)).collect();
            anyhow!("this project has no instrument '{bare}'.{}", if have.is_empty() { " Make one with create_instrument".to_string() } else { format!(" Its instruments: {}", have.join(", ")) })
        })?;
        let (e, f) = lib::add(&lib::root(), &name, NewDef::Instrument(&inst::faust::version_dir(dir, &bare, v)), None, meta)?;
        (e, f, vec![format!("{}{bare}", inst::faust::PREFIX)])
    } else {
        let p = if path.is_absolute() { path } else { dir.join(&path) };
        if !p.is_file() {
            bail!("'{from}' is not a project kit, sampler or instrument, nor a sound file. Give kit:<id>, sampler:<id>, custom:<id> or a file's path");
        }
        if !matches!(p.extension().and_then(|x| x.to_str()).map(|x| x.to_lowercase()).as_deref(), Some("wav" | "flac")) {
            bail!("save a WAV or FLAC file ({} is not one). add_kit converts other kinds into the project first", p.display());
        }
        let (e, f) = lib::add(&lib::root(), &name, NewDef::Sound(&p), None, meta)?;
        (e, f, vec![])
    };
    let mut t = if fresh { format!("Saved {} to the shared library ({}, {} file{}).", e.id(), e.kind, e.files.len(), if e.files.len() == 1 { "" } else { "s" }) } else { format!("The library's {} already holds exactly this; nothing new was saved.", e.id()) };
    if fresh && e.version > 1 {
        t.push_str(&format!(" Songs that play earlier versions keep them."));
    }
    // Point this song's tracks at it.
    let mut moved = 0;
    if !old_names.is_empty()
        && let Some(old) = store::load(dir)?
    {
        let mut song = old.clone();
        let to = e.id();
        for s in sounds_mut(&mut song) {
            if old_names.iter().any(|o| o == s.trim()) {
                *s = to.clone();
                moved += 1;
            }
        }
        if moved > 0 {
            let saved = store::save(dir, song, &format!("sounds from the library: {to}"))?;
            mark(dir, &saved);
            let tracks: Vec<String> = saved.tracks.iter().filter(|tr| tr.sound == to).map(|tr| tr.name.clone()).collect();
            t.push_str(&format!(" This song now plays it from the library{}: version {}.", if tracks.is_empty() { String::new() } else { format!(" ({})", tracks.join(", ")) }, saved.rev));
        }
    }
    t.push_str(&format!("\nAny song plays it as {}.", usage(&e)));
    Ok(Out { text: t, data: Some(json!({"entry": e, "new": fresh, "repointed": moved})), ..Default::default() })
}

fn names<'a>(k: impl Iterator<Item = &'a String>) -> String {
    let v: Vec<&String> = k.collect();
    if v.is_empty() { "none".into() } else { v.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ") }
}

// ---------------------------------------------------------------- gather_sounds

fn gather(dir: &Path) -> Result<Out> {
    let old = store::load(dir)?.ok_or_else(|| anyhow!("there is no song yet, so there is nothing to gather"))?;
    let used = lib_sounds(&old);
    let mut plib = Library::load(dir);
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    let mut lines = vec![];
    let sounds = dir.join("sounds");
    let store_dir = lib::store_dir();
    let mut copied = 0usize;
    // A file in the library's store (by store: name or path): copied to sounds/<name it came from>-<hash>.<ext>.
    let mut local = |f: &str| -> Result<Option<String>> {
        let src = if let Some(p) = lib::store_file_path(f) { p } else if Path::new(f).starts_with(&store_dir) { Path::new(f).to_path_buf() } else { return Ok(None) };
        let n = src.file_name().unwrap_or_default().to_string_lossy().to_string();
        let label = lib::store_label(&n);
        let stem: String = Path::new(&label).file_stem().and_then(|x| x.to_str()).unwrap_or("sound").chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
        let dst = sounds.join(format!("{stem}-{}", &n[..n.len().min(8)]) + &src.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
        if !dst.exists() {
            if !src.is_file() {
                bail!("{f} is not in the sound library's store, so it cannot be gathered (it plays nothing now)");
            }
            std::fs::create_dir_all(&sounds)?;
            std::fs::copy(&src, &dst).map_err(|er| anyhow!("cannot copy {} into the project: {er}", src.display()))?;
            copied += 1;
        }
        Ok(Some(format!("sounds/{}", dst.file_name().unwrap().to_string_lossy())))
    };
    let mut fix = |f: &mut String| -> Result<()> {
        if let Some(n) = local(f)? {
            *f = n;
        }
        Ok(())
    };
    for s in &used {
        let (e, d) = lib::resolve(s)?;
        let id = local_id(&e, dir, &plib);
        let to = match d {
            Def::Kit(mut k) => {
                k.id = id.clone();
                plib.kits.insert(id.clone(), k);
                format!("kit:{id}")
            }
            Def::Sampler(mut sm) => {
                sm.id = id.clone();
                plib.samplers.insert(id.clone(), sm);
                format!("sampler:{id}")
            }
            Def::Instrument(src) => {
                let v = inst::faust::current(dir, &id).map(|v| v + 1).unwrap_or(1);
                let dst = inst::faust::version_dir(dir, &id, v);
                std::fs::create_dir_all(&dst)?;
                for f in std::fs::read_dir(&src)?.flatten() {
                    if f.path().is_file() {
                        std::fs::copy(f.path(), dst.join(f.file_name()))?;
                    }
                }
                let mut m = inst::faust::read_manifest(&dst)?;
                m.id = id.clone();
                m.accepted = true;
                inst::faust::write_manifest(&dst, &m)?;
                format!("{}{id}", inst::faust::PREFIX)
            }
        };
        lines.push(format!("{} -> {to}", e.id()));
        map.insert(s.clone(), to);
    }
    // Every store file the project's own kits and samplers, and the song's clips, name.
    for k in plib.kits.values_mut() {
        for r in k.rows.values_mut() {
            fix(&mut r.file)?;
            for a in r.alt.iter_mut() {
                fix(a)?;
            }
        }
    }
    for sm in plib.samplers.values_mut() {
        for z in sm.zones.iter_mut() {
            fix(&mut z.file)?;
        }
    }
    let mut song = old.clone();
    for s in sounds_mut(&mut song) {
        if let Some(to) = map.get(s.trim()) {
            *s = to.clone();
        }
    }
    for t in song.tracks.iter_mut() {
        for list in t.parts.values_mut() {
            for c in list.iter_mut() {
                if let song::tracks::Clip::Audio(a) = c {
                    fix(&mut a.file)?;
                }
            }
        }
    }
    drop(fix);
    if lines.is_empty() && copied == 0 && song == old {
        return Ok(Out { text: "This song plays nothing from the shared library; the project already stands on its own.".into(), ..Default::default() });
    }
    plib.save(dir)?;
    let saved = if song != old { Some(store::save(dir, song, "library sounds copied into the project")?) } else { None };
    let mut t = format!("The project now holds every sound it plays ({copied} sound file{} copied in), so it plays the same anywhere", if copied == 1 { "" } else { "s" });
    if let Some(s) = &saved {
        t.push_str(&format!(" (version {})", s.rev));
    }
    t.push('.');
    if !lines.is_empty() {
        t.push_str(&format!("\nLibrary sounds now the project's own:\n{}", lines.join("\n")));
    }
    Ok(Out { text: t, data: Some(json!({"gathered": map, "files": copied, "rev": saved.map(|s| s.rev)})), ..Default::default() })
}

/// A project name for an entry that clashes with nothing already there.
fn local_id(e: &Entry, dir: &Path, plib: &Library) -> String {
    let taken = |id: &str| match e.kind.as_str() {
        "sampler" => plib.samplers.contains_key(id),
        "instrument" => inst::faust::current(dir, id).is_some(),
        _ => plib.kits.contains_key(id),
    };
    let base = format!("{}-v{}", e.name, e.version);
    if !taken(&base) {
        return base;
    }
    (2..).map(|i| format!("{base}-{i}")).find(|c| !taken(c)).unwrap()
}

// ---------------------------------------------------------------- list_sounds, the CLI

/// The library's part of list_sounds: one line, or nothing when there is no library.
pub fn list_line() -> Option<String> {
    let cat = lib::catalog().ok()?;
    let n = cat.names().len();
    if n == 0 {
        return None;
    }
    let mut k: BTreeMap<&str, usize> = BTreeMap::new();
    for e in cat.names() {
        *k.entry(e.kind.as_str()).or_default() += 1;
    }
    let parts: Vec<String> = k.iter().map(|(k, n)| format!("{n} {k}{}", if *n == 1 { "" } else { "s" })).collect();
    Some(format!("Shared library: {n} more sounds ({}) any song can play as lib:<name>. search_sounds finds them.", parts.join(", ")))
}

/// `sj library [path | search WORDS | migrate]`.
pub fn cli(args: &[String]) -> Result<String> {
    match args.first().map(|s| s.as_str()) {
        Some("path") => Ok(lib::root().display().to_string()),
        Some("migrate") => {
            let r = lib::root();
            let lines = lib::migrate(&r)?;
            Ok(format!("{}\n{}", r.display(), lines.join("\n")))
        }
        Some("search") | None => {
            let words = args.iter().skip(1).cloned().collect::<Vec<_>>().join(" ");
            Ok(search(&json!({"words": words}))?.text)
        }
        Some("adopt") => {
            let check = args.iter().any(|a| a == "--check");
            let dirs: Vec<&String> = args.iter().skip(1).filter(|a| *a != "--check").collect();
            if dirs.is_empty() {
                bail!("sj library adopt PROJECT [--check]: name the project folder");
            }
            Ok(dirs.iter().map(|d| crate::adopt::adopt(Path::new(d.as_str()), check)).collect::<Result<Vec<_>>>()?.join("\n\n"))
        }
        Some("unused") => crate::adopt::unused(),
        Some(other) => bail!("sj library: '{other}' is not something it does. Try: sj library, sj library path, sj library search WORDS, sj library migrate, sj library adopt PROJECT [--check], sj library unused"),
    }
}
