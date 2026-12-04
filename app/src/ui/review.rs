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

/// The kinds of thing the list is grouped by, in the order they are shown.
pub const GROUPS: [&str; 8] = ["Drums", "Bass", "Chords and keys", "Leads", "Voices", "Effects", "Echoes and groups", "The song"];

/// Which group a top line belongs to: by the track's role, the band part it came from, its sound, then its name.
pub fn group_of(path: &str, track: Option<&::song::tracks::Track>) -> usize {
    let head = path.split('/').next().unwrap_or(path);
    let (kind, name) = head.split_once(':').unwrap_or((head, ""));
    match kind {
        "song" | "section" => return 7,
        "bus" => return 6,
        _ => {}
    }
    let role = track.map(|t| t.role.to_lowercase()).unwrap_or_default();
    let sound = track.map(|t| t.sound.to_lowercase()).unwrap_or_default();
    let by_role = match role.as_str() {
        "drums" | "percussion" | "perc" | "kit" => Some(0),
        "bass" => Some(1),
        "chords" | "keys" | "guitar" | "pad" | "strings" => Some(2),
        "lead" | "melody" | "arp" => Some(3),
        "vocal" | "voice" | "vocals" => Some(4),
        "fx" | "riser" | "effects" => Some(5),
        _ => None,
    };
    if let Some(g) = by_role {
        return g;
    }
    if sound.starts_with("kit:") {
        return 0;
    }
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w) || sound.contains(w));
    if has(&["kick", "snare", "hat", "clap", "perc", "drum", "tom", "cymbal", "ride", "crash", "shaker", "rim", "conga", "bongo", "tamb"]) {
        0
    } else if has(&["bass", "sub", "808"]) {
        1
    } else if has(&["vox", "vocal", "voice", "choir", "sing", "gang", "chant", "shout", "adlib"]) {
        4
    } else if has(&["riser", "sweep", "fx", "noise", "impact", "whoosh", "downlifter", "uplifter", "crazy", "drop"]) {
        5
    } else if has(&["key", "piano", "chord", "pad", "organ", "string", "violin", "guitar", "rhodes", "stab"]) {
        2
    } else {
        3
    }
}

/// How many things the list shows, for the card's title: "27 tracks and 2 echoes changed".
pub fn count_title(nodes: &[ReviewNode]) -> Option<String> {
    let (mut tracks, mut echoes, mut parts, mut song) = (0, 0, 0, false);
    for n in nodes.iter().filter(|n| n.depth == 0) {
        match n.path.split(':').next().unwrap_or("") {
            "track" => tracks += 1,
            "bus" => echoes += 1,
            "section" => parts += 1,
            "song" => song = true,
            _ => {}
        }
    }
    let word = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut out = vec![];
    if tracks > 0 {
        out.push(word(tracks, "track", "tracks"));
    }
    if parts > 0 {
        out.push(word(parts, "part", "parts"));
    }
    if echoes > 0 {
        out.push(word(echoes, "echo or group", "echoes and groups"));
    }
    if song {
        out.push("the song's order".to_string());
    }
    let n = out.len();
    if n == 0 {
        return None;
    }
    let list = if n == 1 { out.remove(0) } else { format!("{} and {}", out[..n - 1].join(", "), out[n - 1]) };
    Some(format!("{list} changed"))
}

