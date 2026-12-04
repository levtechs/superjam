//! Which projects the start page lists. Projects in the projects folder are listed unless the
//! person unlisted them. Projects anywhere else (made by an agent or by `sj` with a folder named)
//! start unlisted, until the person opens one in the window or lists it.
//! Kept in `listing.json` beside the projects folder.

use crate::session::{Project, home, project_name, projects, projects_dir};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Default, Serialize, Deserialize)]
struct Lists {
    /// Projects outside the projects folder that the person listed or opened.
    #[serde(default)]
    listed: Vec<PathBuf>,
    /// Projects the person unlisted, and projects made outside the window.
    #[serde(default)]
    unlisted: Vec<PathBuf>,
}

fn file() -> PathBuf {
    home().join("listing.json")
}

fn load() -> Lists {
    std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save(l: &Lists) {
    let _ = std::fs::create_dir_all(home());
    let tmp = home().join(format!("listing.json.tmp{}", std::process::id()));
    if let Ok(text) = serde_json::to_string_pretty(l)
        && std::fs::write(&tmp, text).is_ok()
    {
        let _ = std::fs::rename(&tmp, file());
    }
}

/// The same folder always gives the same path, however it was named.
fn key(dir: &Path) -> PathBuf {
    std::fs::canonicalize(dir).unwrap_or_else(|_| std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf()))
}

fn inside(dir: &Path) -> bool {
    key(dir).parent() == Some(key(&projects_dir()).as_path())
}

fn tidy(l: &mut Lists) {
    l.listed.retain(|p| p.is_dir());
    l.unlisted.retain(|p| p.is_dir());
    l.listed.dedup();
    l.unlisted.dedup();
}

/// Notes a project folder an agent or `sj` opened by name. One the start page has never seen
/// goes under Unlisted. Scratch folders (tests) are left out.
pub fn noted(dir: &Path) {
    if dir.extension().is_none_or(|e| e != "sj") || !dir.is_dir() || inside(dir) {
        return;
    }
    if scratch(dir) {
        return;
    }
    let k = key(dir);
    let mut l = load();
    if l.listed.contains(&k) || l.unlisted.contains(&k) {
        return;
    }
    l.unlisted.insert(0, k);
    tidy(&mut l);
    save(&l);
}

/// The window opened this project: it is listed from now on. Projects in the temporary folder
/// (tests, scratch runs) are never listed.
pub fn opened(dir: &Path) {
    if !scratch(dir) {
        set_listed(dir, true);
    }
}

/// A project in the temporary folder: a test's or a scratch run's, never the person's.
fn scratch(dir: &Path) -> bool {
    let k = key(dir);
    k.starts_with(key(&std::env::temp_dir())) || k.starts_with("/private/tmp") || k.starts_with("/tmp")
}

/// Lists or unlists a project.
pub fn set_listed(dir: &Path, on: bool) {
    let k = key(dir);
    let mut l = load();
    let before = (l.listed.first().cloned(), l.listed.len(), l.unlisted.len());
    l.listed.retain(|p| p != &k);
    l.unlisted.retain(|p| p != &k);
    if on {
        if !inside(dir) {
            l.listed.insert(0, k);
        }
    } else {
        l.unlisted.insert(0, k);
    }
    tidy(&mut l);
    if before != (l.listed.first().cloned(), l.listed.len(), l.unlisted.len()) || !on {
        save(&l);
    }
}

/// Forgets a project made outside the projects folder (the folder itself is kept).
/// Returns false for one inside the projects folder: that one can only be unlisted.
pub fn forget(dir: &Path) -> bool {
    if inside(dir) {
        return false;
    }
    let k = key(dir);
    let mut l = load();
    l.listed.retain(|p| p != &k);
    l.unlisted.retain(|p| p != &k);
    tidy(&mut l);
    save(&l);
    true
}

/// A project folder was renamed: keep it where it was listed.
pub fn renamed(from: &Path, to: &Path) {
    // The old folder is gone, so only its parent can be resolved.
    let f = match (from.parent(), from.file_name()) {
        (Some(p), Some(n)) => key(p).join(n),
        _ => key(from),
    };
    let (fk, t) = (key(from), key(to));
    let mut l = load();
    let mut changed = false;
    for p in l.listed.iter_mut().chain(l.unlisted.iter_mut()) {
        if *p == f || *p == fk {
            *p = t.clone();
            changed = true;
        }
    }
    if changed {
        save(&l);
    }
}

/// True when the project was made outside the projects folder.
pub fn outside(dir: &Path) -> bool {
    !inside(dir)
}

/// The projects the start page lists and the unlisted ones, each the most recently changed first.
pub fn split() -> (Vec<Project>, Vec<Project>) {
    let l = load();
    let mut listed = Vec::new();
    let mut unlisted = Vec::new();
    for p in projects() {
        if l.unlisted.contains(&key(&p.dir)) {
            unlisted.push(p);
        } else {
            listed.push(p);
        }
    }
    for (list, out) in [(&l.listed, &mut listed), (&l.unlisted, &mut unlisted)] {
        for dir in list {
            if !dir.is_dir() || inside(dir) {
                continue;
            }
            out.push(Project { name: project_name(dir), dir: dir.clone(), changed: changed(dir) });
        }
    }
    listed.sort_by(|a, b| b.changed.cmp(&a.changed));
    unlisted.sort_by(|a, b| b.changed.cmp(&a.changed));
    (listed, unlisted)
}

fn changed(dir: &Path) -> std::time::SystemTime {
    ["state.json", "song.json", "ideas.json"]
        .iter()
        .filter_map(|f| std::fs::metadata(dir.join(f)).and_then(|m| m.modified()).ok())
        .max()
        .or_else(|| std::fs::metadata(dir).and_then(|m| m.modified()).ok())
        .unwrap_or(std::time::UNIX_EPOCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outside_projects_start_unlisted_and_move_when_listed() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp/listing-test");
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        std::fs::create_dir_all(home.join("projects/Mine.sj")).unwrap();
        let out = root.join("elsewhere/Agent Song.sj");
        std::fs::create_dir_all(&out).unwrap();
        // SAFETY: the only test in this crate that sets SJ_PROJECTS; the rest never read it.
        unsafe { std::env::set_var("SJ_PROJECTS", &home) };

        noted(&out);
        noted(&home.join("projects/Mine.sj"));
        let (l, u) = split();
        assert_eq!(l.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Mine"]);
        assert_eq!(u.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Agent Song"]);

        opened(&out);
        set_listed(&home.join("projects/Mine.sj"), false);
        let (l, u) = split();
        assert_eq!(l.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Agent Song"]);
        assert_eq!(u.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Mine"]);
        // Opening an agent's project again later does not unlist it.
        noted(&out);
        assert_eq!(split().0.len(), 1);

        let to = crate::session::rename_project(&out, "Song 1").unwrap();
        renamed(&out, &to);
        assert_eq!(split().0[0].name, "Song 1");
        assert!(!forget(&home.join("projects/Mine.sj")));
        assert!(forget(&to));
        assert!(split().0.is_empty());
        unsafe { std::env::remove_var("SJ_PROJECTS") };
    }
}
