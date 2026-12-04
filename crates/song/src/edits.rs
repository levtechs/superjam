//! Who changed which part of the song last, and keeping the person's edits when an agent changes the song.
//!
//! The song is read as flat paths, each with its JSON value:
//!
//! ```text
//! song.<field>                        a song-wide setting (title, key, order, ...)
//! section:<id>                        the section is there
//! section:<id>.<field>                one of its settings or band parts (chords, tempo, drums, takes, ...)
//! track:<name>                        the track is there
//! track:<name>.<field>                one of its settings (sound, level_db, fx, sends, duck, ...)
//! track:<name>/<section>              its clips in that section (one path for all of them)
//! track:<name>/<section>/curve:<p>    one of its curves in that section
//! bus:<name>, bus:<name>.<field>      a bus and its settings
//! ```
//!
//! Fields added to the model later show up as paths by themselves. `edits.json` in the project keeps the last author
//! of each path and the version each agent last saw. While an agent's call runs (`begin` .. `end`), every song save
//! goes through `filter`: a path the person ("human") edited last keeps the person's value unless the call named it in
//! `over`. Decisions (keeping, rejecting or undoing a draft) are recorded too but protect nothing.

use crate::model::Song;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const HUMAN: &str = "human";

/// Callers that are the person: their edits are the protected ones, and they get no news.
pub fn is_person(who: &str) -> bool {
    who == HUMAN || who == "window"
}

/// What a path points at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Song(String),
    Section(String, Option<String>),
    Track(String, TrackPart),
    Bus(String, Option<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackPart {
    Here,
    Field(String),
    Clips(String),
    Curve(String, String),
}

impl Key {
    pub fn path(&self) -> String {
        match self {
            Key::Song(f) => format!("song.{f}"),
            Key::Section(id, None) => format!("section:{id}"),
            Key::Section(id, Some(f)) => format!("section:{id}.{f}"),
            Key::Track(n, TrackPart::Here) => format!("track:{n}"),
            Key::Track(n, TrackPart::Field(f)) => format!("track:{n}.{f}"),
            Key::Track(n, TrackPart::Clips(s)) => format!("track:{n}/{s}"),
            Key::Track(n, TrackPart::Curve(s, p)) => format!("track:{n}/{s}/curve:{p}"),
            Key::Bus(n, None) => format!("bus:{n}"),
            Key::Bus(n, Some(f)) => format!("bus:{n}.{f}"),
        }
    }

    /// The path of the part of the draft review this lands in (`review_draft`'s paths).
    pub fn review_path(&self) -> String {
        match self {
            Key::Song(_) => "song".into(),
            Key::Section(id, _) => format!("section:{id}"),
            Key::Track(n, TrackPart::Clips(s)) | Key::Track(n, TrackPart::Curve(s, _)) => format!("track:{n}/{s}"),
            Key::Track(n, _) => format!("track:{n}"),
            Key::Bus(n, _) => format!("bus:{n}"),
        }
    }

    fn here(&self) -> bool {
        matches!(self, Key::Section(_, None) | Key::Track(_, TrackPart::Here) | Key::Bus(_, None))
    }
}

/// path -> (what it points at, its value)
pub type Flat = BTreeMap<String, (Key, Value)>;

fn put_flat(out: &mut Flat, k: Key, v: Value) {
    out.insert(k.path(), (k, v));
}

/// The song as flat paths (see the module notes).
pub fn flat(song: &Song) -> Flat {
    flat_value(&serde_json::to_value(song).unwrap_or(Value::Null))
}

pub fn flat_value(v: &Value) -> Flat {
    let mut out = Flat::new();
    let Some(o) = v.as_object() else { return out };
    for (k, x) in o {
        match k.as_str() {
            "rev" | "parent" | "note" => {}
            "sections" => {
                for s in x.as_array().into_iter().flatten() {
                    let Some(id) = s.get("id").and_then(|i| i.as_str()) else { continue };
                    put_flat(&mut out, Key::Section(id.into(), None), Value::Bool(true));
                    for (f, y) in s.as_object().into_iter().flatten() {
                        if f != "id" {
                            put_flat(&mut out, Key::Section(id.into(), Some(f.clone())), y.clone());
                        }
                    }
                }
            }
            "tracks" => {
                for t in x.as_array().into_iter().flatten() {
                    let Some(n) = t.get("name").and_then(|i| i.as_str()) else { continue };
                    put_flat(&mut out, Key::Track(n.into(), TrackPart::Here), Value::Bool(true));
                    for (f, y) in t.as_object().into_iter().flatten() {
                        match f.as_str() {
                            "id" | "name" => {}
                            "parts" => {
                                for (sec, clips) in y.as_object().into_iter().flatten() {
                                    put_flat(&mut out, Key::Track(n.into(), TrackPart::Clips(sec.clone())), clips.clone());
                                }
                            }
                            "curves" => {
                                for (sec, cs) in y.as_object().into_iter().flatten() {
                                    for c in cs.as_array().into_iter().flatten() {
                                        if let Some(p) = c.get("param").and_then(|p| p.as_str()) {
                                            put_flat(&mut out, Key::Track(n.into(), TrackPart::Curve(sec.clone(), p.into())), c.clone());
                                        }
                                    }
                                }
                            }
                            _ => put_flat(&mut out, Key::Track(n.into(), TrackPart::Field(f.clone())), y.clone()),
                        }
                    }
                }
            }
            "buses" => {
                for b in x.as_array().into_iter().flatten() {
                    let Some(n) = b.get("name").and_then(|i| i.as_str()) else { continue };
                    put_flat(&mut out, Key::Bus(n.into(), None), Value::Bool(true));
                    for (f, y) in b.as_object().into_iter().flatten() {
                        if f != "name" {
                            put_flat(&mut out, Key::Bus(n.into(), Some(f.clone())), y.clone());
                        }
                    }
                }
            }
            _ => put_flat(&mut out, Key::Song(k.clone()), x.clone()),
        }
    }
    out
}

/// The paths whose value differs between two flat songs (a path missing on one side counts), "here" paths first.
pub fn changed(a: &Flat, b: &Flat) -> Vec<Key> {
    let paths: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    let mut out: Vec<Key> = vec![];
    for p in paths {
        let (x, y) = (a.get(p), b.get(p));
        if x.map(|e| &e.1) != y.map(|e| &e.1) {
            out.push(x.or(y).unwrap().0.clone());
        }
    }
    out.sort_by_key(|k| !k.here());
    out
}

// ---- writing paths into a song ----

fn arr<'a>(v: &'a mut Value, field: &str) -> &'a mut Vec<Value> {
    if !v.get(field).is_some_and(|x| x.is_array()) {
        v[field] = Value::Array(vec![]);
    }
    v[field].as_array_mut().unwrap()
}

