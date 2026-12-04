//! The song in the session folder: every saved version is kept, gzipped, as
//! `song-<rev>.json.gz` (older projects have plain `song-<rev>.json`; both are
//! read); `song.json` is the current one and points at its parent, so undo
//! walks back. This module is the only reader and writer of version files.

use crate::model::Song;
use anyhow::{Context, Result, bail};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Where a new version `rev` is written (gzipped).
pub fn version_path(dir: &Path, rev: u64) -> PathBuf {
    dir.join(format!("song-{rev}.json.gz"))
}

fn plain_version_path(dir: &Path, rev: u64) -> PathBuf {
    dir.join(format!("song-{rev}.json"))
}

/// The file holding version `rev`, in either form, if it exists.
pub fn version_file(dir: &Path, rev: u64) -> Option<PathBuf> {
    [version_path(dir, rev), plain_version_path(dir, rev)].into_iter().find(|p| p.exists())
}

/// The JSON text of version `rev`, from either form.
pub fn read_version_text(dir: &Path, rev: u64) -> Result<String> {
    let gz = version_path(dir, rev);
    if gz.exists() {
        let mut text = String::new();
        flate2::read::GzDecoder::new(std::fs::File::open(&gz)?).read_to_string(&mut text).with_context(|| format!("{} cannot be read", gz.display()))?;
        return Ok(text);
    }
    std::fs::read_to_string(plain_version_path(dir, rev)).with_context(|| format!("there is no version {rev}"))
}

/// Version `rev` as a song (without `dir` set), or None if it is missing or unreadable.
pub fn read_version(dir: &Path, rev: u64) -> Option<Song> {
    read_version_text(dir, rev).ok().and_then(|t| serde_json::from_str::<Song>(&t).ok()).map(|mut s| {
        s.upgrade();
        s
    })
}

/// The revs of every kept version, in either form, oldest first.
pub fn versions(dir: &Path) -> Vec<u64> {
    let mut revs: Vec<u64> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).filter_map(|e| e.file_name().to_str().and_then(rev_of)).collect())
        .unwrap_or_default();
    revs.sort_unstable();
    revs.dedup();
    revs
}

fn rev_of(name: &str) -> Option<u64> {
    let n = name.strip_prefix("song-")?;
    n.strip_suffix(".json.gz").or_else(|| n.strip_suffix(".json"))?.parse().ok()
}

pub fn current_path(dir: &Path) -> PathBuf {
    dir.join("song.json")
}

/// The current song, or None if none was written yet.
pub fn load(dir: &Path) -> Result<Option<Song>> {
    let p = current_path(dir);
    if !p.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&p)?;
    let s: Song = serde_json::from_str(&text).with_context(|| format!("{} cannot be read", p.display()))?;
    Ok(Some(finish(dir, s)))
}

fn finish(dir: &Path, mut s: Song) -> Song {
    s.dir = Some(dir.to_path_buf());
    s.upgrade();
    // Takes saved before the played tempo was kept were played at their section's tempo.
    s.fill_played_bpm();
    s
}

fn latest(dir: &Path) -> u64 {
    versions(dir).last().copied().unwrap_or(0)
}

fn write_atomic(p: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = p.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, p)?;
    Ok(())
}

fn write_version_text(dir: &Path, rev: u64, text: &str) -> Result<()> {
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(text.as_bytes())?;
    write_atomic(&version_path(dir, rev), &gz.finish()?)
}

/// Saves a new version; returns it with its new rev.
pub fn save(dir: &Path, song: Song, note: &str) -> Result<Song> {
    // While an agent's call runs, the person's own edits keep their value (see `edits`).
    let mut song = crate::edits::filter(dir, song)?;
    if let Some(same) = crate::edits::unchanged(dir, &song) {
        return Ok(same);
    }
    song.check()?;
    std::fs::create_dir_all(dir)?;
    let parent = load(dir)?.map(|s| s.rev).unwrap_or(0);
    song.rev = latest(dir) + 1;
    song.parent = parent;
    song.note = note.to_string();
    let text = serde_json::to_string_pretty(&song)?;
    write_version_text(dir, song.rev, &text)?;
    write_atomic(&current_path(dir), text.as_bytes())?;
    song.dir = Some(dir.to_path_buf());
    Ok(song)
}

