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
        if !pending || acc.rev == 0 {
            // No draft, or a draft on a song nothing was kept of yet: the person is working on this song now,
            // so it is theirs as it is (there is nothing older to go back to or to compare with).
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

/// The window opened this project: a song nothing was kept of yet (an agent made it before the person looked)
/// becomes the person's starting point, so what agents change next is a draft against it rather than against an
/// empty song. Returns true when it did.
pub fn adopt(dir: &Path) -> Result<bool> {
    let Some(cur) = store::load(dir)? else { return Ok(false) };
    if load(dir).is_some_and(|a| a.rev != 0) {
        return Ok(false);
    }
    save(dir, &Accepted { rev: cur.rev, by: None })?;
    Ok(true)
}

/// What an agent's change left alone because the person had edited it themselves (`edits::filter`), for the window
/// to say so: the version it was in, who sent it, and the paths.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct KeptTheirs {
    pub rev: u64,
    pub by: String,
    /// Paths the person had edited themselves.
    pub paths: Vec<String>,
    /// Paths the person had left out of this agent's earlier draft (not edits of theirs).
    #[serde(default)]
    pub left_out: Vec<String>,
}

/// Where the notes of what the guard kept from an agent's re-send are (the window watches it).
pub fn kept_path(dir: &Path) -> PathBuf {
    dir.join("kept-theirs.json")
}

pub fn note_kept(dir: &Path, k: &KeptTheirs) {
    let p = kept_path(dir);
    let tmp = p.with_extension(format!("tmp{}", std::process::id()));
    if std::fs::write(&tmp, serde_json::to_string(k).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
}

/// The last note of edits kept for the person, if any.
pub fn kept_notes(dir: &Path) -> Option<KeptTheirs> {
    std::fs::read(kept_path(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

fn read_version(dir: &Path, rev: u64) -> Option<Song> {
    if rev == 0 {
        return None;
    }
    store::read_version(dir, rev)
}

/// One stored version of the song (None for 0 or a missing one).
pub fn version(dir: &Path, rev: u64) -> Option<Song> {
    read_version(dir, rev)
}

/// Saves `song` (the person's kept song with chosen parts of the draft) as a new version and makes it the accepted
/// one: what of the draft wasn't chosen is dropped. `undo_song` brings the draft back.
pub fn keep(dir: &Path, song: Song, note: &str) -> Result<Song> {
    let s = store::save(dir, song, note)?;
    save(dir, &Accepted { rev: s.rev, by: None })?;
    Ok(s)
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

/// A human change on top of a pending draft is kept at once: exactly what the person changed (path by path, see
/// `edits`: a setting, one track's clips in one section, a curve, a section's chords, ...) is copied into the
/// accepted song, saved as a version of its own. The rest of the draft stays a draft. Returns the rev the accepted
/// record should point at, or None when nothing carries over.
fn rebase(dir: &Path, accepted: u64, before: u64, after: u64) -> Result<Option<u64>> {
    let (Some(acc), Some(b), Some(a)) = (read_version(dir, accepted), read_version(dir, before), read_version(dir, after)) else { return Ok(None) };
    let keys = crate::edits::changed(&crate::edits::flat(&b), &crate::edits::flat(&a));
    if keys.is_empty() {
        return Ok(None);
    }
    let mut acc = crate::edits::take(&acc, &a, &keys)?;
    // What points at sections the kept song doesn't have stays in the draft.
    let ids: std::collections::BTreeSet<String> = acc.sections.iter().map(|s| s.id.clone()).collect();
    acc.order.retain(|o| ids.contains(o));
    for t in acc.tracks.iter_mut() {
        t.parts.retain(|k, _| ids.contains(k));
        t.curves.retain(|k, _| ids.contains(k));
    }
    if acc.check().is_err() {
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
    let old = store::read_version(dir, acc.rev).with_context(|| format!("the accepted version {} is missing", acc.rev))?;
    let back = store::save(dir, old, &format!("rejected the draft (version {}), back to the accepted version {}", cur.rev, acc.rev))?;
    // Who made the draft stays on record, so that taking this back (Undo) shows the same name on the card.
    save(dir, &Accepted { rev: back.rev, by: acc.by.clone() })?;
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
    // Free tracks (by id) and buses, one line each.
    for t in &new.tracks {
        match old.tracks.iter().find(|x| x.id == t.id) {
            None => out.push(format!("track {} added", t.name)),
            Some(o) if o != t => {
                let mut secs: Vec<&String> = t.parts.keys().chain(t.curves.keys()).chain(o.parts.keys()).chain(o.curves.keys()).filter(|k| val(&o.parts.get(*k)) != val(&t.parts.get(*k)) || val(&o.curves.get(*k)) != val(&t.curves.get(*k))).collect();
                secs.sort();
                secs.dedup();
                let name = if o.name != t.name { format!("{} (was {})", t.name, o.name) } else { t.name.clone() };
                if secs.is_empty() {
                    out.push(format!("track {name} settings changed"));
                } else {
                    out.push(format!("track {name}: {} changed", secs.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
                }
            }
            _ => {}
        }
    }
    for o in &old.tracks {
        if !new.tracks.iter().any(|x| x.id == o.id) {
            out.push(format!("track {} removed", o.name));
        }
    }
    for b in &new.buses {
        match old.buses.iter().find(|x| x.name == b.name) {
            None => out.push(format!("bus {} added", b.name)),
            Some(o) if o != b => out.push(format!("bus {} changed", b.name)),
            _ => {}
        }
    }
    for o in &old.buses {
        if !new.buses.iter().any(|x| x.name == o.name) {
            out.push(format!("bus {} removed", o.name));
        }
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
    let old: Option<Song> = if acc.rev == 0 { None } else { store::read_version(dir, acc.rev) };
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
        "Song draft pending: version {} by {} is playing; the human last accepted version {}. Changes: {}. The human decides: accept_song keeps it all, reject_song goes back, review_draft lists it part by part and keep_draft with paths keeps only those parts.",
        d["rev"],
        d["by"].as_str().unwrap_or("someone"),
        d["accepted_rev"],
        if ch.is_empty() { "no change to the music".to_string() } else { ch.join("; ") }
    )
}