fn find_in(list: &[Value], field: &str, want: &str) -> Option<usize> {
    list.iter().position(|x| x.get(field).and_then(|y| y.as_str()) == Some(want))
}

fn set_field(o: &mut Value, f: &str, val: Option<&Value>) {
    if let Some(m) = o.as_object_mut() {
        match val {
            Some(x) => {
                m.insert(f.to_string(), x.clone());
            }
            None => {
                m.remove(f);
            }
        }
    }
}

/// A free track id not used in `list`.
fn free_track_id(list: &[Value]) -> String {
    let used: BTreeSet<&str> = list.iter().filter_map(|t| t.get("id").and_then(|i| i.as_str())).collect();
    (1..).map(|n| format!("t{n}")).find(|id| !used.contains(id.as_str())).unwrap()
}

/// Makes sure the container a path lives in is there in `v`, taking it from `src` (a track without its clips and
/// curves: those come path by path). Returns its index, or None when `src` doesn't have it either.
fn container(v: &mut Value, src: &Value, list: &str, field: &str, name: &str) -> Option<usize> {
    if let Some(i) = find_in(arr(v, list), field, name) {
        return Some(i);
    }
    let from = src.get(list).and_then(|l| l.as_array())?;
    let si = find_in(from, field, name)?;
    let mut x = from[si].clone();
    if list == "tracks" {
        set_field(&mut x, "parts", None);
        set_field(&mut x, "curves", None);
        let l = arr(v, "tracks");
        let id = x.get("id").and_then(|i| i.as_str()).map(String::from);
        if id.as_deref().is_none_or(|id| find_in(l, "id", id).is_some()) {
            x["id"] = Value::String(free_track_id(l));
        }
    }
    let l = arr(v, list);
    let at = si.min(l.len());
    l.insert(at, x);
    Some(at)
}

