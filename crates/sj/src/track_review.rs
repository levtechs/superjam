//! A song draft as a tree of changes (song, sections, tracks, track x section, clips and curves, buses), short lines
//! for what a change did per track and section, and keeping only chosen parts of a draft.

use anyhow::{Result, bail};
use serde::Serialize;
use serde_json::Value;
use song::Song;
use song::tracks::{Clip, Track};
use std::collections::BTreeSet;

fn val<T: Serialize>(x: &T) -> Value {
    serde_json::to_value(x).unwrap_or(Value::Null)
}

/// One node of the review tree.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Node {
    pub path: String,
    /// What changed, in a few words.
    pub line: String,
}

/// Notes, audio clips and curves in one track's section.
#[derive(Default, Clone, Copy, PartialEq)]
pub struct Count {
    pub notes: usize,
    pub audio: usize,
    pub curves: usize,
}

pub fn count(t: Option<&Track>, sec: &str) -> Count {
    let mut c = Count::default();
    if let Some(t) = t {
        for clip in t.parts.get(sec).into_iter().flatten() {
            match clip {
                Clip::Notes(n) => c.notes += n.notes.len(),
                Clip::Audio(_) => c.audio += 1,
            }
        }
        c.curves = t.curves.get(sec).map_or(0, |v| v.len());
    }
    c
}

fn plural(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

/// "96 notes (+96), 1 curve" for a track's section before and after.
pub fn count_line(old: Count, new: Count) -> String {
    let mut w = vec![];
    let d = |a: usize, b: usize| if a == b { String::new() } else if b > a { format!(" (+{})", b - a) } else { format!(" (-{})", a - b) };
    if new.notes > 0 || old.notes > 0 {
        w.push(format!("{}{}", plural(new.notes, "note"), d(old.notes, new.notes)));
    }
    if new.audio > 0 || old.audio > 0 {
        w.push(format!("{}{}", plural(new.audio, "audio clip"), d(old.audio, new.audio)));
    }
    if new.curves > 0 || old.curves > 0 {
        w.push(format!("{}{}", plural(new.curves, "curve"), d(old.curves, new.curves)));
    }
    if w.is_empty() { "emptied".into() } else { w.join(", ") }
}

/// A track's settings without its clips and curves.
fn settings(t: &Track) -> Value {
    let mut v = val(t);
    if let Some(o) = v.as_object_mut() {
        o.remove("parts");
        o.remove("curves");
    }
    v
}

fn changed_fields(a: &Value, b: &Value) -> Vec<String> {
    let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else { return vec![] };
    let mut keys: BTreeSet<&String> = a.keys().collect();
    keys.extend(b.keys());
    keys.into_iter().filter(|k| k.as_str() != "id" && a.get(*k) != b.get(*k)).map(|k| k.replace("_db", "").replace('_', " ")).collect()
}

fn find<'a>(s: &'a Song, id: &str) -> Option<&'a Track> {
    s.tracks.iter().find(|t| t.id == id)
}

/// True when the node at `path` brings in something `old` (the kept song) does not have at all: a section, a track,
/// a track's part in a section, a clip or a bus. Leaving such a node out keeps it out of the song.
pub fn adds(old: &Song, path: &str) -> bool {
    let Ok((kind, rest)) = split(path) else { return false };
    match (kind, rest.as_slice()) {
        ("section", [id, ..]) => old.section(id.split('.').next().unwrap_or(id)).is_none(),
        ("track", [name]) => find_named(old, name.split('.').next().unwrap_or(name)).is_none(),
        ("track", [name, sec]) => find_named(old, name).is_none_or(|t| !t.parts.contains_key(*sec)),
        ("track", [name, sec, clip]) => {
            find_named(old, name).and_then(|t| t.parts.get(*sec)).is_none_or(|cl| !cl.iter().any(|c| c.id() == *clip))
        }
        ("bus", [name]) => !old.buses.iter().any(|b| b.name == name.split('.').next().unwrap_or(name)),
        _ => false,
    }
}

