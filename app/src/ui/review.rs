//! Choosing which of an agent's waiting song changes to keep: the `review_draft` tree with a tick box on each
//! line, and "Keep these" (`keep_draft` with the ticked paths). It opens under the song-draft bar.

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
    out.push(ReviewNode { path, text, depth, undoes });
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

    /// The tree itself, under the song-draft bar, when open.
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
        if nodes.iter().any(|n| n.undoes) {
            ui.label(RichText::new("Lines without a tick would undo something you changed yourself; tick them to take your agent's version anyway.").color(DRAFT).small());
        }
        egui::ScrollArea::vertical().id_salt("review-tree").max_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
            for n in &nodes {
                ui.horizontal(|ui| {
                    ui.add_space(14.0 * n.depth as f32);
                    let mut on = self.tracks_ui.ticks.get(&n.path).copied().unwrap_or(true);
                    let (what, name) = describe(&n.path);
                    let text = plain_sounds(&n.text, &tv);
                    let label = if text.is_empty() { name.clone() } else { format!("{name}: {text}") };
                    let text = RichText::new(label).color(if n.undoes { DRAFT } else { ui.visuals().text_color() });
                    let r = ui.checkbox(&mut on, text).on_hover_text(what);
                    if r.changed() {
                        // A line takes everything under it along.
                        let ticks = &mut self.tracks_ui.ticks;
                        ticks.insert(n.path.clone(), on);
                        for c in nodes.iter().filter(|c| is_under(&c.path, &n.path)) {
                            ticks.insert(c.path.clone(), on);
                        }
                    }
                });
            }
        });
        ui.horizontal(|ui| {
            let picked = chosen(&nodes, &self.tracks_ui.ticks);
            let none = picked.as_ref().is_some_and(|p| p.is_empty());
            let keep = egui::Button::new(RichText::new("Keep these").strong().color(Color32::from_gray(20))).fill(DRAFT);
            let r = ui.add_enabled(!none && !self.busy(), keep).on_hover_text("Keeps the ticked changes and puts the rest back the way they were.");
            if none {
                r.on_disabled_hover_text("Nothing is ticked. To keep none of it, use \"Undo song changes\".");
            } else if r.clicked() {
                let n = picked.as_ref().map(|p| p.len());
                let args = match &picked {
                    None => json!({}),
                    Some(p) => json!({ "paths": p }),
                };
                let say = match n {
                    None => "Kept all of your agent's changes.".to_string(),
                    Some(_) => "Kept the ticked changes; the rest is back the way it was.".to_string(),
                };
                self.call_with("keep_draft", args, super::Pending { say: Some(say), undo: Some(("keeping some of the changes".into(), None)) });
                self.tracks_ui.review_open = false;
            }
            if ui.small_button("Tick all").clicked() {
                for n in &nodes {
                    self.tracks_ui.ticks.insert(n.path.clone(), true);
                }
            }
            if ui.small_button("Untick all").clicked() {
                for n in &nodes {
                    self.tracks_ui.ticks.insert(n.path.clone(), false);
                }
            }
        });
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
        ReviewNode { path: path.into(), text: String::new(), depth: path_depth(path), undoes }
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