/// Writes one path of `src` (its value `val`, None when `src` has no such path) into `v`.
fn put(v: &mut Value, src: &Value, key: &Key, val: Option<&Value>) {
    match key {
        Key::Song(f) => set_field(v, f, val),
        Key::Section(id, None) | Key::Bus(id, None) | Key::Track(id, TrackPart::Here) => {
            let (list, field) = match key {
                Key::Section(..) => ("sections", "id"),
                Key::Bus(..) => ("buses", "name"),
                _ => ("tracks", "name"),
            };
            if val.is_some() {
                container(v, src, list, field, id);
            } else {
                let l = arr(v, list);
                if let Some(i) = find_in(l, field, id) {
                    l.remove(i);
                }
            }
        }
        Key::Section(id, Some(f)) | Key::Bus(id, Some(f)) => {
            let (list, field) = if matches!(key, Key::Section(..)) { ("sections", "id") } else { ("buses", "name") };
            if let Some(i) = container(v, src, list, field, id) {
                set_field(&mut arr(v, list)[i], f, val);
            }
        }
        Key::Track(n, part) => {
            let Some(i) = container(v, src, "tracks", "name", n) else { return };
            let t = &mut arr(v, "tracks")[i];
            match part {
                TrackPart::Here => {}
                TrackPart::Field(f) => set_field(t, f, val),
                TrackPart::Clips(sec) => {
                    if !t.get("parts").is_some_and(|p| p.is_object()) {
                        t["parts"] = Value::Object(Map::new());
                    }
                    set_field(&mut t["parts"], sec, val);
                }
                TrackPart::Curve(sec, p) => {
                    if !t.get("curves").is_some_and(|c| c.is_object()) {
                        t["curves"] = Value::Object(Map::new());
                    }
                    let curves = &mut t["curves"];
                    let list = arr(curves, sec);
                    let at = find_in(list, "param", p);
                    match (val, at) {
                        (Some(x), Some(i)) => list[i] = x.clone(),
                        (Some(x), None) => list.push(x.clone()),
                        (None, Some(i)) => {
                            list.remove(i);
                        }
                        (None, None) => {}
                    }
                    if list.is_empty() {
                        set_field(curves, sec, None);
                    }
                }
            }
        }
    }
}

/// `target` with the given paths taken from `src` (a path `src` doesn't have is removed). Keeps target's version
/// numbers.
pub fn take(target: &Song, src: &Song, keys: &[Key]) -> Result<Song> {
    let mut v = serde_json::to_value(target)?;
    let s = serde_json::to_value(src)?;
    let fs = flat_value(&s);
    let mut keys = keys.to_vec();
    keys.sort_by_key(|k| !k.here());
    for k in &keys {
        put(&mut v, &s, k, fs.get(&k.path()).map(|e| &e.1));
    }
    serde_json::from_value(v).context("the song did not read back after taking parts over")
}

// ---- describing a change in words ----

fn events(v: &Value) -> (usize, usize, usize) {
    let (mut notes, mut hits, mut audio) = (0, 0, 0);
    for c in v.as_array().into_iter().flatten() {
        if c.get("kind").and_then(|k| k.as_str()) == Some("audio") {
            audio += 1;
        }
        for n in c.get("notes").and_then(|n| n.as_array()).into_iter().flatten() {
            if n.get(2).is_some_and(|k| k.is_string()) {
                hits += 1;
            } else {
                notes += 1;
            }
        }
    }
    (notes, hits, audio)
}

fn count_words(v: &Value) -> String {
    let (n, h, a) = events(v);
    let mut w = vec![];
    if n > 0 {
        w.push(format!("{n} note{}", if n == 1 { "" } else { "s" }));
    }
    if h > 0 {
        w.push(format!("{h} hit{}", if h == 1 { "" } else { "s" }));
    }
    if a > 0 {
        w.push(format!("{a} recording{}", if a == 1 { "" } else { "s" }));
    }
    if w.is_empty() { "empty".into() } else { w.join(", ") }
}