/// What "Keep these" does, in full: "Keeps Drums and Bass; the other 19 tracks stay as they were." Names the
/// groups with something ticked, and counts the top lines with nothing ticked under them.
pub fn keep_words(nodes: &[ReviewNode], group: &[usize], ticks: &BTreeMap<String, bool>) -> String {
    let on = |p: &str| ticks.get(p).copied().unwrap_or(true);
    let mut kept_groups: Vec<usize> = vec![];
    let (mut tracks, mut echoes, mut parts, mut song) = (0, 0, 0, false);
    for (i, n) in nodes.iter().enumerate().filter(|(_, n)| n.depth == 0) {
        let any = on(&n.path) || nodes.iter().any(|c| is_under(&c.path, &n.path) && on(&c.path));
        if any {
            if !kept_groups.contains(&group[i]) {
                kept_groups.push(group[i]);
            }
            continue;
        }
        match n.path.split(':').next().unwrap_or("") {
            "track" => tracks += 1,
            "bus" => echoes += 1,
            "section" => parts += 1,
            _ => song = true,
        }
    }
    if tracks + echoes + parts == 0 && !song {
        return "Keeps every change in the list.".to_string();
    }
    kept_groups.sort();
    let names: Vec<String> = kept_groups.iter().map(|&g| GROUPS[g].to_string()).collect();
    let kept = if names.is_empty() { "nothing from the list".to_string() } else { and_words(&names) };
    let word = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut rest = vec![];
    if tracks > 0 {
        rest.push(word(tracks, "track", "tracks"));
    }
    if parts > 0 {
        rest.push(word(parts, "part", "parts"));
    }
    if echoes > 0 {
        rest.push(word(echoes, "echo or group", "echoes and groups"));
    }
    if song {
        rest.push("the song's order".to_string());
    }
    let many = tracks + echoes + parts + usize::from(song) > 1;
    if many {
        format!("Keeps {kept}; the other {} stay as they were.", and_words(&rest))
    } else {
        // "the other 1 track" reads oddly: name the one thing left alone.
        let one = rest.first().map(|w| w.trim_start_matches("1 ").to_string()).unwrap_or_default();
        format!("Keeps {kept}; the other {one} stays as it was.")
    }
}