/// A track by its name or id.
fn find_named<'a>(s: &'a Song, name: &str) -> Option<&'a Track> {
    s.tracks.iter().find(|t| t.name == name || t.id == name)
}

/// The tree of what `new` changes from `old`, parents before children.
pub fn tree(old: &Song, new: &Song) -> Vec<Node> {
    let mut out = vec![];
    let mut song_w = vec![];
    for (w, a, b) in [("title", val(&old.title), val(&new.title)), ("key", val(&old.key), val(&new.key)), ("style", val(&old.style), val(&new.style)), ("ending", val(&old.ending), val(&new.ending)), ("order", val(&old.order), val(&new.order)), ("seed", val(&old.seed), val(&new.seed))] {
        if a != b {
            song_w.push(w);
        }
    }
    if !song_w.is_empty() {
        out.push(Node { path: "song".into(), line: format!("{} changed", song_w.join(", ")) });
    }
    for s in &new.sections {
        match old.section(&s.id) {
            None => out.push(Node { path: format!("section:{}", s.id), line: format!("added: {} bars at {} bpm", s.bars, s.tempo) }),
            Some(o) if val(o) != val(s) => {
                let one = song::draft::changes(&Song { sections: vec![o.clone()], ..old.clone() }, &Song { sections: vec![s.clone()], ..old.clone() });
                let line = one.first().map(|l| l.trim_start_matches(&format!("{}: ", s.id)).to_string()).unwrap_or_else(|| "changed".into());
                out.push(Node { path: format!("section:{}", s.id), line });
            }
            _ => {}
        }
    }
    for o in &old.sections {
        if new.section(&o.id).is_none() {
            out.push(Node { path: format!("section:{}", o.id), line: "removed".into() });
        }
    }
    for t in &new.tracks {
        let o = find(old, &t.id);
        let base = format!("track:{}", t.name);
        let mut secs: BTreeSet<&String> = t.parts.keys().chain(t.curves.keys()).collect();
        if let Some(o) = o {
            secs.extend(o.parts.keys().chain(o.curves.keys()));
        }
        let mut kids = vec![];
        let mut touched = vec![];
        for sec in secs {
            let (op, oc) = (o.and_then(|o| o.parts.get(sec)), o.and_then(|o| o.curves.get(sec)));
            let (np, nc) = (t.parts.get(sec), t.curves.get(sec));
            if val(&op) == val(&np) && val(&oc) == val(&nc) {
                continue;
            }
            touched.push(sec.clone());
            let sp = format!("{base}/{sec}");
            kids.push(Node { path: sp.clone(), line: count_line(count(o, sec), count(Some(t), sec)) });
            let empty = vec![];
            let (op, np) = (op.unwrap_or(&empty), np.unwrap_or(&empty));
            for c in np {
                let before = op.iter().find(|x| x.id() == c.id());
                if before == Some(c) {
                    continue;
                }
                let what = match c {
                    Clip::Notes(n) => {
                        let b = match before {
                            Some(Clip::Notes(b)) => b.notes.len(),
                            _ => 0,
                        };
                        count_line(Count { notes: b, ..Default::default() }, Count { notes: n.notes.len(), ..Default::default() })
                    }
                    Clip::Audio(a) => format!("audio from {}", std::path::Path::new(&a.file).file_name().and_then(|f| f.to_str()).unwrap_or(&a.file)),
                };
                kids.push(Node { path: format!("{sp}/{}", c.id()), line: if before.is_none() { format!("added: {what}") } else { format!("changed: {what}") } });
            }
            for c in op {
                if !np.iter().any(|x| x.id() == c.id()) {
                    kids.push(Node { path: format!("{sp}/{}", c.id()), line: "removed".into() });
                }
            }
            let (oc, nc) = (oc.unwrap_or(&vec![]).clone(), nc.unwrap_or(&vec![]).clone());
            for c in &nc {
                match oc.iter().find(|x| x.param == c.param) {
                    Some(b) if b == c => {}
                    b => kids.push(Node { path: format!("{sp}/curve:{}", c.param), line: format!("{}: {} points", if b.is_none() { "added" } else { "changed" }, c.points.len()) }),
                }
            }
            for c in &oc {
                if !nc.iter().any(|x| x.param == c.param) {
                    kids.push(Node { path: format!("{sp}/curve:{}", c.param), line: "removed".into() });
                }
            }
        }
        let line = match o {
            None => format!("added{}", if t.sound.is_empty() { String::new() } else { format!(", plays {}", t.sound) }),
            Some(o) => {
                let mut w = vec![];
                if o.name != t.name {
                    w.push(format!("renamed from {}", o.name));
                }
                let f: Vec<String> = changed_fields(&settings(o), &settings(t)).into_iter().filter(|f| f != "name").collect();
                if !f.is_empty() {
                    w.push(format!("{} changed", f.join(", ")));
                }
                if !touched.is_empty() {
                    w.push(format!("changes in {}", touched.join(", ")));
                }
                w.join("; ")
            }
        };
        if !line.is_empty() {
            out.push(Node { path: base, line });
            out.extend(kids);
        }
    }
    for o in &old.tracks {
        if find(new, &o.id).is_none() {
            out.push(Node { path: format!("track:{}", o.name), line: "removed".into() });
        }
    }
    for b in &new.buses {
        match old.buses.iter().find(|x| x.name == b.name) {
            None => out.push(Node { path: format!("bus:{}", b.name), line: "added".into() }),
            Some(o) if o != b => out.push(Node { path: format!("bus:{}", b.name), line: format!("{} changed", changed_fields(&val(o), &val(b)).join(", ")) }),
            _ => {}
        }
    }
    for o in &old.buses {
        if !new.buses.iter().any(|x| x.name == o.name) {
            out.push(Node { path: format!("bus:{}", o.name), line: "removed".into() });
        }
    }
    out
}

