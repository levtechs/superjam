//! The Groove MIDI Dataset's `info.csv`, and where things live on disk.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    /// e.g. "drummer1/eval_session/1"
    pub id: String,
    pub drummer: String,
    pub session: String,
    /// Top-level style, e.g. "funk".
    pub style: String,
    /// Full style with sub-style, e.g. "funk/purdieshuffle" (or "funk").
    pub full_style: String,
    pub bpm: f64,
    pub fill: bool,
    pub meter: (u8, u8),
    /// MIDI path relative to the dataset folder.
    pub midi: String,
    pub duration: f64,
    /// "train", "validation" or "test" (the dataset's own split).
    pub split: String,
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

/// SuperJam's own copy of the groove library, or the older app's copy when SuperJam has none yet.
pub fn default_groove_dir() -> PathBuf {
    let own = home().join("Library/Application Support/superjam/grooves/groove");
    if own.join("info.csv").exists() {
        return own;
    }
    home().join("Library/Application Support/lupe/patterns/core-grooves/groove")
}

pub fn default_cache_dir() -> PathBuf {
    home().join("Library/Application Support/superjam/cache")
}

pub fn default_testdata_dir() -> PathBuf {
    home().join("Library/Application Support/superjam/testdata/human-drums")
}

pub fn default_kit_root() -> PathBuf {
    home().join("Library/Application Support/superjam/kits/naked-drums/Wilkinson Audio/Naked Drums")
}

/// Strips sub-style labels that are really groove numbers ("soul/groove3").
fn clean_style(s: &str) -> String {
    match s.split_once('/') {
        Some((top, sub)) if sub.starts_with("groove") => top.to_string(),
        _ => s.to_string(),
    }
}

pub fn read_info(dir: &Path) -> Result<Vec<Entry>> {
    let text = std::fs::read_to_string(dir.join("info.csv")).with_context(|| format!("no info.csv in {}", dir.display()))?;
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.trim().split(',').collect();
        if f.len() < 11 {
            continue;
        }
        let full = clean_style(f[3]);
        let style = full.split('/').next().unwrap_or("").to_string();
        let meter = f[6].split_once('-').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).unwrap_or((4, 4));
        out.push(Entry {
            id: f[2].to_string(),
            drummer: f[0].to_string(),
            session: f[1].to_string(),
            style,
            full_style: full,
            bpm: f[4].parse().unwrap_or(120.0),
            fill: f[5] == "fill",
            meter,
            midi: f[7].to_string(),
            duration: f[9].parse().unwrap_or(0.0),
            split: f[10].to_string(),
        });
    }
    Ok(out)
}