/// Writes a version file without making it the current song (the accepted
/// version moves along this way). Returns its rev.
pub fn write_version(dir: &Path, mut song: Song, note: &str) -> Result<u64> {
    song.rev = latest(dir) + 1;
    song.note = note.to_string();
    write_version_text(dir, song.rev, &serde_json::to_string_pretty(&song)?)?;
    Ok(song.rev)
}

/// Goes back to the version before the current one.
pub fn undo(dir: &Path) -> Result<Song> {
    let Some(cur) = load(dir)? else { bail!("there is no song yet, so nothing to undo") };
    if cur.parent == 0 {
        bail!("version {} is the first one; there is nothing before it", cur.rev);
    }
    let text = read_version_text(dir, cur.parent).with_context(|| format!("version {} is missing", cur.parent))?;
    write_atomic(&current_path(dir), text.as_bytes())?;
    Ok(finish(dir, serde_json::from_str(&text)?))
}

/// Goes to any kept version.
pub fn restore(dir: &Path, rev: u64) -> Result<Song> {
    let text = read_version_text(dir, rev)?;
    write_atomic(&current_path(dir), text.as_bytes())?;
    Ok(finish(dir, serde_json::from_str(&text)?))
}

/// Gzips the plain `song-<rev>.json` versions of an older project. Each is
/// checked by reading it back before the plain file goes. Returns how many.
pub fn compress_old_versions(dir: &Path) -> usize {
    let mut n = 0;
    for rev in versions(dir) {
        let plain = plain_version_path(dir, rev);
        if !plain.exists() {
            continue;
        }
        if version_path(dir, rev).exists() {
            // Both forms: keep the gzipped one only if it reads back the same.
            if read_version_text(dir, rev).ok() == std::fs::read_to_string(&plain).ok() {
                let _ = std::fs::remove_file(&plain);
            }
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&plain) else { continue };
        if write_version_text(dir, rev, &text).is_ok() && read_version_text(dir, rev).ok().as_deref() == Some(text.as_str()) {
            let _ = std::fs::remove_file(&plain);
            n += 1;
        } else {
            let _ = std::fs::remove_file(version_path(dir, rev));
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sj-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn versions_round_trip_gz_and_plain() {
        let d = scratch("rt");
        let mut s = Song::default();
        s.title = "one".into();
        let a = save(&d, s.clone(), "first").unwrap();
        assert!(version_path(&d, a.rev).exists(), "new versions are gzipped");
        assert!(!plain_version_path(&d, a.rev).exists());
        s.title = "two".into();
        let b = save(&d, s.clone(), "second").unwrap();
        assert_eq!(read_version(&d, a.rev).unwrap().title, "one");
        assert_eq!(undo(&d).unwrap().title, "one");
        assert_eq!(restore(&d, b.rev).unwrap().title, "two");

        // An older project's plain version is read, numbered and then gzipped.
        let mut old = Song::default();
        old.title = "plain".into();
        old.rev = 9;
        std::fs::write(plain_version_path(&d, 9), serde_json::to_string_pretty(&old).unwrap()).unwrap();
        assert_eq!(versions(&d), vec![1, 2, 9]);
        assert_eq!(read_version(&d, 9).unwrap().title, "plain");
        assert_eq!(save(&d, s.clone(), "third").unwrap().rev, 10);
        assert_eq!(compress_old_versions(&d), 1);
        assert!(!plain_version_path(&d, 9).exists());
        assert_eq!(restore(&d, 9).unwrap().title, "plain");
        let _ = std::fs::remove_dir_all(&d);
    }
}