fn and_words(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// One shown row: its node index, or a group header.
enum RowKind {
    Group(usize),
    Line(usize),
}

impl St {
    /// The button on the song-draft card that opens the list (it closes with Keep these, Don't keep or Esc).
    pub(super) fn review_button(&mut self, ui: &mut Ui) {
        let Some(nodes) = self.view.as_ref().and_then(|v| v.tracks.as_ref()).and_then(|t| t.review.clone()) else { return };
        if nodes.len() < 2 || self.tracks_ui.review_open {
            return;
        }
        if ui.button("Choose what to keep").on_hover_text("Lists every change, grouped as drums, bass, chords and so on, with a tick box on each, so you can keep some and not others.").clicked() {
            self.tracks_ui.review_open = true;
        }
    }

    /// The song as the person last kept it, read once per draft, to say "louder" or "moved left".
    fn kept_song(&self, ui: &Ui, rev: u64) -> Option<std::sync::Arc<::song::model::Song>> {
        let id = egui::Id::new(("review-kept-song", rev));
        if let Some(s) = ui.data(|d| d.get_temp::<Option<std::sync::Arc<::song::model::Song>>>(id)) {
            return s;
        }
        let s = std::fs::read(self.project.join("accepted-song.json")).ok().and_then(|b| serde_json::from_slice::<::song::model::Song>(&b).ok()).map(std::sync::Arc::new);
        ui.data_mut(|d| d.insert_temp(id, s.clone()));
        s
    }

    /// The list itself, in the song-draft card, when open: "Keep these" on top, a tick for everything, then the
    /// changes grouped by what they are (Drums, Bass, ...), each group with one tick for all in it. Each line is one
    /// row, cut to the width with the whole of it on hover.
    pub(super) fn review_list(&mut self, ui: &mut Ui) {
        if !self.tracks_ui.review_open {
            return;
        }
        let Some(tv) = self.view.as_ref().and_then(|v| v.tracks.clone()) else { return };
        let Some(nodes) = tv.review.clone() else {
            self.tracks_ui.review_open = false;
            return;
        };
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) && !super::typing_now(ui.ctx()) {
            self.tracks_ui.review_open = false;
            return;
        }
        // Fresh ticks for each new draft: lines that would undo the person's own changes start unticked.
        if self.tracks_ui.ticks_for != tv.rev {
            self.tracks_ui.ticks_for = tv.rev;
            self.tracks_ui.ticks = nodes.iter().map(|n| (n.path.clone(), !n.undoes)).collect();
        }
        let old = self.kept_song(ui, tv.rev);
        // Each top line's group.
        let track_of = |name: &str| tv.tracks.iter().find(|t| t.name == name).or_else(|| old.as_ref().and_then(|o| o.tracks.iter().find(|t| t.name == name)));
        let group: Vec<usize> = nodes
            .iter()
            .map(|n| {
                let head = n.path.split('/').next().unwrap_or(&n.path);
                group_of(head, head.strip_prefix("track:").and_then(|x| track_of(x)))
            })
            .collect();
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let full = keep_words(&nodes, &group, &self.tracks_ui.ticks);
            let picked = chosen(&nodes, &self.tracks_ui.ticks);
            let none = picked.as_ref().is_some_and(|p| p.is_empty());
            let out = takes_out(&nodes, &self.tracks_ui.ticks);
            let title = "Keep these";
            let keep = egui::Button::new(RichText::new(title).strong().color(Color32::from_gray(20))).fill(DRAFT);
            let tip = if out.is_empty() { full.clone() } else { format!("{full} So {out} come out of the song.") };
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
                    (Some(_), true) => full.replacen("Keeps", "Kept", 1).replace(" stay as ", " stayed as ").replace(" stays as ", " stayed as "),
                    (Some(_), false) => format!("{} So {out} came out of the song.", full.replacen("Keeps", "Kept", 1).replace(" stay as ", " stayed as ").replace(" stays as ", " stayed as ")),
                };
                self.call_with("keep_draft", args, super::Pending { say: Some(say), undo: Some(("keeping some of the changes".into(), None)) });
                self.tracks_ui.review_open = false;
            }
            // The card's own Keep and Don't keep step aside while the list is open; Don't keep stays here.
            if self.view.as_ref().and_then(|v| v.song_draft.as_ref()).is_some_and(|d| d.can_go_back)
                && ui.button("Don't keep").on_hover_text("Puts the song back to what you had before these changes. Cmd+Z brings them back.").clicked()
            {
                self.tracks_ui.review_open = false;
                self.call_with("reject_song", json!({}), super::Pending { say: None, undo: Some(("\"Don't keep\" (your agent's changes are back)".to_string(), None)) });
            }
        });
        if nodes.iter().any(|n| n.undoes) {
            ui.add(egui::Label::new(RichText::new("Some lines start without a tick: keeping them would undo a change you made yourself. Tick one to take your agent's version instead.").color(DRAFT).small()).wrap());
        }
        // The rows shown: everything, each group, then its lines (folded to the top line unless opened).
        let rev = tv.rev;
        let open_id = |key: &str| egui::Id::new(("review-open", rev, key.to_string()));
        let is_open = |ui: &Ui, key: &str, default: bool| ui.data(|d| d.get_temp::<bool>(open_id(key))).unwrap_or(default);
        let mut rows: Vec<RowKind> = vec![];
        for g in 0..GROUPS.len() {
            let mine: Vec<usize> = (0..nodes.len()).filter(|&i| group[i] == g).collect();
            if mine.is_empty() {
                continue;
            }
            rows.push(RowKind::Group(g));
            if !is_open(ui, GROUPS[g], true) {
                continue;
            }
            let mut folded_under: Option<&str> = None;
            for &i in &mine {
                let n = &nodes[i];
                if folded_under.is_some_and(|f| is_under(&n.path, f)) {
                    continue;
                }
                folded_under = None;
                let inside = nodes.iter().any(|c| is_under(&c.path, &n.path));
                if inside && !is_open(ui, &n.path, false) {
                    folded_under = Some(&n.path);
                }
                rows.push(RowKind::Line(i));
            }
        }
        let on_at = |ticks: &BTreeMap<String, bool>, p: &str| ticks.get(p).copied().unwrap_or(true);
        // Everything: one tick to clear the list, then tick the groups to keep.
        let row_h = 20.0;
        let mut set: Vec<(Vec<String>, bool)> = vec![];
        {
            let ticks = &self.tracks_ui.ticks;
            let all_on = nodes.iter().all(|n| on_at(ticks, &n.path));
            let some_on = nodes.iter().any(|n| on_at(ticks, &n.path));
            let mut on = all_on;
            ui.horizontal(|ui| {
                if ui.add(egui::Checkbox::new(&mut on, RichText::new("Everything").strong()).indeterminate(some_on && !all_on)).on_hover_text("Ticks or unticks every change. To keep only the drums and bass: untick this, then tick Drums and Bass.").changed() {
                    set.push((nodes.iter().map(|n| n.path.clone()).collect(), on));
                }
            });
        }
        let room = (ui.available_height() - 4.0).max(80.0);
        egui::ScrollArea::vertical().id_salt("review-tree").max_height(room).auto_shrink([false, true]).show_rows(ui, row_h, rows.len(), |ui, range| {
            for r in &rows[range] {
                let ticks = &self.tracks_ui.ticks;
                let (indent, key, paths, label, tip, can_fold, open_default): (f32, String, Vec<String>, String, String, bool, bool) = match r {
                    RowKind::Group(g) => {
                        let mine: Vec<&ReviewNode> = (0..nodes.len()).filter(|&i| group[i] == *g).map(|i| &nodes[i]).collect();
                        let tops = mine.iter().filter(|n| n.depth == 0).count();
                        let what = match *g {
                            6 => if tops == 1 { "1 echo or group".to_string() } else { format!("{tops} echoes and groups") },
                            7 => if tops == 1 { "1 change".to_string() } else { format!("{tops} changes") },
                            _ => if tops == 1 { "1 track".to_string() } else { format!("{tops} tracks") },
                        };
                        let names: Vec<String> = mine.iter().filter(|n| n.depth == 0).map(|n| describe(&n.path).1).collect();
                        (0.0, GROUPS[*g].to_string(), mine.iter().map(|n| n.path.clone()).collect(), format!("{}  ({what})", GROUPS[*g]), names.join(", "), true, true)
                    }
                    RowKind::Line(i) => {
                        let n = &nodes[*i];
                        let below: Vec<String> = nodes.iter().filter(|c| is_under(&c.path, &n.path)).map(|c| c.path.clone()).collect();
                        let (what, name) = describe(&n.path);
                        let text = plain_line(n, &tv, old.as_deref());
                        let mut label = if text.is_empty() { name } else { format!("{name}: {text}") };
                        let open = is_open(ui, &n.path, false);
                        if !below.is_empty() && !open {
                            let k = below.len();
                            label.push_str(&format!("  ({k} {})", if k == 1 { "change" } else { "changes" }));
                        }
                        let mut paths = vec![n.path.clone()];
                        paths.extend(below.iter().cloned());
                        let fold = paths.len() > 1;
                        (18.0 + 16.0 * n.depth as f32, n.path.clone(), paths, label.clone(), format!("{label}\n{what}"), fold, false)
                    }
                };
                let all_on = paths.iter().all(|p| on_at(ticks, p));
                let some_on = paths.iter().any(|p| on_at(ticks, p));
                let undoes = matches!(r, RowKind::Line(i) if nodes[*i].undoes);
                let strong = matches!(r, RowKind::Group(_));
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), row_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_space(indent);
                    if can_fold {
                        let open = is_open(ui, &key, open_default);
                        if ui.add(egui::Button::new(RichText::new(if open { "v" } else { ">" }).monospace()).frame(false).min_size(egui::vec2(14.0, 0.0))).on_hover_text(if open { "Fold" } else { "Show what is inside" }).clicked() {
                            ui.data_mut(|d| d.insert_temp(open_id(&key), !open));
                        }
                    } else {
                        ui.add_space(18.0);
                    }
                    let mut on = all_on;
                    if ui.add(egui::Checkbox::without_text(&mut on).indeterminate(some_on && !all_on)).changed() {
                        set.push((paths.clone(), on));
                    }
                    let mut text = RichText::new(&label).color(if undoes { DRAFT } else { ui.visuals().text_color() });
                    if strong {
                        text = text.strong();
                    }
                    let lr = ui.add(egui::Label::new(text).truncate().sense(egui::Sense::click())).on_hover_text(&tip);
                    if lr.clicked() {
                        set.push((paths.clone(), !all_on));
                    }
                });
            }
        });
        // A line takes everything under it along.
        for (paths, on) in set {
            for p in paths {
                self.tracks_ui.ticks.insert(p, on);
            }
        }
    }
}

