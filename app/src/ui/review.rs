//! Choosing which of an agent's waiting song changes to keep: the `review_draft` tree with a tick box on each
//! line, folded by track with counts, and "Keep these" on top (`keep_draft` with the ticked paths), which says
//! what would come out of the song. It opens in the song-draft card.

use super::St;
use crate::widgets::DRAFT;
use egui::{Color32, RichText, Ui};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// One line of the tree: a path like `track:Kick/drop-1/main`, what changed there, how deep it sits.
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewNode {
    pub path: String,
    pub text: String,
    pub depth: usize,
    /// Keeping it would undo something the person changed since the agent last read the song.
    pub undoes: bool,
    /// Keeping without it leaves out something new: a part, a track or an echo.
    pub adds: bool,
}

/// Reads the answer of `review_draft`: a list of lines, or of lines with `children`, under `nodes`, `tree`,
/// `items` or `changes` (or the answer itself).
pub fn parse_review(d: &Value) -> Vec<ReviewNode> {
    let list = if d.is_array() { Some(d) } else { ["nodes", "tree", "items", "changes"].iter().find_map(|k| d.get(*k).filter(|x| x.is_array())) };
    let mut out = vec![];
    if let Some(Value::Array(items)) = list {
        for it in items {
            walk(it, None, &mut out);
        }
    }
    out
}

fn walk(it: &Value, parent_depth: Option<usize>, out: &mut Vec<ReviewNode>) {
    let s = |k: &str| it.get(k).and_then(|x| x.as_str()).map(|x| x.to_string());
    let Some(path) = s("path") else { return };
    let text = s("line").or_else(|| s("change")).or_else(|| s("text")).or_else(|| s("what")).or_else(|| s("summary")).unwrap_or_default();
    let flag = |k: &str| it.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
    let undoes = flag("undoes") || flag("undoes_yours") || flag("undoes_person") || flag("reverts") || it.get("ticked").and_then(|x| x.as_bool()) == Some(false) || it.get("keep").and_then(|x| x.as_bool()) == Some(false);
    let depth = it.get("depth").and_then(|x| x.as_u64()).map(|x| x as usize).unwrap_or_else(|| parent_depth.map(|d| d + 1).unwrap_or_else(|| path_depth(&path)));
    let adds = flag("adds") || flag("added") || flag("new");
    out.push(ReviewNode { path, text, depth, undoes, adds });
    if let Some(Value::Array(kids)) = it.get("children") {
        for k in kids {
            walk(k, Some(depth), out);
        }
    }
}

/// `song`, `section:x`, `bus:x`, `track:x` are at the top; each `/` goes one deeper.
pub fn path_depth(path: &str) -> usize {
    path.matches('/').count()
}

/// Whether `child` sits under `parent` in the tree.
pub fn is_under(child: &str, parent: &str) -> bool {
    child.len() > parent.len() && child.starts_with(parent) && child.as_bytes()[parent.len()] == b'/'
}

/// The paths to send to `keep_draft`: None keeps everything (all ticked). Otherwise each wholly ticked line
/// (it and everything under it) whose line above it is not wholly ticked.
pub fn chosen(nodes: &[ReviewNode], ticks: &BTreeMap<String, bool>) -> Option<Vec<String>> {
    let on = |p: &str| ticks.get(p).copied().unwrap_or(true);
    if nodes.iter().all(|n| on(&n.path)) {
        return None;
    }
    let whole = |p: &str| on(p) && nodes.iter().filter(|n| is_under(&n.path, p)).all(|n| on(&n.path));
    let mut out = vec![];
    for n in nodes {
        // A line with some of its lines unticked is not sent itself: keeping it would keep those too.
        if !whole(&n.path) {
            continue;
        }
        if nodes.iter().any(|a| is_under(&n.path, &a.path) && whole(&a.path)) {
            continue;
        }
        out.push(n.path.clone());
    }
    Some(out)
}