fn short(v: &Value) -> Option<String> {
    let t = v.to_string();
    (t.chars().count() <= 40).then_some(t)
}

/// One change of a path in words, from `old` to `new`.
pub fn describe(key: &Key, old: Option<&Value>, new: Option<&Value>) -> String {
    match (old, new) {
        (None, None) => "unchanged".into(),
        (None, Some(_)) if key.here() => "added".into(),
        (Some(_), None) if key.here() => "removed".into(),
        _ => match key {
            Key::Track(_, TrackPart::Clips(_)) => match (old, new) {
                (None, Some(n)) => format!("{} (was nothing)", count_words(n)),
                (Some(o), None) => format!("cleared (was {})", count_words(o)),
                (Some(o), Some(n)) => {
                    let (a, b) = (count_words(o), count_words(n));
                    if a == b { format!("{b}, changed") } else { format!("{b} (was {a})") }
                }
                _ => unreachable!(),
            },
            Key::Track(_, TrackPart::Curve(..)) => {
                let pts = |v: Option<&Value>| v.and_then(|c| c.get("points")).and_then(|p| p.as_array()).map(|p| p.len()).unwrap_or(0);
                match new {
                    None => "removed".into(),
                    Some(_) => format!("{} points (was {})", pts(new), pts(old)),
                }
            }
            _ => match (old.and_then(short), new.and_then(short)) {
                (Some(a), Some(b)) => format!("{a} -> {b}"),
                (None, Some(b)) if old.is_none() => format!("set to {b}"),
                (Some(a), None) if new.is_none() => format!("unset (was {a})"),
                _ => "changed".into(),
            },
        },
    }
}

// ---- the ledger: who changed each path last ----

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Mark {
    pub by: String,
    pub rev: u64,
    /// Keeping, rejecting or undoing a draft: recorded, protects nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub decision: bool,
    /// An agent wrote over the person's own edit here (with `over`): if the person then rejects or undoes
    /// that, what comes back is their own edit again and is theirs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub over_theirs: bool,
    /// For the person's edit: a hash of the value before they started editing it (0 when it was not there). An
    /// agent sending that old value again is re-running something written before their edit, so theirs stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
    /// The person chose not to keep the agent's version here (keep_draft without this part): protected like their
    /// own edit, and `before` is the agent's refused value, so a re-run sending it again does not bring it back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub refused: bool,
}

/// A stable hash of one flat value (0 when absent).
pub fn vhash(v: Option<&Value>) -> u64 {
    use std::hash::{Hash, Hasher};
    let Some(v) = v else { return 0 };
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.to_string().hash(&mut h);
    h.finish().max(1)
}

