//! `sj library adopt PROJECT [--check]`: a project's own sound files move into the shared library's store, and
//! `sj library unused`: store files no known song plays.
//!
//! Adopting repoints the current song and the project's library.json to `store:` names as one new song version,
//! and writes `adopted.json` (old name -> store name), so older versions that still name `sounds/...` keep
//! playing once `sounds/` is gone. Recorded takes (`takes/`), renders and exports stay in the project.

use crate::convert::Conv;
use anyhow::{Result, anyhow, bail};
use serde_json::Value;
use song::library as lib;
use song::model::Song;
use song::store;
use song::tracks::{Clip, Library, resolve_file};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

/// Every sound file name a song's clips give.
fn song_files(song: &mut Song, f: &mut dyn FnMut(&mut String)) {
    // Band-lane takes: the person's own recordings live in the project's takes/ folder and stay there
    // (`movable`); a take that is a file elsewhere (an agent's rendered part) moves like any other sound.
    for sec in song.sections.iter_mut() {
        for t in sec.takes.iter_mut() {
            f(&mut t.file);
        }
    }
    for t in song.tracks.iter_mut() {
        for list in t.parts.values_mut() {
            for c in list.iter_mut() {
                if let Clip::Audio(a) = c {
                    f(&mut a.file);
                }
            }
        }
    }
}

/// Every sound file name a library's kits and samplers give.
fn lib_files(l: &mut Library, f: &mut dyn FnMut(&mut String)) {
    for k in l.kits.values_mut() {
        for r in k.rows.values_mut() {
            f(&mut r.file);
            for a in r.alt.iter_mut() {
                f(a);
            }
        }
    }
    for s in l.samplers.values_mut() {
        for z in s.zones.iter_mut() {
            f(&mut z.file);
        }
    }
}

/// Whether a project file named this stays in the project (takes and what the project made itself).
fn stays(rel: &Path) -> bool {
    matches!(rel.components().next(), Some(Component::Normal(c)) if ["takes", "exports", "renders", "programs"].contains(&&*c.to_string_lossy()))
}

/// Whether `f` is a sound the store should hold: a project file other than a take, or a file outside the project
/// and the library.
fn movable(project: &Path, f: &str) -> bool {
    if f.is_empty() || f.starts_with(lib::STORE) || lib::is_lib(f) {
        return false;
    }
    let p = Path::new(f);
    if p.is_relative() {
        return !stays(p);
    }
    if p.starts_with(lib::root()) {
        return false;
    }
    match p.strip_prefix(project) {
        Ok(rel) => !stays(rel),
        Err(_) => true,
    }
}

/// Bytes under a folder (files counted once each, links not followed).
pub fn size(dir: &Path) -> u64 {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                n += size(&e.path());
            } else if m.is_file() {
                n += m.len();
            }
        }
    }
    n
}

pub fn mb(b: u64) -> String {
    if b >= 10 << 20 { format!("{:.0} MB", b as f64 / 1048576.0) } else { format!("{:.1} MB", b as f64 / 1048576.0) }
}

fn store_listing() -> BTreeMap<String, u64> {
    std::fs::read_dir(lib::store_dir())
        .map(|rd| {
            rd.flatten()
                .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
                .filter_map(|e| Some((e.file_name().to_string_lossy().into_owned(), e.metadata().ok()?.len())))
                .collect()
        })
        .unwrap_or_default()
}

/// Loudness per section and per track and the peaks, from render_song's data: (what, value).
fn levels(d: &Value) -> Vec<(String, f64)> {
    let mut out = vec![];
    for s in d["sections"].as_array().into_iter().flatten() {
        let id = s["section"].as_str().unwrap_or("?");
        for k in ["lufs", "peak_db"] {
            if let Some(v) = s["measures"][k].as_f64() {
                out.push((format!("{id} {k}"), v));
            }
        }
    }
    for t in d["tracks"].as_array().into_iter().flatten() {
        let name = t["name"].as_str().unwrap_or("?");
        if let Some(v) = t["peak_db"].as_f64() {
            out.push((format!("{name} peak_db"), v));
        }
        for s in t["sections"].as_array().into_iter().flatten() {
            if let Some(v) = s["lufs"].as_f64() {
                out.push((format!("{name} in {} (time {})", s["section"].as_str().unwrap_or("?"), s["nth"].as_u64().unwrap_or(0) + 1), v));
            }
        }
    }
    out
}

fn render(project: &Path) -> Result<Vec<(String, f64)>> {
    let mut ctx = crate::ctx::Ctx::new(crate::session::Session::open(Some(project.to_path_buf()))?);
    let o = crate::tools::call(&mut ctx, "render_song", &serde_json::json!({"as": "library"}), None);
    if o.is_error {
        bail!("render_song failed: {}", o.text);
    }
    Ok(levels(&o.data.unwrap_or_default()))
}