/// A line of the list in the words the person uses: "louder, moved left; new playing in Verse 1 and Drop 3",
/// "new track", "12 new notes", "new echo".
fn plain_line(n: &ReviewNode, tv: &super::tracks::TracksView, old: Option<&::song::model::Song>) -> String {
    let t = plain_sounds(&n.text, tv);
    let head = n.path.split('/').next().unwrap_or(&n.path);
    let (kind, name) = head.split_once(':').unwrap_or((head, ""));
    let depth = path_depth(&n.path);
    let tt = t.trim();
    if tt == "removed" {
        return match (kind, depth) {
            ("track", 0) => "taken out".into(),
            ("bus", 0) => "taken out".into(),
            ("section", 0) => "part taken out".into(),
            _ => "taken out".into(),
        };
    }
    if depth == 0 && (tt == "added" || tt.starts_with("added,") || tt.starts_with("added:")) {
        let rest = tt.trim_start_matches("added").trim_start_matches([',', ':']).trim();
        let what = match kind {
            "track" => "new track",
            "bus" => "new echo or group",
            "section" => "new part",
            _ => "new",
        };
        let rest = rest.replace(" at ", ", ").replace("plays ", "plays ");
        return if rest.is_empty() { what.into() } else { format!("{what}, {rest}") };
    }
    if depth > 0 {
        // A track's part or one clip: counts of notes in plain words.
        let (pre, body) = if let Some(r) = tt.strip_prefix("added:") { ("new clip, ", r.trim()) } else if let Some(r) = tt.strip_prefix("changed:") { ("", r.trim()) } else { ("", tt) };
        return format!("{pre}{}", count_words(body));
    }
    // A track's, echo's or the song's own settings.
    let new_track = if kind == "track" { tv.tracks.iter().find(|x| x.name == name) } else { None };
    let old_track = old.and_then(|o| o.tracks.iter().find(|x| x.name == name).or_else(|| new_track.and_then(|nt| o.tracks.iter().find(|x| x.id == nt.id))));
    let new_bus = if kind == "bus" { tv.buses.iter().find(|x| x.name == name) } else { None };
    let old_bus = old.and_then(|o| o.buses.iter().find(|x| x.name == name));
    let mut out: Vec<String> = vec![];
    for piece in tt.split("; ") {
        if let Some(from) = piece.strip_prefix("renamed from ") {
            out.push(format!("was called {from}"));
        } else if let Some(secs) = piece.strip_prefix("changes in ") {
            let names: Vec<String> = secs.split(", ").map(crate::builder::part_title).collect();
            out.push(match names.len() {
                0 => "new playing".into(),
                1..=3 => format!("new playing in {}", and_list(&names)),
                k => format!("new playing in {k} parts"),
            });
        } else if let Some(fields) = piece.strip_suffix(" changed") {
            for f in fields.split(", ") {
                let level = |o: Option<f32>, n: Option<f32>| match (o, n) {
                    (Some(a), Some(b)) if b > a + 0.05 => "louder".to_string(),
                    (Some(a), Some(b)) if b < a - 0.05 => "quieter".to_string(),
                    _ => "loudness".to_string(),
                };
                let pan = |o: Option<f32>, n: Option<f32>| match (o, n) {
                    (Some(a), Some(b)) if b < a => "moved left".to_string(),
                    (Some(a), Some(b)) if b > a => "moved right".to_string(),
                    _ => "moved".to_string(),
                };
                let w = match f.trim() {
                    "level" => level(old_track.map(|x| x.level_db).or(old_bus.map(|x| x.level_db)), new_track.map(|x| x.level_db).or(new_bus.map(|x| x.level_db))),
                    "pan" => pan(old_track.map(|x| x.pan).or(old_bus.map(|x| x.pan)), new_track.map(|x| x.pan).or(new_bus.map(|x| x.pan))),
                    "sends" => "sends to echoes".into(),
                    "fx" => "effects".into(),
                    "duck" => "ducking".into(),
                    "sound" => "a new sound".into(),
                    "out" => "plays into another group".into(),
                    "mute" => "muted or unmuted".into(),
                    "solo" => "solo".into(),
                    "color" => "colour".into(),
                    "role" => continue,
                    "kit levels" | "mics" => "drum balance".into(),
                    "bars" => "length".into(),
                    "tempo" => "speed".into(),
                    "chords" => "chords".into(),
                    "order" => "order of parts".into(),
                    "key" => "key".into(),
                    other => other.replace("_", " "),
                };
                out.push(w);
            }
        } else if !piece.is_empty() {
            out.push(piece.to_string());
        }
    }
    out.join(", ")
}

