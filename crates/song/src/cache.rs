//! Caches live outside the project folder, so a project holds only what the person made:
//! `~/Library/Caches/SuperJam/<project name>-<id>/` (`SJ_CACHE` moves the root; with `SJ_DATA` set,
//! as in tests, it is `$SJ_DATA/cache/projects`). Render pieces, stems and automatic renders go there. All
//! projects together are kept under one cap, removing the files used longest ago.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Most bytes kept in all projects' caches together.
pub const CAP: u64 = 3 << 30;

/// The folder all project caches are under.
pub fn root() -> PathBuf {
    if let Some(d) = std::env::var_os("SJ_CACHE") {
        return PathBuf::from(d);
    }
    if let Some(d) = std::env::var_os("SJ_DATA") {
        return PathBuf::from(d).join("cache").join("projects");
    }
    match std::env::var_os("HOME") {
        Some(h) => PathBuf::from(h).join("Library/Caches/SuperJam"),
        None => std::env::temp_dir().join("SuperJam-cache"),
    }
}

/// FNV-1a, stable across builds, so a project keeps its cache folder.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

/// The cache folder of one project (named by the project and its place on disk). Not created; once it exists it
/// holds `project.txt`, the project's path, so `prune` can remove the folder when the project is gone.
pub fn project_dir(project: &Path) -> PathBuf {
    let d = project_dir_of(project);
    note_project(&d, project);
    d
}

/// The file in a project's cache folder naming the project it belongs to.
const PROJECT_NOTE: &str = "project.txt";

fn note_project(d: &Path, project: &Path) {
    static NOTED: std::sync::Mutex<Option<std::collections::HashSet<PathBuf>>> = std::sync::Mutex::new(None);
    if !d.is_dir() {
        return;
    }
    let mut g = NOTED.lock().unwrap_or_else(|e| e.into_inner());
    if g.get_or_insert_with(Default::default).insert(d.to_path_buf()) {
        let note = d.join(PROJECT_NOTE);
        if !note.exists() {
            let full = std::fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf());
            let _ = std::fs::write(note, full.to_string_lossy().as_bytes());
        }
    }
}

fn project_dir_of(project: &Path) -> PathBuf {
    let full = std::fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf());
    let name: String = full
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("project")
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .take(40)
        .collect();
    root().join(format!("{name}-{:08x}", fnv(full.to_string_lossy().as_bytes()) as u32))
}

/// Where automatic renders of a project go.
pub fn renders_dir(project: &Path) -> PathBuf {
    project_dir(project).join("renders")
}

/// Keeps every cache together under `CAP`, after removing the caches of projects that are gone.
pub fn prune() {
    let r = root();
    drop_orphans(&r, std::time::Duration::from_secs(3600));
    prune_dir(&r, CAP);
}

/// Removes the cache folders under `root` whose project no longer exists, and those of projects in the temporary
/// folder (tests, scratch copies) not used for `stale`. Folders without a `project.txt` (from before it was
/// written) are left to the cap. Returns how many went.
pub fn drop_orphans(root: &Path, stale: std::time::Duration) -> usize {
    let Ok(rd) = std::fs::read_dir(root) else { return 0 };
    let tmp: Vec<PathBuf> = [std::env::temp_dir(), PathBuf::from("/private/tmp"), PathBuf::from("/tmp")]
        .into_iter()
        .flat_map(|t| [std::fs::canonicalize(&t).unwrap_or_else(|_| t.clone()), t])
        .collect();
    let mut gone = 0;
    for e in rd.flatten() {
        let d = e.path();
        let Ok(text) = std::fs::read_to_string(d.join(PROJECT_NOTE)) else { continue };
        let project = PathBuf::from(text.trim());
        let orphan = !project.exists()
            || tmp.iter().any(|t| project.starts_with(t)) && newest(&d).and_then(|t| t.elapsed().ok()).is_some_and(|age| age > stale);
        if orphan && std::fs::remove_dir_all(&d).is_ok() {
            gone += 1;
        }
    }
    gone
}

/// When anything in `dir` was last changed.
fn newest(dir: &Path) -> Option<SystemTime> {
    let (mut files, mut dirs) = (vec![], vec![]);
    walk(dir, &mut files, &mut dirs);
    files.iter().map(|f| f.0).max()
}

/// Keeps the files under `dir` (any depth) under `cap` bytes, removing the ones changed longest
/// ago first; empty folders left behind go too. Renders (in a `renders` folder) go only after every
/// piece and stem: an agent named them to listen to, and their number is kept small anyway. Returns
/// the bytes kept.
pub fn prune_dir(dir: &Path, cap: u64) -> u64 {
    let mut files: Vec<(SystemTime, u64, PathBuf)> = vec![];
    let mut dirs = vec![];
    walk(dir, &mut files, &mut dirs);
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    if total <= cap {
        return total;
    }
    // A render's stems (renders/<name>-stems/*.wav) count as the render: they are written while the song
    // renders, before this runs, and must not go before older pieces.
    let in_renders = |d: Option<&Path>| d.and_then(|d| d.file_name()).is_some_and(|n| n == "renders");
    let render = |p: &Path| in_renders(p.parent()) || in_renders(p.parent().and_then(|d| d.parent()));
    files.sort_by_key(|f| (render(&f.2), f.0));
    // The note naming a cache folder's project is tiny and must stay while the folder does.
    files.retain(|f| f.2.file_name().is_none_or(|n| n != PROJECT_NOTE));
    for (_, len, p) in files {
        if total <= cap {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            total -= len;
        }
    }
    // Deepest first; remove_dir only removes empty ones.
    dirs.sort_by_key(|d: &PathBuf| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        let _ = std::fs::remove_dir(d);
    }
    total
}