impl Mark {
    /// The person edited it last: an agent's change keeps their value.
    pub fn theirs(&self) -> bool {
        self.by == HUMAN && !self.decision
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Ledger {
    #[serde(default)]
    pub paths: BTreeMap<String, Mark>,
    /// The song version each agent last saw (at the end of its last call).
    #[serde(default)]
    pub seen: BTreeMap<String, u64>,
}

fn ledger_path(dir: &Path) -> PathBuf {
    dir.join("edits.json")
}

impl Ledger {
    pub fn load(dir: &Path) -> Ledger {
        std::fs::read(ledger_path(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        let p = ledger_path(dir);
        let tmp = p.with_extension(format!("tmp{}", std::process::id()));
        std::fs::write(&tmp, serde_json::to_string(self)?)?;
        std::fs::rename(&tmp, &p)?;
        Ok(())
    }
}

/// The tools whose song changes are decisions about a draft, not edits.
pub fn is_decision(tool: &str) -> bool {
    matches!(tool, "accept_song" | "reject_song" | "keep_draft" | "undo_song")
}

/// Records who changed what from `before` to `after`. Returns the paths an agent changed that the person had edited
/// last (it named them in `over`), for the review to flag.
pub fn record(dir: &Path, before: Option<&Song>, after: &Song, who: &str, decision: bool) -> Result<Vec<Key>> {
    let (a, b) = (before.map(flat).unwrap_or_default(), flat(after));
    let keys = changed(&a, &b);
    if keys.is_empty() {
        return Ok(vec![]);
    }
    let mut l = Ledger::load(dir);
    let by = if who == "window" { HUMAN } else { who };
    let mut over = vec![];
    for k in keys {
        let p = k.path();
        let prev = l.paths.get(&p).cloned();
        let was_theirs = prev.as_ref().is_some_and(|m| m.theirs());
        if !is_person(who) && was_theirs {
            over.push(k);
        }
        let prev_before = prev.as_ref().and_then(|m| m.before);
        let mark = if decision && (was_theirs || prev.as_ref().is_some_and(|m| m.over_theirs)) {
            // Rejecting or undoing a draft brings back the person's own edit: it stays theirs.
            Mark { by: HUMAN.into(), rev: after.rev, decision: false, over_theirs: false, before: prev_before, refused: prev.as_ref().is_some_and(|m| m.refused) }
        } else if is_person(who) && !decision {
            // The value before their edits began (kept across several edits of the same thing).
            let before = if was_theirs { prev_before } else { Some(vhash(a.get(&p).map(|e| &e.1))) };
            Mark { by: by.to_string(), rev: after.rev, decision, over_theirs: false, before, refused: false }
        } else {
            let over_theirs = !is_person(who) && was_theirs;
            Mark { by: by.to_string(), rev: after.rev, decision, over_theirs, before: if over_theirs { prev_before } else { None }, refused: false }
        };
        l.paths.insert(p, mark);
    }
    l.save(dir)?;
    Ok(over)
}

/// The person kept only some of a draft: every path that went from the draft's value (`draft`) back to the kept one
/// (`saved`) is marked as their choice, with the refused value as `before`. Call before `record` for the same change.
pub fn refuse(dir: &Path, draft: &Song, saved: &Song) -> Result<usize> {
    let (a, b) = (flat(draft), flat(saved));
    let keys = changed(&a, &b);
    if keys.is_empty() {
        return Ok(0);
    }
    let mut l = Ledger::load(dir);
    for k in &keys {
        let p = k.path();
        l.paths.insert(p.clone(), Mark { by: HUMAN.into(), rev: saved.rev, decision: false, over_theirs: false, before: Some(vhash(a.get(&p).map(|e| &e.1))), refused: true });
    }
    l.save(dir)?;
    Ok(keys.len())
}

/// The person kept only some of a draft: every path the draft changed from the kept song before it (`base`) and that
/// the saved song (`saved`) has as the draft had it is marked as kept, so the agent is told what it was given.
pub fn kept(dir: &Path, base: &Song, draft: &Song, saved: &Song) -> Result<usize> {
    let (o, d, s) = (flat(base), flat(draft), flat(saved));
    let keys: Vec<Key> = changed(&o, &d).into_iter().filter(|k| d.get(&k.path()).map(|e| vhash(Some(&e.1))) == s.get(&k.path()).map(|e| vhash(Some(&e.1)))).collect();
    if keys.is_empty() {
        return Ok(0);
    }
    let mut l = Ledger::load(dir);
    for k in &keys {
        l.paths.insert(k.path(), Mark { by: HUMAN.into(), rev: saved.rev, decision: true, over_theirs: false, before: None, refused: false });
    }
    l.save(dir)?;
    Ok(keys.len())
}

/// Remembers that `who` has seen version `rev` (the start of its next news).
pub fn mark_seen(dir: &Path, who: &str, rev: u64) {
    if is_person(who) {
        return;
    }
    let mut l = Ledger::load(dir);
    if l.seen.get(who) != Some(&rev) {
        l.seen.insert(who.to_string(), rev);
        let _ = l.save(dir);
    }
}

fn author_words(by: &str) -> String {
    if by == HUMAN { "the person in the window".into() } else { format!("'{by}'") }
}

/// Is `path` covered by one of the `over` paths ("all", the path itself, or a path above it)?
pub fn covered(over: &[String], path: &str) -> bool {
    over.iter().any(|o| {
        o == "all" || o == path || path.strip_prefix(o.as_str()).is_some_and(|rest| rest.starts_with('.') || rest.starts_with('/'))
    })
}

pub const OVER_HINT: &str = "Their edits stay: a change of yours that touches one of these keeps theirs and says so. If they ask you to redo one, pass `over` with its path (e.g. over: [\"track:Kick/drop-1\"]) or over: [\"all\"].";

/// What others changed in the song since `who` last saw it, in words; None when nothing (or `who` is the person).
pub fn news(dir: &Path, who: &str, now: &Song) -> Option<String> {
    if is_person(who) {
        return None;
    }
    let l = Ledger::load(dir);
    let seen = *l.seen.get(who)?;
    if seen == now.rev || seen == 0 {
        return None;
    }
    let old = crate::draft::version(dir, seen)?;
    let (a, b) = (flat(&old), flat(now));
    // Per author: what they kept of a draft and what they left out (both summed up per track, part or bus),
    // and their own edits line by line.
    #[derive(Default)]
    struct Said {
        kept: BTreeMap<String, usize>,
        left_out: BTreeMap<String, usize>,
        edits: Vec<String>,
    }
    let mut by_author: BTreeMap<String, Said> = BTreeMap::new();
    let mut theirs = false;
    let moved = changed(&a, &b);
    let moved_paths: std::collections::BTreeSet<String> = moved.iter().map(|k| k.path()).collect();
    // What the person kept of a draft is the same in the draft and now, so it is found in the ledger, not the diff.
    for (p, m) in &l.paths {
        if m.decision && !m.refused && m.by == HUMAN && m.rev > seen && m.rev <= now.rev && !moved_paths.contains(p) {
            *by_author.entry(HUMAN.to_string()).or_default().kept.entry(owner_of(p)).or_default() += 1;
        }
    }
    for k in moved {
        let p = k.path();
        let m = l.paths.get(&p);
        let by = m.map(|m| m.by.clone()).unwrap_or_else(|| "someone".into());
        if by == who {
            continue;
        }
        theirs |= m.is_some_and(|m| m.theirs());
        let said = by_author.entry(by).or_default();
        if m.is_some_and(|m| m.refused) {
            *said.left_out.entry(owner_of(&p)).or_default() += 1;
        } else if m.is_some_and(|m| m.decision) {
            *said.kept.entry(owner_of(&p)).or_default() += 1;
        } else {
            let line = describe(&k, a.get(&p).map(|e| &e.1), b.get(&p).map(|e| &e.1));
            said.edits.push(format!("- {p}: {line}"));
        }
    }
    if by_author.is_empty() {
        return None;
    }
    let sum = |m: &BTreeMap<String, usize>| {
        let mut v: Vec<String> = m.iter().take(12).map(|(o, n)| if *n > 1 { format!("{o} ({n} changes)") } else { o.clone() }).collect();
        if m.len() > 12 {
            v.push(format!("and {} more", m.len() - 12));
        }
        v.join(", ")
    };
    let mut text = String::new();
    for (by, said) in &by_author {
        let who_words = if by == "someone" { "someone".to_string() } else { author_words(by) };
        let mut c = who_words.chars();
        let who_words = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        text.push_str(&format!("Since you last saw the song (version {seen}, now {}):\n", now.rev));
        if !said.kept.is_empty() || !said.left_out.is_empty() {
            if said.kept.is_empty() {
                text.push_str(&format!("{who_words} kept none of your draft.\n"));
            } else {
                text.push_str(&format!("{who_words} kept this much of your draft: {}.\n", sum(&said.kept)));
            }
            if !said.left_out.is_empty() {
                text.push_str(&format!(
                    "They left out: {}. Your version of those stays out, also when your script sends it again; leave them be unless they ask.\n",
                    sum(&said.left_out)
                ));
            }
        }
        if !said.edits.is_empty() {
            text.push_str(&format!("{who_words} changed:\n"));
            for x in said.edits.iter().take(20) {
                text.push_str(x);
                text.push('\n');
            }
            if said.edits.len() > 20 {
                text.push_str(&format!("... and {} more (get_tracks shows the song as it is)\n", said.edits.len() - 20));
            }
        }
    }
    if theirs {
        text.push_str(OVER_HINT);
    }
    Some(text.trim_end().to_string())
}

/// What a path belongs to, for summing up: "track:Kick/drop-1/curve:level" -> "track:Kick", "section:a.chords" ->
/// "section:a", "song.key" -> "song".
fn owner_of(p: &str) -> String {
    let end = p.find(['/', '.']).unwrap_or(p.len());
    p[..end].to_string()
}

// ---- the guard: an agent's saves keep the person's edits ----

struct Guard {
    who: String,
    over: Vec<String>,
    kept: Vec<String>,
    failed: Option<String>,
}

thread_local! {
    static GUARD: RefCell<Option<Guard>> = const { RefCell::new(None) };
}

/// Starts guarding the saves of one call by `who` (nothing to guard for the person).
pub fn begin(who: &str, over: Vec<String>) {
    GUARD.with(|g| *g.borrow_mut() = (!is_person(who)).then(|| Guard { who: who.to_string(), over, kept: vec![], failed: None }));
}

/// What the call's saves kept of the person's (lines "path: what they have (yours: ...)") and a note when keeping
/// failed.
pub fn end() -> (Vec<String>, Option<String>) {
    GUARD.with(|g| g.borrow_mut().take()).map(|g| (g.kept, g.failed)).unwrap_or_default()
}

/// After `filter` kept something of the person's: the current song when what is left to save is no change at all
/// (then `store::save` writes no new version).
pub fn unchanged(dir: &Path, song: &Song) -> Option<Song> {
    if !GUARD.with(|g| g.borrow().as_ref().is_some_and(|g| !g.kept.is_empty())) {
        return None;
    }
    let cur = crate::store::load(dir).ok().flatten()?;
    (flat(&cur) == flat(song)).then_some(cur)
}

/// Called by `store::save` with the song about to be saved: while an agent's call is guarded, a path the person
/// edited last keeps their value (unless named in `over`) when the agent has not been told of that edit before this
/// call, or when it sends the value the path had before the person's edit (a script written before it, re-run).
/// An agent that knew of the edit and sends something new on purpose writes it.
pub fn filter(dir: &Path, song: Song) -> Result<Song> {
    let Some((who, over)) = GUARD.with(|g| g.borrow().as_ref().map(|g| (g.who.clone(), g.over.clone()))) else { return Ok(song) };
    let l = Ledger::load(dir);
    if !l.paths.values().any(|m| m.theirs()) {
        return Ok(song);
    }
    // The last version this agent was shown (before this call); None for an agent new to the song.
    let seen = l.seen.get(&who).copied();
    let Ok(Some(cur)) = crate::store::load(dir) else { return Ok(song) };
    let (fc, fs) = (flat(&cur), flat(&song));
    let mut keys = vec![];
    let mut lines = vec![];
    for k in changed(&fc, &fs) {
        let p = k.path();
        let Some(m) = l.paths.get(&p).filter(|m| m.theirs()) else { continue };
        if covered(&over, &p) {
            continue;
        }
        let (theirs, yours) = (fc.get(&p).map(|e| &e.1), fs.get(&p).map(|e| &e.1));
        let unseen = seen.is_some_and(|s| m.rev > s);
        let stale = m.before.is_some_and(|b| b == vhash(yours));
        if !(unseen || stale) {
            continue;
        }
        let have = describe(&k, None, theirs).replace(" (was nothing)", "");
        let want = describe(&k, None, yours).replace(" (was nothing)", "");
        if m.refused {
            lines.push(format!("- {p}: kept theirs (they left your change out of an earlier draft); yours was not written again"));
        } else {
            lines.push(format!("- {p}: kept theirs ({}); yours ({}) was not written", if theirs.is_none() { "they removed it".into() } else { have }, if yours.is_none() { "removing it".into() } else { want }));
        }
        keys.push(k);
    }
    if keys.is_empty() {
        return Ok(song);
    }
    let fixed = take(&song, &cur, &keys).and_then(|s| s.check().map(|_| s));
    GUARD.with(|g| {
        if let Some(g) = g.borrow_mut().as_mut() {
            match &fixed {
                Ok(_) => g.kept.extend(lines),
                Err(e) => g.failed = Some(format!("Could not keep the person's edits in this change ({e:#}); it was written as you sent it.")),
            }
        }
    });
    Ok(fixed.unwrap_or(song))
}