/// Differences above `tol` dB between two renders, as lines.
fn differ(a: &[(String, f64)], b: &[(String, f64)], tol: f64) -> Vec<String> {
    let bm: BTreeMap<&str, f64> = b.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let mut out = vec![];
    for (k, v) in a {
        match bm.get(k.as_str()) {
            None => out.push(format!("{k}: {v:.1} before, missing after")),
            Some(w) if !(v.is_finite() && w.is_finite()) => {
                if v.is_finite() != w.is_finite() {
                    out.push(format!("{k}: {v:.1} before, {w:.1} after"))
                }
            }
            Some(w) if (v - w).abs() > tol => out.push(format!("{k}: {v:.2} before, {w:.2} after")),
            _ => {}
        }
    }
    if b.len() != a.len() {
        out.push(format!("{} measurements before, {} after", a.len(), b.len()));
    }
    out
}

pub fn adopt(project: &Path, check: bool) -> Result<String> {
    let project = std::path::absolute(project)?;
    if !project.join("song.json").is_file() && !Library::path(&project).is_file() {
        bail!("{} has no song and no library.json: nothing to adopt", project.display());
    }
    let before_size = size(&project);
    let store_before = store_listing();
    // Every name any version, the current song and library.json give.
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut take = |f: &mut String| {
        names.insert(f.clone());
    };
    let current = store::load(&project)?;
    if let Some(mut s) = current.clone() {
        song_files(&mut s, &mut take);
    }
    for rev in store::versions(&project) {
        if let Some(mut s) = store::read_version(&project, rev) {
            song_files(&mut s, &mut take);
        }
    }
    let mut plib = Library::load(&project);
    lib_files(&mut plib, &mut take);
    let names: Vec<String> = names.into_iter().filter(|f| movable(&project, f)).collect();
    if names.is_empty() {
        return Ok(format!("{}: every sound it plays is already in the library or is a recorded take; nothing to adopt ({}).", project.display(), mb(before_size)));
    }

    let first = if check {
        eprintln!("rendering the song as it is ({} sound files to adopt)...", names.len());
        Some(render(&project)?)
    } else {
        None
    };

    // Into the store.
    let mut conv = Conv::new(&project);
    let mut map: BTreeMap<String, String> = lib::load_adopted(&project);
    let mut missing = vec![];
    for f in &names {
        let src = resolve_file(Some(&project), f);
        if !src.is_file() {
            missing.push(f.clone());
            continue;
        }
        let n = if src.starts_with(lib::store_dir()) {
            src.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| anyhow!("{f}: no file name"))?
        } else {
            conv.store(&src)?
        };
        map.insert(f.clone(), format!("{}{n}", lib::STORE));
    }
    conv.save_index();
    drop(conv);
    let text = serde_json::to_string_pretty(&map)?;
    let tmp = lib::adopted_path(&project).with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, lib::adopted_path(&project))?;

    // Repoint the current song (one version) and library.json.
    let mut fix = |f: &mut String| {
        if let Some(n) = map.get(f.as_str()) {
            *f = n.clone();
        }
    };
    lib_files(&mut plib, &mut fix);
    plib.save(&project)?;
    let mut new_rev = None;
    if let Some(old) = current.clone() {
        let mut s = old.clone();
        song_files(&mut s, &mut fix);
        if s != old {
            let acc = song::draft::load(&project);
            let note = "its sound files now come from the shared sound library";
            let saved = if acc.as_ref().is_none_or(|a| a.rev == old.rev) {
                // Nothing waiting for the person: the same music, so it is kept at once.
                song::draft::keep(&project, s, note)?
            } else {
                let saved = store::save(&project, s, note)?;
                song::draft::after_change(&project, old.rev, saved.rev, "library")?;
                saved
            };
            new_rev = Some(saved.rev);
        }
    }

    let mut out = vec![format!("{}: {} sound file{} now come from the shared sound library{}.", project.display(), map.len(), if map.len() == 1 { "" } else { "s" }, new_rev.map(|r| format!(" (song version {r}; Undo goes back)")).unwrap_or_default())];
    if !missing.is_empty() {
        out.push(format!("Not found, so left as they are ({}): {}", missing.len(), missing.iter().take(8).cloned().collect::<Vec<_>>().join(", ")));
    }

    // Check: render again with sounds/ out of the way, and remove it only when nothing moved.
    let sounds = project.join("sounds");
    let mut removed = false;
    if let Some(a) = first {
        let aside = project.join(".sounds-adopting");
        let hid = sounds.is_dir() && std::fs::rename(&sounds, &aside).is_ok();
        eprintln!("rendering it again from the library...");
        let b = render(&project);
        let diffs = match &b {
            Ok(b) => differ(&a, b, 0.1),
            Err(e) => vec![e.to_string()],
        };
        if diffs.is_empty() {
            out.push(format!("Checked: {} measurements (loudness per section and per track, peaks) are the same within 0.1 dB.", a.len()));
            if hid {
                std::fs::remove_dir_all(&aside)?;
                removed = true;
            }
        } else {
            if hid {
                std::fs::rename(&aside, &sounds)?;
            }
            out.push(format!("The two renders differ, so sounds/ stays ({} differences):\n  {}", diffs.len(), diffs.iter().take(12).cloned().collect::<Vec<_>>().join("\n  ")));
        }
    } else if sounds.is_dir() {
        out.push("sounds/ is still there: run again with --check to render before and after and remove it when they match.".into());
    }

    let after_store = store_listing();
    let gained: u64 = after_store.iter().filter(|(k, _)| !store_before.contains_key(*k)).map(|(_, v)| v).sum();
    let new_files = after_store.keys().filter(|k| !store_before.contains_key(*k)).count();
    let after_size = size(&project);
    out.push(format!(
        "Sizes: project {} before, {} now{}; the store gained {} ({new_files} new file{}; the rest it held already).",
        mb(before_size),
        mb(after_size),
        if removed || !sounds.is_dir() { String::new() } else { format!(" ({} of it in sounds/)", mb(size(&sounds))) },
        mb(gained),
        if new_files == 1 { "" } else { "s" }
    ));
    Ok(out.join("\n"))
}

