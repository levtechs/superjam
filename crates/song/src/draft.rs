//! Song drafts: which version of the song the human last agreed to. Kept in
//! `accepted-song.json` beside `song.json` (not inside the versioned song).
//! A change by anyone but "human" leaves the song as a draft: the new version
//! plays, the accepted one is remembered. A human change on a song with no
//! pending draft moves the accepted version along; on top of a pending draft
//! it keeps the draft pending.

use crate::model::Song;
use crate::store;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Accepted {
    /// The accepted song version (0: nothing accepted yet).
    pub rev: u64,
    /// Who made the pending changes (the last caller other than the human).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join("accepted-song.json")
}

/// The stored accepted version, if one was ever stored.
pub fn load(dir: &Path) -> Option<Accepted> {
    std::fs::read_to_string(path(dir)).ok().and_then(|t| serde_json::from_str(&t).ok())
}

fn save(dir: &Path, a: &Accepted) -> Result<()> {
    let p = path(dir);
    let tmp = p.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, serde_json::to_string_pretty(a)?)?;
    std::fs::rename(&tmp, &p)?;
    Ok(())
}

/// Records a song change from version `before` (0: there was no song) to
/// `after`, made by `who`. A session from before drafts existed counts its
/// song as accepted up to the change.
pub fn after_change(dir: &Path, before: u64, after: u64, who: &str) -> Result<()> {
    let mut acc = load(dir).unwrap_or(Accepted { rev: before, by: None });
    let pending = acc.rev != before;
    if who == "human" {
        if !pending {
            acc.rev = after;
            acc.by = None;
        } else if let Some(rev) = rebase(dir, acc.rev, before, after)? {
            acc.rev = rev;
        }
    } else {
        acc.by = Some(who.to_string());
    }
    if acc.rev == after {
        acc.by = None;
    }
    save(dir, &acc)
}

fn read_version(dir: &Path, rev: u64) -> Option<Song> {
    if rev == 0 {
        return None;
    }
    std::fs::read_to_string(store::version_path(dir, rev)).ok().and_then(|t| serde_json::from_str(&t).ok())
}

/// The song without its version bookkeeping, for comparing.
fn bare(s: &Song) -> Value {
    let mut v = val(s);
    if let Some(o) = v.as_object_mut() {
        for k in ["rev", "parent", "note"] {
            o.remove(k);
        }
    }
    v
}

/// A human change on top of a pending draft is kept at once: what the person
/// changed (in sections the accepted song has, and the song's title, key,
/// style, seed, ending and order when its sections are all there) is copied
/// into the accepted song, saved as a version of its own. Returns the rev the
/// accepted record should point at, or None when nothing carries over.
fn rebase(dir: &Path, accepted: u64, before: u64, after: u64) -> Result<Option<u64>> {
    let (Some(mut acc), Some(b), Some(a)) = (read_version(dir, accepted), read_version(dir, before), read_version(dir, after)) else { return Ok(None) };
    let mut moved = false;
    for sec in &a.sections {
        let human = b.section(&sec.id).map(|o| val(o) != val(sec)).unwrap_or(false);
        if human {
            if let Some(slot) = acc.sections.iter_mut().find(|x| x.id == sec.id) {
                *slot = sec.clone();
                moved = true;
            }
        }
    }
    if b.title != a.title {
        acc.title = a.title.clone();
        moved = true;
    }
    if b.key != a.key {
        acc.key = a.key.clone();
        moved = true;
    }
    if b.style != a.style {
        acc.style = a.style.clone();
        moved = true;
    }
    if b.seed != a.seed {
        acc.seed = a.seed;
        moved = true;
    }
    if b.ending != a.ending {
        acc.ending = a.ending.clone();
        moved = true;
    }
    if b.order != a.order && a.order.iter().all(|id| acc.section(id).is_some()) {
        acc.order = a.order.clone();
        moved = true;
    }
    if !moved {
        return Ok(None);
    }
    if bare(&acc) == bare(&a) {
        return Ok(Some(after));
    }
    Ok(Some(store::write_version(dir, acc, &format!("accepted version {accepted} with the human's change (version {after})"))?))
}

/// The current version becomes the accepted one; returns (accepted before, now).
pub fn accept(dir: &Path) -> Result<(u64, u64)> {
    let Some(cur) = store::load(dir)? else { bail!("there is no song yet, so nothing to accept") };
    let old = load(dir).map(|a| a.rev).unwrap_or(cur.rev);
    save(dir, &Accepted { rev: cur.rev, by: None })?;
    Ok((old, cur.rev))
}