/// "Kick drop-1: 96 notes (+96)" for each track and section that differs, plus added, removed and changed tracks
/// and buses.
pub fn summary(old: &Song, new: &Song) -> Vec<String> {
    tree(old, new)
        .into_iter()
        .filter_map(|n| {
            let rest = n.path.strip_prefix("track:").or_else(|| n.path.strip_prefix("bus:").map(|_| ""))?;
            let parts: Vec<&str> = rest.split('/').collect();
            match parts.len() {
                _ if rest.is_empty() => Some(format!("{}: {}", n.path.replacen("bus:", "bus ", 1), n.line)),
                1 => Some(format!("{}: {}", parts[0], n.line)),
                2 => Some(format!("{} {}: {}", parts[0], parts[1], n.line)),
                _ => None,
            }
        })
        .collect()
}

/// Every path the tree of `old` to `new` has, for checking a list of paths.
fn split(path: &str) -> Result<(&str, Vec<&str>)> {
    if path == "song" {
        return Ok(("song", vec![]));
    }
    let Some((kind, rest)) = path.split_once(':') else { bail!("'{path}' is not a path. Paths look like song, section:drop-1, track:Kick, track:Kick/drop-1, track:Kick/drop-1/main, bus:Reverb") };
    Ok((kind, rest.split('/').collect()))
}