impl St {
    /// The button on the song-draft bar that opens the tree.
    pub(super) fn review_button(&mut self, ui: &mut Ui) {
        let Some(nodes) = self.view.as_ref().and_then(|v| v.tracks.as_ref()).and_then(|t| t.review.clone()) else { return };
        if nodes.len() < 2 {
            return;
        }
        let open = self.tracks_ui.review_open;
        if ui.selectable_label(open, if open { "Hide the list" } else { "Choose what to keep" }).on_hover_text("Lists every change with a tick box, so you can keep some and not others.").clicked() {
            self.tracks_ui.review_open = !open;
        }
    }

    /// The tree itself, under the song-draft bar, when open: "Keep these" on top (so it is in sight in a short
    /// window), then the lines, folded to their top level with a count of what is inside.
    pub(super) fn review_list(&mut self, ui: &mut Ui) {
        if !self.tracks_ui.review_open {
            return;
        }
        let Some(tv) = self.view.as_ref().and_then(|v| v.tracks.clone()) else { return };
        let Some(nodes) = tv.review.clone() else {
            self.tracks_ui.review_open = false;
            return;
        };
        // Fresh ticks for each new draft: lines that would undo the person's own changes start unticked.
        if self.tracks_ui.ticks_for != tv.rev {
            self.tracks_ui.ticks_for = tv.rev;
            self.tracks_ui.ticks = nodes.iter().map(|n| (n.path.clone(), !n.undoes)).collect();
        }
        ui.horizontal_wrapped(|ui| {
            let picked = chosen(&nodes, &self.tracks_ui.ticks);
            let none = picked.as_ref().is_some_and(|p| p.is_empty());
            let out = takes_out(&nodes, &self.tracks_ui.ticks);
            let title = if out.is_empty() { "Keep these".to_string() } else { format!("Keep these (takes {out} out)") };
            let keep = egui::Button::new(RichText::new(title).strong().color(Color32::from_gray(20))).fill(DRAFT);
            let tip = if out.is_empty() {
                "Keeps the ticked changes and puts the rest back the way they were.".to_string()
            } else {
                format!("Keeps the ticked changes. What you unticked goes back the way it was, so {out} come out of the song.")
            };
            let r = ui.add_enabled(!none && !self.busy(), keep).on_hover_text(tip);
            if none {
                r.on_disabled_hover_text("Nothing is ticked. To keep none of it, use \"Don't keep\".");
            } else if r.clicked() {
                let args = match &picked {
                    None => json!({}),
                    Some(p) => json!({ "paths": p }),
                };
                let say = match (&picked, out.is_empty()) {
                    (None, _) => "Kept all of your agent's changes.".to_string(),
                    (Some(_), true) => "Kept the ticked changes; the rest is back the way it was.".to_string(),
                    (Some(_), false) => format!("Kept the ticked changes; {out} came out of the song."),
                };
                self.call_with("keep_draft", args, super::Pending { say: Some(say), undo: Some(("keeping some of the changes".into(), None)) });
                self.tracks_ui.review_open = false;
            }
        });
        if nodes.iter().any(|n| n.undoes) {
            ui.label(RichText::new("Lines without a tick would undo something you changed yourself; tick them to take your agent's version anyway.").color(DRAFT).small());
        }
        let room = (ui.available_height() - 6.0).clamp(60.0, 260.0);
        egui::ScrollArea::vertical().id_salt("review-tree").max_height(room).auto_shrink([false, true]).show(ui, |ui| {
            let mut folded_under: Option<String> = None;
            for (i, n) in nodes.iter().enumerate() {
                if folded_under.as_ref().is_some_and(|f| is_under(&n.path, f)) {
                    continue;
                }
                folded_under = None;
                let inside = nodes[i + 1..].iter().filter(|c| is_under(&c.path, &n.path)).count();
                let fold_id = ui.id().with(("review-open", tv.rev, &n.path));
                let open = ui.data(|d| d.get_temp::<bool>(fold_id)).unwrap_or(false);
                if inside > 0 && !open {
                    folded_under = Some(n.path.clone());
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_space(16.0 * n.depth as f32);
                    if inside > 0 {
                        let arrow = if open { "v" } else { ">" };
                        if ui.add(egui::Button::new(RichText::new(arrow).monospace()).frame(false).min_size(egui::vec2(14.0, 0.0))).on_hover_text(if open { "Fold" } else { "Show what is inside" }).clicked() {
                            ui.data_mut(|d| d.insert_temp(fold_id, !open));
                        }
                    } else {
                        ui.add_space(18.0);
                    }
                    let ticks = &self.tracks_ui.ticks;
                    let on_at = |p: &str| ticks.get(p).copied().unwrap_or(true);
                    let below: Vec<&ReviewNode> = nodes.iter().filter(|c| is_under(&c.path, &n.path)).collect();
                    let all_on = on_at(&n.path) && below.iter().all(|c| on_at(&c.path));
                    let some_on = on_at(&n.path) || below.iter().any(|c| on_at(&c.path));
                    let (what, name) = describe(&n.path);
                    let text = plain_sounds(&n.text, &tv);
                    let mut label = if text.is_empty() { name.clone() } else { format!("{name}: {text}") };
                    if inside > 0 && !open {
                        label.push_str(&format!("  ({inside} {})", if inside == 1 { "change" } else { "changes" }));
                    }
                    let mut on = all_on;
                    let text = RichText::new(label).color(if n.undoes { DRAFT } else { ui.visuals().text_color() });
                    let r = ui.add(egui::Checkbox::new(&mut on, text).indeterminate(some_on && !all_on)).on_hover_text(what);
                    if r.changed() {
                        // A line takes everything under it along.
                        let ticks = &mut self.tracks_ui.ticks;
                        ticks.insert(n.path.clone(), on);
                        for c in below {
                            ticks.insert(c.path.clone(), on);
                        }
                    }
                });
            }
        });
    }
}