/// "96 notes (+96)" as "96 new notes"; "(+3)" as "3 more notes"; "(-2)" as "2 fewer notes".
fn count_words(t: &str) -> String {
    t.split(", ")
        .map(|p| {
            let (main, delta) = match p.split_once(" (") {
                Some((m, d)) => (m, d.trim_end_matches(')')),
                None => (p, ""),
            };
            let mut words = main.splitn(2, ' ');
            let total: usize = words.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            let what = words.next().unwrap_or("").to_string();
            let what = what.replace("curve", "change over time").replace("audio clip", "recording");
            let plural = |k: usize| if k == 1 { what.trim_end_matches('s').to_string() } else if what.ends_with('s') { what.clone() } else { format!("{what}s") };
            match delta.chars().next() {
                Some('+') => {
                    let k: usize = delta[1..].parse().unwrap_or(0);
                    if k == total { format!("{k} new {}", plural(k)) } else { format!("{k} more {}", plural(k)) }
                }
                Some('-') => {
                    let k: usize = delta[1..].parse().unwrap_or(0);
                    if total == 0 { format!("all {k} {} taken out", plural(k)) } else { format!("{k} fewer {}", plural(k)) }
                }
                _ if main == "emptied" => "emptied".into(),
                _ => format!("{main} changed"),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn and_list(v: &[String]) -> String {
    match v.len() {
        0 => String::new(),
        1 => v[0].clone(),
        n => format!("{} and {}", v[..n - 1].join(", "), v[n - 1]),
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
    fn keep_these_says_what_it_keeps_in_full() {
        let nodes = vec![n("track:Kick", false), n("track:Kick/drop-1", false), n("track:Sub", false), n("track:Pad", false), n("track:Lead", false), n("bus:Verb", false)];
        let group = vec![0, 0, 1, 2, 3, 6];
        let mut ticks: BTreeMap<String, bool> = nodes.iter().map(|x| (x.path.clone(), true)).collect();
        assert_eq!(keep_words(&nodes, &group, &ticks), "Keeps every change in the list.");
        for p in ["track:Pad", "track:Lead", "bus:Verb"] {
            ticks.insert(p.into(), false);
        }
        assert_eq!(keep_words(&nodes, &group, &ticks), "Keeps Drums and Bass; the other 2 tracks and 1 echo or group stay as they were.");
        // Only the drum's line under Kick ticked still keeps Drums.
        ticks.insert("track:Kick".into(), false);
        ticks.insert("bus:Verb".into(), true);
        ticks.insert("track:Sub".into(), false);
        assert_eq!(keep_words(&nodes, &group, &ticks), "Keeps Drums and Echoes and groups; the other 3 tracks stay as they were.");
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
        assert_eq!(count_words("96 notes (+96)"), "96 new notes");
        assert_eq!(count_words("12 notes (+3)"), "3 more notes");
        assert_eq!(count_words("10 notes (-1)"), "1 fewer note");
    }

    #[test]
    fn lines_group_by_what_they_are() {
        let t = |name: &str, role: &str, sound: &str| ::song::tracks::Track { name: name.into(), role: role.into(), sound: sound.into(), ..Default::default() };
        assert_eq!(GROUPS[group_of("track:Kick", Some(&t("Kick", "", "kit:club")))], "Drums");
        assert_eq!(GROUPS[group_of("track:Low", Some(&t("Low", "bass", "")))], "Bass");
        assert_eq!(GROUPS[group_of("track:Gang Left", None)], "Voices");
        assert_eq!(GROUPS[group_of("bus:Verb", None)], "Echoes and groups");
        assert_eq!(GROUPS[group_of("section:drop-3", None)], "The song");
        let nodes = vec![n("track:Kick", false), n("track:Kick/a", false), n("track:Pad", false), n("bus:Verb", false)];
        assert_eq!(count_title(&nodes).unwrap(), "2 tracks and 1 echo or group changed");
    }
}
