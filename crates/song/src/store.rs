//! The song in the session folder: every saved version is kept as
//! `song-<rev>.json`; `song.json` is the current one and points at its parent,
//! so undo walks back.

use crate::model::Song;
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

pub fn version_path(dir: &Path, rev: u64) -> PathBuf {
    dir.join(format!("song-{rev}.json"))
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
    let mut s: Song = serde_json::from_str(&text).with_context(|| format!("{} cannot be read", p.display()))?;
    s.dir = Some(dir.to_path_buf());
    // Takes saved before the played tempo was kept were played at their section's tempo.
    s.fill_played_bpm();
    Ok(Some(s))
}

fn latest(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_prefix("song-")).and_then(|n| n.strip_suffix(".json")).and_then(|n| n.parse::<u64>().ok()))
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0)
}

fn write_atomic(p: &Path, text: &str) -> Result<()> {
    let tmp = p.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, p)?;
    Ok(())
}

/// Saves a new version; returns it with its new rev.
pub fn save(dir: &Path, mut song: Song, note: &str) -> Result<Song> {
    song.check()?;
    std::fs::create_dir_all(dir)?;
    let parent = load(dir)?.map(|s| s.rev).unwrap_or(0);
    song.rev = latest(dir) + 1;
    song.parent = parent;
    song.note = note.to_string();
    let text = serde_json::to_string_pretty(&song)?;
    write_atomic(&version_path(dir, song.rev), &text)?;
    write_atomic(&current_path(dir), &text)?;
    song.dir = Some(dir.to_path_buf());
    Ok(song)
}

/// Writes a version file without making it the current song (the accepted
/// version moves along this way). Returns its rev.
pub fn write_version(dir: &Path, mut song: Song, note: &str) -> Result<u64> {
    song.rev = latest(dir) + 1;
    song.note = note.to_string();
    write_atomic(&version_path(dir, song.rev), &serde_json::to_string_pretty(&song)?)?;
    Ok(song.rev)
}

/// Goes back to the version before the current one.
pub fn undo(dir: &Path) -> Result<Song> {
    let Some(cur) = load(dir)? else { bail!("there is no song yet, so nothing to undo") };
    if cur.parent == 0 {
        bail!("version {} is the first one; there is nothing before it", cur.rev);
    }
    let text = std::fs::read_to_string(version_path(dir, cur.parent)).with_context(|| format!("version {} is missing", cur.parent))?;
    write_atomic(&current_path(dir), &text)?;
    let mut s: Song = serde_json::from_str(&text)?;
    s.dir = Some(dir.to_path_buf());
    // Takes saved before the played tempo was kept were played at their section's tempo.
    s.fill_played_bpm();
    Ok(s)
}

/// Goes to any kept version.
pub fn restore(dir: &Path, rev: u64) -> Result<Song> {
    let text = std::fs::read_to_string(version_path(dir, rev)).with_context(|| format!("there is no version {rev}"))?;
    write_atomic(&current_path(dir), &text)?;
    let mut s: Song = serde_json::from_str(&text)?;
    s.dir = Some(dir.to_path_buf());
    // Takes saved before the played tempo was kept were played at their section's tempo.
    s.fill_played_bpm();
    Ok(s)
}