/// Whether keeping without this line leaves out something the agent brought in (a part, a track, an echo):
/// the server says so with `adds`, or the line starts with "added" / "new".
fn adds(n: &ReviewNode) -> bool {
    n.adds || {
        let t = n.text.trim_start().to_lowercase();
        t.starts_with("added") || t.starts_with("new")
    }
}

/// What the unticked lines take out of the song, in words ("2 parts and 1 track"), or "" when nothing.
pub fn takes_out(nodes: &[ReviewNode], ticks: &BTreeMap<String, bool>) -> String {
    let on = |p: &str| ticks.get(p).copied().unwrap_or(true);
    // "Parts" are the song's own sections to the person; a track's new notes in one part are "new playing".
    let (mut parts, mut tracks, mut echoes, mut playing) = (0, 0, 0, 0);
    for n in nodes.iter().filter(|n| !on(&n.path) && adds(n)) {
        // Counted once, at the top of what comes out.
        if nodes.iter().any(|a| is_under(&n.path, &a.path) && !on(&a.path) && adds(a)) {
            continue;
        }
        let kind = n.path.split(':').next().unwrap_or("");
        match (kind, path_depth(&n.path)) {
            ("track", 0) => tracks += 1,
            ("bus", 0) => echoes += 1,
            ("section", 0) => parts += 1,
            ("track", 1) | ("track", 2) => playing += 1,
            _ => {}
        }
    }
    let word = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut out = vec![];
    if parts > 0 {
        out.push(word(parts, "part", "parts"));
    }
    if tracks > 0 {
        out.push(word(tracks, "track", "tracks"));
    }
    if echoes > 0 {
        out.push(word(echoes, "echo", "echoes"));
    }
    if playing > 0 {
        out.push(if playing == 1 { "one track's new playing in one part".to_string() } else { format!("new playing in {playing} places") });
    }
    match out.len() {
        0 => String::new(),
        1 => out.remove(0),
        _ => {
            let last = out.pop().unwrap();
            format!("{} and {last}", out.join(", "))
        }
    }
}

/// A line's name in plain words, and what kind of thing it is, from its path.
fn describe(path: &str) -> (String, String) {
    let parts: Vec<&str> = path.split('/').collect();
    let head = parts[0];
    let (kind, name) = head.split_once(':').unwrap_or((head, ""));
    let base = match kind {
        "song" => ("The song as a whole: its name, key, order and ending.".to_string(), "The song".to_string()),
        "section" => (format!("The part {}: its length, tempo and chords.", crate::builder::part_title(name)), crate::builder::part_title(name)),
        "bus" => (format!("{name}, where tracks send or play into."), name.to_string()),
        "track" => (format!("The track {name}."), name.to_string()),
        _ => (path.to_string(), path.to_string()),
    };
    match parts.len() {
        1 => base,
        2 => (format!("{} in {}.", base.1, crate::builder::part_title(parts[1])), crate::builder::part_title(parts[1])),
        _ => {
            let leaf = parts[2..].join(" ");
            let leaf = match leaf.strip_prefix("curve:") {
                Some(param) => format!("{}, over time", super::editor::param_words(param)),
                None if leaf == "main" => "Notes".to_string(),
                None => leaf,
            };
            (format!("{} in {}: {}.", base.1, crate::builder::part_title(parts[1]), leaf), leaf)
        }
    }
}