/// Goes back to the accepted version, saved as a new version so `undo_song`
/// brings the draft back. Returns (the draft's rev, the new song).
pub fn reject(dir: &Path) -> Result<(u64, Song)> {
    let Some(cur) = store::load(dir)? else { bail!("there is no song yet, so nothing to reject") };
    let Some(acc) = load(dir).filter(|a| a.rev != cur.rev) else {
        bail!("version {} is the accepted one; there is no draft to reject (undo_song steps back through versions)", cur.rev)
    };
    if acc.rev == 0 {
        bail!("nothing was accepted yet, so there is no version to go back to; undo_song steps back, accept_song keeps this one");
    }
    let text = std::fs::read_to_string(store::version_path(dir, acc.rev)).with_context(|| format!("the accepted version {} is missing", acc.rev))?;
    let old: Song = serde_json::from_str(&text)?;
    let back = store::save(dir, old, &format!("rejected the draft (version {}), back to the accepted version {}", cur.rev, acc.rev))?;
    save(dir, &Accepted { rev: back.rev, by: None })?;
    Ok((cur.rev, back))
}

fn val<T: Serialize>(x: &T) -> Value {
    serde_json::to_value(x).unwrap_or(Value::Null)
}

/// Short plain lines saying how `new` differs from `old`.
pub fn changes(old: &Song, new: &Song) -> Vec<String> {
    let mut out = vec![];
    for (what, a, b) in [("title", val(&old.title), val(&new.title)), ("key", val(&old.key), val(&new.key)), ("style", val(&old.style), val(&new.style)), ("seed", val(&old.seed), val(&new.seed)), ("ending", val(&old.ending), val(&new.ending))] {
        if a != b {
            out.push(format!("song {what} changed"));
        }
    }
    for s in &new.sections {
        let Some(o) = old.section(&s.id) else {
            out.push(format!("{} added", s.id));
            continue;
        };
        let mut what: Vec<String> = vec![];
        if o.bars != s.bars || o.meter != s.meter {
            what.push("length".into());
        }
        if o.tempo != s.tempo {
            what.push("tempo".into());
        }
        if o.chords != s.chords {
            what.push("chords".into());
        }
        if val(&o.drums) != val(&s.drums) {
            what.push(if s.drums.is_none() { "drums removed".into() } else if o.drums.is_none() { "drums added".into() } else { "drums".into() });
        }
        if val(&o.bass) != val(&s.bass) {
            what.push(if s.bass.is_none() { "bass removed".into() } else if o.bass.is_none() { "bass added".into() } else { "bass".into() });
        }
        for k in o.parts.keys().chain(s.parts.keys().filter(|k| !o.parts.contains_key(*k))) {
            match (o.parts.get(k), s.parts.get(k)) {
                (Some(a), Some(b)) if val(a) != val(b) => what.push(k.clone()),
                (Some(_), None) => what.push(format!("{k} removed")),
                (None, Some(_)) => what.push(format!("{k} added")),
                _ => {}
            }
        }
        if val(&o.takes) != val(&s.takes) {
            what.push("takes".into());
        }
        if what.is_empty() && val(o) != val(s) {
            what.push("details".into());
        }
        if !what.is_empty() {
            // "drums changed", "drums added": the plain word gets "changed".
            let words: Vec<String> = what.iter().map(|w| if w.contains(' ') { w.clone() } else { format!("{w} changed") }).collect();
            out.push(format!("{}: {}", s.id, words.join(", ")));
        }
    }
    for o in &old.sections {
        if new.section(&o.id).is_none() {
            out.push(format!("{} removed", o.id));
        }
    }
    if old.order != new.order {
        out.push("order changed".into());
    }
    out
}

/// Section ids that differ from the accepted version (new sections included).
pub fn changed_sections(old: &Song, new: &Song) -> Vec<String> {
    new.sections.iter().filter(|s| old.section(&s.id).map(|o| val(o) != val(*s)).unwrap_or(true)).map(|s| s.id.clone()).collect()
}

/// The pending draft, if there is one, with the accepted song:
/// `{accepted_rev, rev, by, changes}`.
pub fn pending(dir: &Path) -> Result<Option<(Value, Option<Song>)>> {
    let Some(cur) = store::load(dir)? else { return Ok(None) };
    let Some(acc) = load(dir) else { return Ok(None) };
    if acc.rev == cur.rev {
        return Ok(None);
    }
    let old: Option<Song> = if acc.rev == 0 { None } else { std::fs::read_to_string(store::version_path(dir, acc.rev)).ok().and_then(|t| serde_json::from_str(&t).ok()) };
    let changes = match &old {
        Some(o) => changes(o, &cur),
        None => vec!["the whole song is new (nothing accepted yet)".to_string()],
    };
    Ok(Some((json!({"accepted_rev": acc.rev, "rev": cur.rev, "by": acc.by, "changes": changes}), old)))
}

/// One line for a pending draft, for text answers.
pub fn line(d: &Value) -> String {
    let ch: Vec<&str> = d["changes"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
    format!(
        "Song draft pending: version {} by {} is playing; the human last accepted version {}. Changes: {}. The human decides (accept_song keeps it, reject_song goes back).",
        d["rev"],
        d["by"].as_str().unwrap_or("someone"),
        d["accepted_rev"],
        if ch.is_empty() { "no change to the music".to_string() } else { ch.join("; ") }
    )
}