/// The projects SuperJam knows of: listed and unlisted, the projects folder, and ~/projects/**.sj.
fn known_projects() -> Vec<PathBuf> {
    let mut out: BTreeSet<PathBuf> = BTreeSet::new();
    let (a, b) = crate::listing::split();
    out.extend(a.into_iter().chain(b).map(|p| p.dir));
    out.extend(crate::session::projects().into_iter().map(|p| p.dir));
    fn walk(d: &Path, depth: u32, out: &mut BTreeSet<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            if p.extension().is_some_and(|x| x == "sj") {
                out.insert(p);
            } else if depth > 0 && !e.file_name().to_string_lossy().starts_with('.') {
                walk(&p, depth - 1, out);
            }
        }
    }
    if let Some(h) = std::env::var_os("HOME") {
        walk(&Path::new(&h).join("projects"), 4, &mut out);
    }
    out.into_iter().filter(|p| p.is_dir()).collect()
}

/// Store names a text names (`store:<name>` or a path into the store).
fn names_in(text: &str, store: &str, out: &mut BTreeSet<String>) {
    for pre in [lib::STORE, store] {
        let mut rest = text;
        while let Some(i) = rest.find(pre) {
            rest = &rest[i + pre.len()..];
            let n: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '.').collect();
            if !n.is_empty() {
                out.insert(n);
            }
        }
    }
}

pub fn unused() -> Result<String> {
    let all = store_listing();
    let store = format!("{}/", lib::store_dir().display());
    let mut used: BTreeSet<String> = BTreeSet::new();
    let projects = known_projects();
    for p in &projects {
        let mut texts = vec![];
        for f in ["song.json", "library.json", "adopted.json"] {
            if let Ok(t) = std::fs::read_to_string(p.join(f)) {
                texts.push(t);
            }
        }
        for rev in store::versions(p) {
            if let Ok(t) = store::read_version_text(p, rev) {
                texts.push(t);
            }
        }
        for t in &texts {
            names_in(t, &store, &mut used);
        }
    }
    if let Ok(cat) = lib::Catalog::load(&lib::root()) {
        for e in &cat.entries {
            used.extend(e.files.iter().cloned());
        }
    }
    let idx = lib::StoreIndex::load(&lib::root());
    let free: Vec<(&String, &u64)> = all.iter().filter(|(k, _)| !used.contains(*k)).collect();
    let total: u64 = free.iter().map(|(_, v)| **v).sum();
    let mut t = format!("The store holds {} files ({}); {} projects and the library's entries were read.\n", all.len(), mb(all.values().sum()), projects.len());
    if free.is_empty() {
        t.push_str("Every store file is played by a song or a library entry.");
        return Ok(t);
    }
    t.push_str(&format!("{} file{} no known song or entry plays ({}). Nothing was deleted:\n", free.len(), if free.len() == 1 { "" } else { "s" }, mb(total)));
    for (k, v) in &free {
        let label = idx.names.get(*k).map(|n| format!("  ({n})")).unwrap_or_default();
        t.push_str(&format!("  {k}  {}{label}\n", mb(**v)));
    }
    Ok(t)
}