/// A change line with sound names ("kit:club") swapped for the names the person sees.
fn plain_sounds(text: &str, tv: &super::tracks::TracksView) -> String {
    text.split(' ')
        .map(|w| {
            let core = w.trim_end_matches([',', ';', '.']);
            if tv.sounds.iter().any(|s| s.name == core) && core.contains(':') {
                format!("{}{}", tv.sound_label(core), &w[core.len()..])
            } else {
                w.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(path: &str, undoes: bool) -> ReviewNode {
        ReviewNode { path: path.into(), text: String::new(), depth: path_depth(path), undoes, adds: false }
    }

    #[test]
    fn unticked_new_things_are_named_on_the_button() {
        let mut nodes = vec![n("track:Kick", false), n("track:Kick/drop-1", false), n("track:Pad", false), n("bus:Verb", false)];
        nodes[1].text = "added: 8 bars".into();
        nodes[2].adds = true;
        nodes[3].text = "new".into();
        let mut ticks: BTreeMap<String, bool> = nodes.iter().map(|x| (x.path.clone(), true)).collect();
        assert_eq!(takes_out(&nodes, &ticks), "");
        for p in ["track:Kick/drop-1", "track:Pad", "bus:Verb"] {
            ticks.insert(p.into(), false);
        }
        assert_eq!(takes_out(&nodes, &ticks), "1 track, 1 echo and one track's new playing in one part");
        // A whole new part of the song is a part.
        nodes.push(n("section:bridge", false));
        nodes[4].adds = true;
        ticks.insert("section:bridge".into(), false);
        assert_eq!(takes_out(&nodes, &ticks), "1 part, 1 track, 1 echo and one track's new playing in one part");
    }

    #[test]
    fn the_tree_reads_flat_or_nested() {
        let flat = parse_review(&json!({"nodes": [{"path": "song", "change": "order"}, {"path": "track:Kick/drop-1", "change": "+96 notes", "undoes": true}]}));
        assert_eq!(flat.len(), 2);
        assert_eq!(flat[1].depth, 1);
        assert!(flat[1].undoes);
        let nested = parse_review(&json!([{"path": "track:Kick", "text": "new", "children": [{"path": "track:Kick/a", "text": "x"}]}]));
        assert_eq!(nested.iter().map(|x| x.depth).collect::<Vec<_>>(), vec![0, 1]);
    }

    #[test]
    fn whole_lines_send_only_their_top() {
        let nodes = vec![n("song", false), n("track:Kick", false), n("track:Kick/a", false), n("track:Kick/a/main", false), n("track:Kick/b", true), n("track:Kickback", false)];
        let mut ticks: BTreeMap<String, bool> = nodes.iter().map(|x| (x.path.clone(), true)).collect();
        assert_eq!(chosen(&nodes, &ticks), None);
        ticks.insert("track:Kick/b".into(), false);
        assert_eq!(chosen(&nodes, &ticks).unwrap(), vec!["song", "track:Kick/a", "track:Kickback"]);
        ticks.insert("song".into(), false);
        assert!(!chosen(&nodes, &ticks).unwrap().contains(&"song".to_string()));
        assert!(is_under("track:Kick/a", "track:Kick") && !is_under("track:Kickback", "track:Kick"));
    }

    #[test]
    fn lines_use_plain_words() {
        assert_eq!(describe("track:Pad").1, "Pad");
        assert_eq!(describe("track:Pad/chorus/main").1, "Notes");
        assert_eq!(describe("track:Pad/chorus/curve:level").1, "How loud, over time");
    }
}