fn walk(dir: &Path, files: &mut Vec<(SystemTime, u64, PathBuf)>, dirs: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.is_dir() {
            dirs.push(e.path());
            walk(&e.path(), files, dirs);
        } else if m.is_file() {
            files.push((m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len(), e.path()));
        }
    }
}

/// Removes the caches an older SuperJam kept inside the project folder (`tmp/`, `cache/`, and
/// `renders/`, whose exports move to `exports/` first). Returns the bytes freed.
/// (A folder of work in progress in `tmp/` younger than an hour stays.)
pub fn tidy_project(project: &Path) -> u64 {
    let mut freed = 0;
    let renders = project.join("renders");
    if let Ok(rd) = std::fs::read_dir(&renders) {
        let exports = project.join("exports");
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if (n.starts_with("export-") || n.starts_with("stem-")) && e.path().is_file() && std::fs::create_dir_all(&exports).is_ok() {
                let to = exports.join(&n);
                if !to.exists() {
                    let _ = std::fs::rename(e.path(), to);
                }
            }
        }
    }
    let gone = |d: &Path| -> u64 {
        let mut files = vec![];
        walk(d, &mut files, &mut vec![]);
        if d.is_file() {
            let n = d.metadata().map(|m| m.len()).unwrap_or(0);
            return if std::fs::remove_file(d).is_ok() { n } else { 0 };
        }
        if std::fs::remove_dir_all(d).is_ok() { files.iter().map(|f| f.1).sum() } else { 0 }
    };
    for sub in ["cache", "renders", "tmp/pieces"] {
        let d = project.join(sub);
        if d.is_dir() {
            freed += gone(&d);
        }
    }
    // Other things in tmp/ are work in progress (a block being built): only old ones go.
    let tmp = project.join("tmp");
    if let Ok(rd) = std::fs::read_dir(&tmp) {
        let hour_ago = SystemTime::now() - std::time::Duration::from_secs(3600);
        for e in rd.flatten() {
            if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < hour_ago) {
                freed += gone(&e.path());
            }
        }
        let _ = std::fs::remove_dir(&tmp);
    }
    freed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_of_projects_that_are_gone_are_removed() {
        let root = scratch("orphans");
        let live = scratch("orphans-live-project");
        for (name, project) in [("gone", root.join("no-such.sj")), ("here", live.clone())] {
            let d = root.join(name);
            std::fs::create_dir_all(d.join("pieces")).unwrap();
            std::fs::write(d.join("pieces/a.bin"), [0u8; 64]).unwrap();
            std::fs::write(d.join(PROJECT_NOTE), project.to_string_lossy().as_bytes()).unwrap();
        }
        // A folder from before the note was written is left to the cap.
        std::fs::create_dir_all(root.join("old")).unwrap();
        assert_eq!(drop_orphans(&root, std::time::Duration::from_secs(3600)), 1);
        assert!(!root.join("gone").exists() && root.join("here").exists() && root.join("old").exists());
        // A project in the temporary folder whose cache was not used for a while goes too.
        assert_eq!(drop_orphans(&root, std::time::Duration::ZERO), 1);
        assert!(!root.join("here").exists());
        // The cap never takes the note itself.
        let d = root.join("capped");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(PROJECT_NOTE), live.to_string_lossy().as_bytes()).unwrap();
        std::fs::write(d.join("big.bin"), vec![0u8; 4096]).unwrap();
        prune_dir(&root, 10);
        assert!(d.join(PROJECT_NOTE).exists() && !d.join("big.bin").exists());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&live);
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sj-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_cap_removes_the_files_used_longest_ago() {
        let d = scratch("cap");
        let t0 = SystemTime::now() - std::time::Duration::from_secs(1000);
        for (i, sub) in ["a", "b/c", "a", "b"].iter().enumerate() {
            let p = d.join(sub).join(format!("{i}.bin"));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, vec![0u8; 1000]).unwrap();
            std::fs::File::options().write(true).open(&p).unwrap().set_modified(t0 + std::time::Duration::from_secs(i as u64 * 10)).unwrap();
        }
        assert_eq!(prune_dir(&d, 5000), 4000, "under the cap nothing goes");
        assert_eq!(prune_dir(&d, 2500), 2000);
        assert!(!d.join("a/0.bin").exists() && !d.join("b/c/1.bin").exists(), "the oldest two went");
        assert!(d.join("a/2.bin").exists() && d.join("b/3.bin").exists());
        assert!(!d.join("b/c").exists(), "an emptied folder goes");
        // A render outlasts newer pieces.
        let r = d.join("p/renders/check.wav");
        std::fs::create_dir_all(r.parent().unwrap()).unwrap();
        std::fs::write(&r, vec![0u8; 1000]).unwrap();
        std::fs::File::options().write(true).open(&r).unwrap().set_modified(t0).unwrap();
        assert_eq!(prune_dir(&d, 2000), 2000);
        assert!(r.exists() && d.join("b/3.bin").exists() && !d.join("a/2.bin").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn tidying_keeps_exports_and_removes_caches() {
        let d = scratch("tidy").join("P.sj");
        for f in ["renders/export-3-1.wav", "renders/check-1.wav", "tmp/pieces/x.bin", "cache/stems/b/k.bin", "sounds/a.flac"] {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), b"x").unwrap();
        }
        assert_eq!(tidy_project(&d), 3);
        assert!(d.join("exports/export-3-1.wav").exists());
        assert!(d.join("sounds/a.flac").exists());
        for gone in ["renders", "tmp", "cache"] {
            assert!(!d.join(gone).exists(), "{gone}");
        }
        assert_ne!(project_dir(&d), project_dir(&d.with_file_name("Q.sj")));
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }
}