/// The person's kept song with the chosen nodes of the draft taken over. A node brings everything under it.
pub fn keep(kept: &Song, draft: &Song, paths: &[String]) -> Result<(Song, Vec<String>)> {
    let nodes = tree(kept, draft);
    for p in paths {
        if !nodes.iter().any(|n| &n.path == p) {
            bail!("'{p}' is not part of the draft. Parts: {}", if nodes.is_empty() { "none (the draft changes nothing)".into() } else { nodes.iter().map(|n| n.path.as_str()).collect::<Vec<_>>().join(", ") });
        }
    }
    let mut out = kept.clone();
    let mut notes = vec![];
    let mut sorted: Vec<&String> = paths.iter().collect();
    // Sections first (tracks point into them), the song (order) last.
    sorted.sort_by_key(|p| if p.starts_with("section:") { 0 } else if p.as_str() == "song" { 2 } else { 1 });
    for p in sorted {
        let (kind, rest) = split(p)?;
        match kind {
            "song" => {
                out.title = draft.title.clone();
                out.key = draft.key.clone();
                out.key_set = draft.key_set;
                out.style = draft.style.clone();
                out.seed = draft.seed;
                out.ending = draft.ending.clone();
                let ids: BTreeSet<String> = out.sections.iter().map(|s| s.id.clone()).collect();
                out.order = draft.order.iter().filter(|o| ids.contains(*o)).cloned().collect();
            }
            "section" => {
                let id = rest[0];
                match draft.section(id) {
                    Some(s) => match out.sections.iter_mut().find(|x| x.id == id) {
                        Some(slot) => *slot = s.clone(),
                        None => {
                            out.sections.push(s.clone());
                            if draft.order.iter().any(|o| o == id) {
                                out.order.push(id.to_string());
                            }
                        }
                    },
                    None => {
                        out.sections.retain(|x| x.id != id);
                        out.order.retain(|x| x != id);
                    }
                }
            }
            "bus" => {
                let name = rest[0];
                let pos = out.buses.iter().position(|b| b.name == name);
                match (draft.buses.iter().find(|b| b.name == name), pos) {
                    (Some(b), Some(i)) => out.buses[i] = b.clone(),
                    (Some(b), None) => out.buses.push(b.clone()),
                    (None, Some(i)) => {
                        out.buses.remove(i);
                    }
                    (None, None) => {}
                }
            }
            "track" => {
                let name = rest[0];
                let dt = draft.tracks.iter().find(|t| t.name == name);
                let Some(dt) = dt else {
                    // Removed in the draft: matched by the kept name.
                    out.tracks.retain(|t| t.name != name);
                    continue;
                };
                let i = match out.tracks.iter().position(|t| t.id == dt.id) {
                    Some(i) => i,
                    None => {
                        let mut t = dt.clone();
                        if rest.len() > 1 {
                            t.parts.clear();
                            t.curves.clear();
                        }
                        out.tracks.push(t);
                        out.tracks.len() - 1
                    }
                };
                let t = &mut out.tracks[i];
                match rest.len() {
                    1 => *t = dt.clone(),
                    2 => {
                        let sec = rest[1].to_string();
                        match dt.parts.get(&sec) {
                            Some(v) => t.parts.insert(sec.clone(), v.clone()),
                            None => t.parts.remove(&sec),
                        };
                        match dt.curves.get(&sec) {
                            Some(v) => t.curves.insert(sec.clone(), v.clone()),
                            None => t.curves.remove(&sec),
                        };
                    }
                    _ => {
                        let sec = rest[1].to_string();
                        let leaf = rest[2..].join("/");
                        if let Some(param) = leaf.strip_prefix("curve:") {
                            let d = dt.curves.get(&sec).and_then(|v| v.iter().find(|c| c.param == param)).cloned();
                            let list = t.curves.entry(sec.clone()).or_default();
                            match (d, list.iter().position(|c| c.param == param)) {
                                (Some(c), Some(j)) => list[j] = c,
                                (Some(c), None) => list.push(c),
                                (None, Some(j)) => {
                                    list.remove(j);
                                }
                                _ => {}
                            }
                            if list.is_empty() {
                                t.curves.remove(&sec);
                            }
                        } else {
                            let d = dt.parts.get(&sec).and_then(|v| v.iter().find(|c| c.id() == leaf)).cloned();
                            let list = t.parts.entry(sec.clone()).or_default();
                            match (d, list.iter().position(|c| c.id() == leaf)) {
                                (Some(c), Some(j)) => list[j] = c,
                                (Some(c), None) => list.push(c),
                                (None, Some(j)) => {
                                    list.remove(j);
                                }
                                _ => {}
                            }
                            if list.is_empty() {
                                t.parts.remove(&sec);
                            }
                        }
                    }
                }
            }
            _ => bail!("'{p}' is not a path"),
        }
    }
    // Clips in sections the kept song doesn't have can't stay.
    let ids: BTreeSet<String> = out.sections.iter().map(|s| s.id.clone()).collect();
    for t in &mut out.tracks {
        let gone: Vec<String> = t.parts.keys().chain(t.curves.keys()).filter(|k| !ids.contains(*k)).cloned().collect();
        for g in gone {
            if t.parts.remove(&g).is_some() {
                notes.push(format!("{} {g}: left out, the section isn't kept", t.name));
            }
            t.curves.remove(&g);
        }
    }
    // A track out or send to a bus that isn't kept goes to master.
    let buses: BTreeSet<String> = out.buses.iter().map(|b| b.name.clone()).collect();
    for t in &mut out.tracks {
        if t.out != "master" && !buses.contains(&t.out) {
            notes.push(format!("{}: plays to master, bus {} isn't kept", t.name, t.out));
            t.out = "master".into();
        }
        t.sends.retain(|b, _| buses.contains(b));
    }
    Ok((out, notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use song::Section;
    use song::tracks::{Key, Note, NoteClip};

    fn song() -> Song {
        Song { title: "T".into(), key: "E".into(), key_set: false, style: "rock".into(), seed: 1, sections: vec![Section::new("a"), Section::new("b")], order: vec!["a".into(), "b".into()], ending: "ring".into(), rev: 1, parent: 0, note: String::new(), dir: None, tracks: vec![], buses: vec![], lane_names: Default::default(), format: song::model::FORMAT }
    }

    fn clip(id: &str, n: usize) -> Clip {
        Clip::Notes(NoteClip { id: id.into(), notes: (0..n).map(|i| Note { at: i as i64 * 240, len: 120, key: Key::Row("kick".into()), vel: 100, glide: 0 }).collect(), ..Default::default() })
    }

    #[test]
    fn tree_and_partial_keep() {
        let old = song();
        let mut new = song();
        let mut t = Track { id: "t1".into(), name: "Kick".into(), sound: "kit:club".into(), out: "master".into(), ..Default::default() };
        t.parts.insert("a".into(), vec![clip("main", 4)]);
        t.parts.insert("b".into(), vec![clip("main", 8), clip("fill", 2)]);
        new.tracks.push(t);
        new.title = "New".into();
        let nodes = tree(&old, &new);
        let paths: Vec<&str> = nodes.iter().map(|n| n.path.as_str()).collect();
        assert!(paths.contains(&"song") && paths.contains(&"track:Kick") && paths.contains(&"track:Kick/b") && paths.contains(&"track:Kick/b/fill"), "{paths:?}");
        assert_eq!(summary(&old, &new).iter().find(|l| l.starts_with("Kick b")).unwrap(), "Kick b: 10 notes (+10)");
        let (k, _) = keep(&old, &new, &["track:Kick/b/fill".into()]).unwrap();
        assert_eq!(k.title, "T");
        assert_eq!(k.tracks.len(), 1);
        assert_eq!(k.tracks[0].parts.len(), 1);
        assert_eq!(count(Some(&k.tracks[0]), "b").notes, 2);
        let (k, _) = keep(&old, &new, &["track:Kick".into(), "song".into()]).unwrap();
        assert_eq!(k.tracks[0], new.tracks[0]);
        assert_eq!(k.title, "New");
        assert!(keep(&old, &new, &["track:Snare".into()]).is_err());
        // Keeping a removal.
        let (k, _) = keep(&new, &old, &["track:Kick".into()]).unwrap();
        assert!(k.tracks.is_empty());
    }
}
