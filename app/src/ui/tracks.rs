//! Free tracks in the window: one row per track under the band lanes of the Song tab (a cell per part showing
//! its notes, recordings and moving settings), and their strips in the Mixer. Every change goes through the
//! same tools an agent calls (`add_track`, `set_track`, `set_clip`, ...), as the person. See `docs/song-v2.md`.

use super::St;
use crate::builder::{SongView, View};
use crate::widgets::{BRAND, dim};
use egui::{Color32, RichText, Stroke, Ui, vec2};
use serde_json::{Value, json};
use song::tracks::{Bus, Clip, Key, Track};
use std::collections::BTreeMap;
use std::sync::Arc;

/// What the window needs of one part to place a track's clips in it.
#[derive(Clone, Debug, Default)]
pub struct SecInfo {
    pub bars: u32,
    /// Quarter beats in a bar.
    pub bar_q: f64,
    pub tempo: f64,
}

impl SecInfo {
    pub fn ticks(&self) -> i64 {
        (self.bars as f64 * self.bar_q * song::TPQ as f64).round() as i64
    }
    pub fn bar_ticks(&self) -> i64 {
        (self.bar_q * song::TPQ as f64).round() as i64
    }
}

/// A sound a track can play: what `sound` is set to, how to show it, and a kit's rows.
#[derive(Clone, Debug, Default)]
pub struct Sound {
    pub name: String,
    pub label: String,
    pub rows: Vec<String>,
}

/// The free tracks of the song as the window draws them, worked out once per song version.
#[derive(Clone, Default)]
pub struct TracksView {
    pub rev: u64,
    pub tracks: Vec<Track>,
    pub buses: Vec<Bus>,
    pub secs: BTreeMap<String, SecInfo>,
    pub sounds: Vec<Sound>,
    /// The agent's waiting changes as a tree, when there are some and they could be read.
    pub review: Option<Vec<super::review::ReviewNode>>,
}

/// Where a kit row comes in its kit: the order of the kit's own file for the built-in kits (the list of rows
/// arrives sorted by name), and drums-first for the others.
pub fn kit_rank(sound: &str, row: &str) -> usize {
    let list: &[&str] = match sound {
        "kit:naked-drums" => &sj::track_check::NAKED_ROWS,
        "kit:club" => &sj::track_check::CLUB_ROWS,
        _ => &["kick", "snare", "clap", "rim", "snap", "hat", "open-hat", "shaker", "ride", "crash", "tom"],
    };
    if let Some(i) = list.iter().position(|x| *x == row) {
        return i;
    }
    list.iter().position(|x| row.starts_with(x)).map(|i| i + list.len()).unwrap_or(usize::MAX / 2)
}

/// The rows the editor shows before anything is written: the plain drum rows the kit has, else its first four.
pub fn core_rows(rows: &[String]) -> Vec<String> {
    let core: Vec<String> = ["kick", "snare", "clap", "hat", "open-hat"].iter().filter(|c| rows.iter().any(|r| r == *c)).map(|c| c.to_string()).collect();
    if core.is_empty() { rows.iter().take(4).cloned().collect() } else { core }
}

impl TracksView {
    pub fn track(&self, id: &str) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    /// The named rows a track plays: its kit's rows in the kit's own order (kick first), then any other row
    /// its notes use.
    pub fn rows_of(&self, t: &Track) -> Vec<String> {
        let mut rows: Vec<String> = self.sounds.iter().find(|s| s.name == t.sound).map(|s| s.rows.clone()).unwrap_or_default();
        rows.sort_by_key(|r| kit_rank(&t.sound, r));
        for clips in t.parts.values() {
            for c in clips {
                if let Clip::Notes(n) = c {
                    for note in &n.notes {
                        if let Key::Row(r) = &note.key {
                            if !rows.contains(r) {
                                rows.push(r.clone());
                            }
                        }
                    }
                }
            }
        }
        rows
    }

    /// True when the track plays named rows (a kit) rather than pitches.
    pub fn is_kit(&self, t: &Track) -> bool {
        t.sound.starts_with("kit:") || t.parts.values().flatten().any(|c| matches!(c, Clip::Notes(n) if n.notes.iter().any(|x| matches!(x.key, Key::Row(_)))))
    }

    pub fn sound_label(&self, name: &str) -> String {
        if name.is_empty() {
            return "no sound".into();
        }
        self.sounds.iter().find(|s| s.name == name).map(|s| s.label.clone()).unwrap_or_else(|| name.trim_start_matches("custom:").to_string())
    }
}

thread_local! {
    static CACHE: std::cell::RefCell<Option<(String, Arc<TracksView>)>> = const { std::cell::RefCell::new(None) };
}

/// The free tracks of `song` for the window (None when there is no song). Run on the builder thread.
pub fn view_for(ctx: &mut sj::ctx::Ctx, song: Option<&song::Song>, draft: bool) -> Option<Arc<TracksView>> {
    let song = song?;
    let dir = ctx.session.dir.clone();
    let draft_stamp = if draft { std::fs::metadata(song::draft::path(&dir)).and_then(|m| m.modified()).map(|t| format!("{t:?}")).unwrap_or_default() } else { String::new() };
    let lib_stamp = std::fs::metadata(song::tracks::Library::path(&dir)).and_then(|m| m.modified()).map(|t| format!("{t:?}")).unwrap_or_default();
    let key = format!("{}|{}|{draft}|{draft_stamp}|{lib_stamp}", dir.display(), song.rev);
    if let Some(v) = CACHE.with(|c| c.borrow().as_ref().filter(|(k, _)| *k == key).map(|(_, v)| v.clone())) {
        return Some(v);
    }
    let secs = song.sections.iter().map(|s| (s.id.clone(), SecInfo { bars: s.bars, bar_q: s.meter[0] as f64 * 4.0 / s.meter[1].max(1) as f64, tempo: s.tempo })).collect();
    let mut sounds = vec![];
    let out = sj::tools::call(ctx, "list_sounds", &json!({}), Some("window".to_string()));
    if !out.is_error {
        if let Some(d) = &out.data {
            sounds = parse_sounds(d);
        }
    }
    if sounds.is_empty() {
        // Before the sound list exists: the built-in instruments and this project's own.
        sounds = super::song::lane_instruments("keys", &dir).into_iter().map(|(n, about)| Sound { label: super::song::sound_label(&n, &about), name: n, rows: vec![] }).collect();
    }
    let lib = song::tracks::Library::load(&dir);
    for (id, k) in &lib.kits {
        let name = format!("kit:{id}");
        if !sounds.iter().any(|s| s.name == name) {
            sounds.push(Sound { label: format!("{id} (kit)"), name, rows: k.rows.keys().cloned().collect() });
        }
    }
    for id in lib.samplers.keys() {
        let name = format!("sampler:{id}");
        if !sounds.iter().any(|s| s.name == name) {
            sounds.push(Sound { label: format!("{id} (sampler)"), name, rows: vec![] });
        }
    }
    let review = if draft {
        let out = sj::tools::call(ctx, "review_draft", &json!({}), Some("window".to_string()));
        if out.is_error { None } else { out.data.as_ref().map(super::review::parse_review).filter(|v| !v.is_empty()) }
    } else {
        None
    };
    let v = Arc::new(TracksView { rev: song.rev, tracks: song.tracks.clone(), buses: song.buses.clone(), secs, sounds, review });
    CACHE.with(|c| *c.borrow_mut() = Some((key, v.clone())));
    Some(v)
}

/// Reads the answer of `list_sounds` loosely: lists of names or of objects with a name or id, by kind.
pub fn parse_sounds(d: &Value) -> Vec<Sound> {
    let mut out: Vec<Sound> = vec![];
    let Some(obj) = d.as_object() else { return out };
    for (kind, list) in obj {
        let Some(items) = list.as_array() else { continue };
        let prefix = if kind.contains("kit") {
            "kit:"
        } else if kind.contains("sampler") {
            "sampler:"
        } else if kind.contains("custom") {
            "custom:"
        } else {
            ""
        };
        for it in items {
            let field = |k: &str| it.get(k).and_then(|x| x.as_str()).map(|s| s.to_string());
            let Some(raw) = it.as_str().map(|s| s.to_string()).or_else(|| field("sound")).or_else(|| field("name")).or_else(|| field("id")) else { continue };
            let name = if prefix.is_empty() || raw.contains(':') { raw.clone() } else { format!("{prefix}{raw}") };
            let rows: Vec<String> = match it.get("rows") {
                Some(Value::Array(a)) => a.iter().filter_map(|r| r.as_str().map(|s| s.to_string()).or_else(|| r.get("name").and_then(|x| x.as_str()).map(|s| s.to_string()))).collect(),
                Some(Value::Object(m)) => m.keys().cloned().collect(),
                _ => vec![],
            };
            let title = field("title").or_else(|| field("label")).unwrap_or_else(|| {
                let bare = name.split_once(':').map(|x| x.1).unwrap_or(&name).to_string();
                match prefix {
                    "kit:" => format!("{} (drum kit)", super::song::cap_first(&bare.replace(['-', '_'], " "))),
                    "sampler:" => format!("{} (sampler)", super::song::cap_first(&bare.replace(['-', '_'], " "))),
                    _ => super::song::inst_title(&bare),
                }
            });
            if !out.iter().any(|s| s.name == name) {
                out.push(Sound { name, label: title, rows });
            }
        }
    }
    out
}

/// A track's colour: its own, else one picked from its name.
pub fn track_colour(t: &Track) -> Color32 {
    if let Some(hex) = t.color.strip_prefix('#').filter(|h| h.len() == 6) {
        if let Ok(v) = u32::from_str_radix(hex, 16) {
            return Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        }
    }
    const PALETTE: [Color32; 8] = [
        Color32::from_rgb(110, 170, 255),
        Color32::from_rgb(120, 210, 150),
        Color32::from_rgb(230, 150, 220),
        Color32::from_rgb(240, 200, 90),
        Color32::from_rgb(140, 220, 230),
        Color32::from_rgb(250, 140, 120),
        Color32::from_rgb(180, 160, 250),
        Color32::from_rgb(200, 220, 110),
    ];
    let h = t.name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    PALETTE[(h % PALETTE.len() as u32) as usize]
}

pub const COLOURS: [(&str, &str); 8] = [("blue", "#6eaaff"), ("green", "#78d296"), ("pink", "#e696dc"), ("yellow", "#f0c85a"), ("cyan", "#8cdce6"), ("red", "#fa8c78"), ("violet", "#b4a0fa"), ("lime", "#c8dc6e")];

/// Length of an audio clip in ticks at a section's tempo.
pub fn audio_ticks(a: &song::tracks::AudioClip, sec: &SecInfo, file_s: Option<f64>) -> i64 {
    let secs = a.len_s.or(file_s.map(|f| (f - a.src_start_s).max(0.0)));
    match (secs, a.loop_bars) {
        (_, Some(bars)) => (bars * sec.bar_q * song::TPQ as f64) as i64,
        (Some(s), _) => {
            // Stretched to the section's tempo when it was played at another; else it plays as it is.
            let speed = a.speed.map(|[a, b]| ((a + b) / 2.0).max(0.05) as f64).unwrap_or(1.0);
            let beats = match a.played_bpm {
                Some(bpm) => s * bpm / 60.0,
                None => s * sec.tempo / 60.0 / speed,
            };
            (beats * song::TPQ as f64) as i64
        }
        _ => sec.ticks() - a.at,
    }
}

/// Where the Song timeline's lanes are: the left and right edge of the lanes, the time at the left and the zoom.
#[derive(Clone, Copy)]
pub struct Geom {
    pub left: f32,
    pub right: f32,
    pub left_s: f64,
    pub pps: f32,
    /// Where the playhead is, in seconds.
    pub play_s: f64,
}

pub const GEOM_ID: &str = "song-tl-geom";

/// What the person is doing with the tracks: the editor, the review ticks, the new-track form.
#[derive(Default)]
pub struct TracksUi {
    pub editor: Option<super::editor::Editor>,
    pub review_open: bool,
    pub ticks: BTreeMap<String, bool>,
    /// The draft the ticks were made for.
    pub ticks_for: u64,
    add_name: String,
    add_sound: String,
    rename: String,
    /// Band parts the person brought back with "+ Track" while they are still empty (this session only).
    pub band_shown: std::collections::BTreeSet<String>,
}

/// One row's height on the Song tab, for the band's parts and the free tracks alike.
pub(super) const ROW_H: f32 = 26.0;

impl St {
    /// A change to the free tracks, made as the person: said in `say`, taken back by Undo as `label`.
    pub(crate) fn track_call(&mut self, name: &str, args: Value, say: impl Into<String>, label: impl Into<String>) {
        self.call_with(name, args, super::Pending { say: Some(say.into()), undo: Some((label.into(), None)) });
    }

    /// The free tracks' rows on the Song tab, lined up with the timeline above and carrying on its list of
    /// rows (`above` band rows come first).
    pub(super) fn tracks_area(&mut self, ui: &mut Ui, view: &View, song: &SongView, above: usize) {
        let geom: Option<Geom> = ui.data(|d| d.get_temp(egui::Id::new(GEOM_ID)));
        let Some(tv) = view.tracks.clone().filter(|t| !t.tracks.is_empty()) else {
            if above == 0 {
                ui.label(RichText::new("Nothing plays yet. Add a track with + Track, or ask your agent.").weak());
            }
            return;
        };
        let n = tv.tracks.len();
        let height = ui.available_height().max(ROW_H);
        egui::ScrollArea::vertical().id_salt("free-tracks").max_height(height).auto_shrink([false, true]).show_rows(ui, ROW_H, n, |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for i in range {
                self.track_row(ui, view, song, &tv, i, above, geom);
            }
        });
    }

    /// "+ Track": a new empty track, a hidden band part brought back, or a whole lineup.
    pub(super) fn add_track_menu(&mut self, ui: &mut Ui, tv: Option<&TracksView>, hidden: &[&str]) {
        let stay = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        egui::containers::menu::MenuButton::new("+ Track").config(stay).ui(ui, |ui| {
            ui.set_min_width(260.0);
            ui.label(RichText::new("A new track, empty: write its notes or have your agent fill it.").weak().small());
            let r = ui.add(egui::TextEdit::singleline(&mut self.tracks_ui.add_name).hint_text("its name, like Pad or Shaker").desired_width(240.0));
            let sounds: Vec<Sound> = tv.map(|t| t.sounds.clone()).unwrap_or_default();
            let shown = if self.tracks_ui.add_sound.is_empty() { "no sound yet (pick one later)".to_string() } else { tv.map(|t| t.sound_label(&self.tracks_ui.add_sound)).unwrap_or_default() };
            egui::ComboBox::from_id_salt("add-track-sound").selected_text(shown).width(240.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.tracks_ui.add_sound, String::new(), "no sound yet");
                for s in &sounds {
                    ui.selectable_value(&mut self.tracks_ui.add_sound, s.name.clone(), &s.label);
                }
            });
            let name = self.tracks_ui.add_name.trim().to_string();
            let taken = tv.is_some_and(|t| t.tracks.iter().any(|x| x.name.eq_ignore_ascii_case(&name)));
            if taken {
                ui.label(RichText::new("There is already a track with that name.").color(crate::widgets::BAD).small());
            }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add_enabled(!name.is_empty() && !taken, egui::Button::new("Add the track")).clicked() || (enter && !name.is_empty() && !taken) {
                let mut args = json!({ "name": name });
                if !self.tracks_ui.add_sound.is_empty() {
                    args["sound"] = json!(self.tracks_ui.add_sound);
                }
                self.track_call("add_track", args, format!("Added the track {name}. Double-click it in a part to write its notes."), format!("adding the track {name}"));
                self.tracks_ui.add_name.clear();
                ui.close();
            }
            if !hidden.is_empty() {
                ui.separator();
                ui.label(RichText::new("Band part: plays what you and the jam write for it").weak().small());
                ui.horizontal_wrapped(|ui| {
                    for p in hidden {
                        if ui.button(super::song::cap_first(p)).clicked() {
                            self.tracks_ui.band_shown.insert(p.to_string());
                            self.say(format!("{} is back on the list.", super::song::cap_first(p)), false);
                            ui.close();
                        }
                    }
                });
            }
            ui.separator();
            ui.label(RichText::new("Start from a lineup: a set of empty tracks with their sounds").weak().small());
            ui.horizontal_wrapped(|ui| {
                for l in song::lineups::lineups() {
                    let names: Vec<&str> = l.tracks.iter().map(|t| t.0).collect();
                    let have = tv.map(|t| names.iter().filter(|n| t.tracks.iter().any(|x| x.name.eq_ignore_ascii_case(n))).count()).unwrap_or(0);
                    let b = ui.add_enabled(have < names.len(), egui::Button::new(l.name)).on_hover_text(names.join(", "));
                    if b.clicked() {
                        self.track_call(
                            "add_lineup",
                            json!({ "lineup": l.id }),
                            format!("Added the {} lineup. Double-click a track in a part to write its notes.", l.name),
                            format!("adding the {} lineup", l.name),
                        );
                        ui.close();
                    }
                }
            });
        });
    }

    fn track_row(&mut self, ui: &mut Ui, view: &View, song: &SongView, tv: &Arc<TracksView>, i: usize, above: usize, geom: Option<Geom>) {
        let t = &tv.tracks[i];
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), egui::Sense::hover());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let v = ui.visuals().clone();
        let total = song.total_s.max(0.1);
        let g = geom.unwrap_or(Geom { left: rect.left() + 92.0, right: rect.right(), left_s: 0.0, pps: (rect.width() - 92.0).max(1.0) / total as f32, play_s: 0.0 });
        let lanes = egui::Rect::from_min_max(egui::pos2(g.left, rect.top()), egui::pos2(g.right.min(rect.right()), rect.bottom()));
        let label = egui::Rect::from_min_max(rect.min, egui::pos2(lanes.left(), rect.bottom()));
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, if (i + above) % 2 == 0 { v.extreme_bg_color } else { v.extreme_bg_color.gamma_multiply(0.9) });
        p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, v.faint_bg_color));
        let colour = track_colour(t);
        let soloing = tv.tracks.iter().any(|x| x.solo);
        let quiet = t.mute || (soloing && !t.solo);
        p.rect_filled(egui::Rect::from_min_size(label.min + vec2(2.0, 4.0), vec2(4.0, ROW_H - 8.0)), 1.0, colour);
        let name_r = egui::Rect::from_min_max(label.min + vec2(10.0, 0.0), egui::pos2(label.right() - 44.0, label.bottom()));
        p.with_clip_rect(name_r).text(name_r.left_center(), egui::Align2::LEFT_CENTER, &t.name, egui::FontId::proportional(11.5), if quiet { v.weak_text_color() } else { colour });
        let tip = format!("{}: {}{}. Right-click for its sound, name, colour and place; double-click a part to write its notes.", t.name, tv.sound_label(&t.sound), if t.role.is_empty() { String::new() } else { format!(", plays the {}", t.role) });
        let name_resp = ui.interact(name_r, ui.id().with(("track-name", &t.id)), egui::Sense::click()).on_hover_text(tip);
        let sr = egui::Rect::from_center_size(egui::pos2(label.right() - 12.0, rect.center().y), vec2(18.0, 16.0));
        let mr = sr.translate(vec2(-21.0, 0.0));
        let (id, name) = (t.id.clone(), t.name.clone());
        if ui.put(mr, egui::Button::selectable(t.mute, RichText::new("M").small())).on_hover_text(format!("Mute: silence {name}. Click again to bring it back.")).clicked() {
            let on = !t.mute;
            self.track_call("set_track", json!({ "track": id, "mute": on }), if on { format!("Muted: {name}.") } else { format!("Back: {name}.") }, format!("muting {name}"));
        }
        if ui.put(sr, egui::Button::selectable(t.solo, RichText::new("S").small())).on_hover_text(format!("Solo: hear only {name} (and other soloed tracks). Click again to hear everything.")).clicked() {
            let on = !t.solo;
            self.track_call("set_track", json!({ "track": id, "solo": on }), if on { format!("Only {name} (and other soloed tracks) can be heard.") } else { format!("{name} is not soloed any more.") }, format!("soloing {name}"));
        }
        // The cells: one per part in playing order.
        let lp = ui.painter_at(lanes);
        let x_of = |s: f64| lanes.left() + ((s - g.left_s) as f32) * g.pps;
        let alpha = if quiet { 0.35 } else { 1.0 };
        let is_kit = tv.is_kit(t);
        let rows = if is_kit { tv.rows_of(t) } else { vec![] };
        let (lo, hi) = t.parts.values().flatten().filter_map(|c| if let Clip::Notes(n) = c { Some(n) } else { None }).flat_map(|n| n.notes.iter()).fold((127u8, 0u8), |m, n| match n.key {
            Key::Pitch(k) => (m.0.min(k), m.1.max(k)),
            _ => m,
        });
        let range = (hi.saturating_sub(lo)).max(6) as f32;
        let mut cells: Vec<(egui::Rect, String)> = vec![];
        for s in &song.sections {
            let (x0, x1) = (x_of(s.start_s), x_of(s.start_s + s.dur_s));
            if x1 < lanes.left() || x0 > lanes.right() {
                continue;
            }
            let cell = egui::Rect::from_min_max(egui::pos2(x0 + 1.0, rect.top() + 2.0), egui::pos2(x1 - 1.0, rect.bottom() - 2.0));
            cells.push((cell, s.id.clone()));
            let clips = t.parts.get(&s.id).map(|c| c.as_slice()).unwrap_or(&[]);
            let curves = t.curves.get(&s.id).map(|c| c.as_slice()).unwrap_or(&[]);
            let editing = self.tracks_ui.editor.as_ref().is_some_and(|e| e.track == t.id && e.section == s.id);
            lp.rect_filled(cell, 2.0, if clips.is_empty() && curves.is_empty() { Color32::from_white_alpha(4) } else { dim(colour, 0.10 * alpha) });
            if editing {
                lp.rect_stroke(cell, 2.0, Stroke::new(1.5, BRAND), egui::StrokeKind::Inside);
            }
            let Some(info) = tv.secs.get(&s.id) else { continue };
            let ticks = info.ticks().max(1) as f32;
            let tx = |tick: i64| cell.left() + (tick as f32 / ticks) * cell.width();
            let cp = lp.with_clip_rect(cell);
            for c in clips {
                match c {
                    Clip::Notes(n) => {
                        for note in &n.notes {
                            let y = match &note.key {
                                Key::Pitch(k) => cell.bottom() - 3.0 - ((k.saturating_sub(lo)) as f32 / range) * (cell.height() - 6.0),
                                Key::Row(r) => {
                                    let k = rows.iter().position(|x| x == r).unwrap_or(0) as f32;
                                    cell.top() + 3.0 + (k + 0.5) / rows.len().max(1) as f32 * (cell.height() - 6.0)
                                }
                            };
                            let (xa, xb) = (tx(note.at), tx(note.at + note.len));
                            let a = (0.45 + 0.55 * note.vel as f32 / 127.0) * alpha;
                            if is_kit {
                                cp.line_segment([egui::pos2(xa, y - 2.0), egui::pos2(xa, y + 2.0)], Stroke::new(1.2, dim(colour, a)));
                            } else {
                                cp.line_segment([egui::pos2(xa, y), egui::pos2(xb.max(xa + 1.5), y)], Stroke::new(1.6, dim(colour, a)));
                            }
                        }
                    }
                    Clip::Audio(a) => {
                        let len = audio_ticks(a, info, None);
                        let r = egui::Rect::from_min_max(egui::pos2(tx(a.at), cell.top() + 2.0), egui::pos2(tx(a.at + len).max(tx(a.at) + 3.0), cell.bottom() - 2.0));
                        cp.rect_filled(r, 2.0, dim(colour, 0.35 * alpha));
                        cp.rect_stroke(r, 2.0, Stroke::new(1.0, dim(colour, 0.7 * alpha)), egui::StrokeKind::Inside);
                        if r.width() > 40.0 {
                            let stem = std::path::Path::new(&a.file).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                            cp.with_clip_rect(r.intersect(cell)).text(r.left_top() + vec2(3.0, 0.0), egui::Align2::LEFT_TOP, stem, egui::FontId::proportional(9.0), v.text_color());
                        }
                    }
                }
            }
            for cv in curves {
                let (mn, mx) = cv.points.iter().fold((f32::MAX, f32::MIN), |m, p| (m.0.min(p.value), m.1.max(p.value)));
                let span = (mx - mn).max(1e-6);
                let y = |val: f32| if mx - mn < 1e-6 { cell.center().y } else { cell.bottom() - 3.0 - (val - mn) / span * (cell.height() - 6.0) };
                let mut pts: Vec<egui::Pos2> = vec![];
                for (k, pt) in cv.points.iter().enumerate() {
                    if let (Some(prev), Some(last)) = (k.checked_sub(1).map(|j| cv.points[j]), pts.last().copied()) {
                        if prev.shape == song::tracks::Shape::Step {
                            pts.push(egui::pos2(tx(pt.at), last.y));
                        }
                    }
                    pts.push(egui::pos2(tx(pt.at), y(pt.value)));
                }
                if pts.len() == 1 {
                    pts.push(egui::pos2(cell.right(), pts[0].y));
                }
                cp.add(egui::Shape::line(pts, Stroke::new(1.0, Color32::from_white_alpha((150.0 * alpha) as u8))));
            }
        }
        let px = x_of(g.play_s);
        if px >= lanes.left() && px <= lanes.right() {
            lp.line_segment([egui::pos2(px, rect.top()), egui::pos2(px, rect.bottom())], Stroke::new(2.0, Color32::WHITE));
        }
        let cells_resp = ui.interact(lanes, ui.id().with(("track-cells", &t.id)), egui::Sense::click());
        let hover_cell = cells_resp.hover_pos().and_then(|p| cells.iter().find(|(r, _)| r.contains(p)).map(|c| c.1.clone()));
        if let Some(sec) = &hover_cell {
            let what = summary(t, sec);
            cells_resp.clone().on_hover_text(format!("{} in {}: {what}. Double-click to write its notes.", t.name, super::song::section_label(view, sec)));
        }
        if cells_resp.clicked() {
            if let Some(sec) = hover_cell.clone().filter(|sec| second_click(ui, &cells_resp, &format!("{}/{sec}", t.id))) {
                self.open_editor(&t.id, &sec);
            }
        }
        // The track's own menu, from its name or any of its parts.
        let menu_sec = hover_cell.clone();
        let mut act: Option<(String, Value, String, String)> = None;
        let mut open: Option<String> = None;
        let menu = |ui: &mut Ui, st: &mut St, act: &mut Option<(String, Value, String, String)>, open: &mut Option<String>| {
            ui.label(RichText::new(&t.name).strong());
            if let Some(sec) = &menu_sec {
                if ui.button(format!("Write its notes in {}", super::song::section_label(view, sec))).clicked() {
                    *open = Some(sec.clone());
                    ui.close();
                }
            }
            ui.menu_button("Sound", |ui| {
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for s in &tv.sounds {
                        if ui.add(egui::Button::new(&s.label).selected(s.name == t.sound)).clicked() {
                            *act = Some(("set_track".into(), json!({ "track": t.id, "sound": s.name }), format!("{} now plays {}.", t.name, s.label), format!("the sound of {}", t.name)));
                            ui.close();
                        }
                    }
                });
            });
            ui.menu_button("What it plays", |ui| {
                for r in song::tracks::ROLES {
                    if ui.add(egui::Button::new(r).selected(t.role == r)).clicked() {
                        *act = Some(("set_track".into(), json!({ "track": t.id, "role": r }), format!("{} plays the {r} now.", t.name), format!("what {} plays", t.name)));
                        ui.close();
                    }
                }
            });
            ui.menu_button("Colour", |ui| {
                for (word, hex) in COLOURS {
                    if ui.button(word).clicked() {
                        *act = Some(("set_track".into(), json!({ "track": t.id, "color": hex }), format!("{} is {word} now.", t.name), format!("the colour of {}", t.name)));
                        ui.close();
                    }
                }
            });
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut st.tracks_ui.rename).hint_text("a new name").desired_width(120.0));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let new = st.tracks_ui.rename.trim().to_string();
                if (ui.button("Rename").clicked() || enter) && !new.is_empty() && new != t.name {
                    if tv.tracks.iter().any(|x| x.name.eq_ignore_ascii_case(&new)) {
                        st.say(format!("There is already a track called {new}. Pick another name."), true);
                    } else {
                        *act = Some(("set_track".into(), json!({ "track": t.id, "name": new }), format!("{} is now called {new}.", t.name), format!("renaming {}", t.name)));
                        st.tracks_ui.rename.clear();
                        ui.close();
                    }
                }
            });
            ui.separator();
            if i > 0 && ui.button("Move up").clicked() {
                *act = Some(("set_track".into(), json!({ "track": t.id, "index": i - 1 }), format!("Moved {} up.", t.name), format!("moving {}", t.name)));
                ui.close();
            }
            if i + 1 < tv.tracks.len() && ui.button("Move down").clicked() {
                *act = Some(("set_track".into(), json!({ "track": t.id, "index": i + 1 }), format!("Moved {} down.", t.name), format!("moving {}", t.name)));
                ui.close();
            }
            if ui.button("Remove the track").on_hover_text("Takes the track and everything on it out of the song. Undo brings it back.").clicked() {
                *act = Some(("remove_track".into(), json!({ "track": t.id }), format!("Removed the track {}. Undo brings it back.", t.name), format!("removing the track {}", t.name)));
                ui.close();
            }
        };
        name_resp.context_menu(|ui| menu(ui, self, &mut act, &mut open));
        cells_resp.context_menu(|ui| menu(ui, self, &mut act, &mut open));
        if let Some(sec) = open {
            self.open_editor(&t.id, &sec);
        }
        if let Some((tool, args, say, label)) = act {
            self.track_call(&tool, args, say, label);
        }
    }

    /// Opens the editor on one track in one part.
    pub(crate) fn open_editor(&mut self, track: &str, section: &str) {
        self.tracks_ui.editor = Some(super::editor::Editor::new(track, section));
    }

    /// The free tracks' and buses' strips at the end of the Mixer.
    pub(super) fn track_strips(&mut self, ui: &mut Ui, view: &View) {
        let Some(tv) = view.tracks.clone() else { return };
        ui.add_space(6.0);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Tracks").strong());
            if tv.tracks.is_empty() {
                ui.label(RichText::new("Add one on the Song tab with + Track.").weak().small());
            }
        });
        let mut act: Option<(String, Value, String, String)> = None;
        let bus_names: Vec<String> = tv.buses.iter().map(|b| b.name.clone()).collect();
        for t in &tv.tracks {
            let colour = track_colour(t);
            let key = format!("track-strip-{}", t.id);
            ui.horizontal(|ui| {
                ui.add_sized([90.0, 18.0], egui::Label::new(RichText::new(&t.name).color(colour)).truncate()).on_hover_text(tv.sound_label(&t.sound));
                if ui.selectable_label(t.mute, "M").on_hover_text("Mute this track.").clicked() {
                    act = Some(("set_track".into(), json!({ "track": t.id, "mute": !t.mute }), if t.mute { format!("Back: {}.", t.name) } else { format!("Muted: {}.", t.name) }, format!("muting {}", t.name)));
                }
                if ui.selectable_label(t.solo, "S").on_hover_text("Hear only this track (and other soloed tracks).").clicked() {
                    act = Some(("set_track".into(), json!({ "track": t.id, "solo": !t.solo }), if t.solo { format!("{} is not soloed any more.", t.name) } else { format!("Only {} (and other soloed tracks) can be heard.", t.name) }, format!("soloing {}", t.name)));
                }
                if let Some(x) = level_slider(ui, &format!("{key}-level"), t.level_db, -40.0..=12.0, "How loud this track is. 0 is as it came in.") {
                    act = Some(("set_track".into(), json!({ "track": t.id, "level_db": x }), format!("{} is {} now.", t.name, louder_words(t.level_db, x)), format!("the level of {}", t.name)));
                }
                if let Some(x) = pan_slider(ui, &format!("{key}-pan"), t.pan) {
                    act = Some(("set_track".into(), json!({ "track": t.id, "pan": x }), format!("{} sits {} now.", t.name, pan_words(x)), format!("where {} sits", t.name)));
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(94.0);
                for b in &bus_names {
                    let now = t.sends.get(b).copied();
                    let mut on = now.is_some();
                    if ui.checkbox(&mut on, b.as_str()).on_hover_text(format!("Sends some of this track to {b}.")).changed() {
                        let mut sends = t.sends.clone();
                        if on {
                            sends.insert(b.clone(), -12.0);
                        } else {
                            sends.remove(b);
                        }
                        act = Some(("set_track".into(), json!({ "track": t.id, "sends": sends }), if on { format!("{} goes to {b} now.", t.name) } else { format!("{} no longer goes to {b}.", t.name) }, format!("{}'s send to {b}", t.name)));
                    }
                    if let Some(db) = now {
                        if let Some(x) = level_slider(ui, &format!("{key}-send-{b}"), db, -40.0..=6.0, &format!("How much of {} goes to {b}.", t.name)) {
                            let mut sends = t.sends.clone();
                            sends.insert(b.clone(), x);
                            act = Some(("set_track".into(), json!({ "track": t.id, "sends": sends }), format!("Changed how much of {} goes to {b}.", t.name), format!("{}'s send to {b}", t.name)));
                        }
                    }
                }
                let duck = t.duck.as_ref().map(|d| d.by.clone());
                let shown = match &duck {
                    Some(by) => format!("Ducks under {}", tv.track(by).map(|x| x.name.clone()).unwrap_or_else(|| by.clone())),
                    None => "Ducks under: nothing".to_string(),
                };
                egui::ComboBox::from_id_salt(format!("{key}-duck")).selected_text(shown).width(150.0).show_ui(ui, |ui| {
                    if ui.selectable_label(duck.is_none(), "nothing").clicked() && duck.is_some() {
                        act = Some(("set_track".into(), json!({ "track": t.id, "duck": null }), format!("{} no longer dips.", t.name), format!("{}'s dipping", t.name)));
                    }
                    for o in tv.tracks.iter().filter(|o| o.id != t.id) {
                        let picked = duck.as_deref().is_some_and(|d| d == o.id || d == o.name);
                        if ui.selectable_label(picked, &o.name).clicked() && !picked {
                            act = Some(("set_track".into(), json!({ "track": t.id, "duck": { "by": o.name } }), format!("{} now dips each time {} plays.", t.name, o.name), format!("{}'s dipping", t.name)));
                        }
                    }
                })
                .response
                .on_hover_text("The track gets quieter for a moment each time the other one hits (like a pad pumping with the kick).");
            });
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Groups and echoes").strong());
            let key = egui::Id::new("new-bus-name");
            let mut name: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            ui.add(egui::TextEdit::singleline(&mut name).hint_text("a name, like Reverb").desired_width(110.0));
            let n = name.trim().to_string();
            if ui.add_enabled(!n.is_empty() && !bus_names.iter().any(|b| b.eq_ignore_ascii_case(&n)), egui::Button::new("+ Add").small()).on_hover_text("A place tracks can send to (for a shared reverb) or play into (to turn several down at once).").clicked() {
                act = Some(("add_bus".into(), json!({ "name": n }), format!("Added {n}. Tick it under a track to send that track to it."), format!("adding {n}")));
                name.clear();
            }
            ui.data_mut(|d| d.insert_temp(key, name));
        });
        for b in &tv.buses {
            let key = format!("bus-strip-{}", b.name);
            ui.horizontal(|ui| {
                ui.add_sized([90.0, 18.0], egui::Label::new(RichText::new(&b.name).color(BRAND)).truncate());
                if ui.selectable_label(b.mute, "M").clicked() {
                    act = Some(("set_bus".into(), json!({ "name": b.name, "mute": !b.mute }), if b.mute { format!("Back: {}.", b.name) } else { format!("Muted: {}.", b.name) }, format!("muting {}", b.name)));
                }
                if let Some(x) = level_slider(ui, &format!("{key}-level"), b.level_db, -40.0..=12.0, "How loud everything in it is.") {
                    act = Some(("set_bus".into(), json!({ "name": b.name, "level_db": x }), format!("{} is {} now.", b.name, louder_words(b.level_db, x)), format!("the level of {}", b.name)));
                }
                if let Some(x) = pan_slider(ui, &format!("{key}-pan"), b.pan) {
                    act = Some(("set_bus".into(), json!({ "name": b.name, "pan": x }), format!("{} sits {} now.", b.name, pan_words(x)), format!("where {} sits", b.name)));
                }
                if ui.small_button("Remove").on_hover_text("Tracks that went to it go straight out again. Undo brings it back.").clicked() {
                    act = Some(("remove_bus".into(), json!({ "name": b.name }), format!("Removed {}.", b.name), format!("removing {}", b.name)));
                }
            });
        }
        if let Some((tool, args, say, label)) = act {
            self.track_call(&tool, args, say, label);
        }
    }
}

/// A level slider that answers once, when the person lets go (one version per move, not per frame).
fn level_slider(ui: &mut Ui, key: &str, now: f32, range: std::ops::RangeInclusive<f32>, tip: &str) -> Option<f32> {
    held_slider(ui, key, now, range, tip, |v| format!("{v:+.0}"))
}

fn pan_slider(ui: &mut Ui, key: &str, now: f32) -> Option<f32> {
    held_slider(ui, key, now, -1.0..=1.0, "Where it sits, left to right.", |v| pan_short(v as f32))
}

fn held_slider(ui: &mut Ui, key: &str, now: f32, range: std::ops::RangeInclusive<f32>, tip: &str, fmt: impl Fn(f64) -> String + 'static) -> Option<f32> {
    let id = egui::Id::new(key);
    let mut v: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(now);
    let r = ui.add(egui::Slider::new(&mut v, range).show_value(true).custom_formatter(move |x, _| fmt(x))).on_hover_text(tip);
    if r.dragged() || r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, v));
    } else {
        ui.data_mut(|d| d.remove::<f32>(id));
    }
    let done = r.drag_stopped() || (r.changed() && !r.dragged());
    (done && (v - now).abs() > 1e-3).then_some(v)
}

pub fn pan_short(v: f32) -> String {
    if v.abs() < 0.02 {
        "mid".into()
    } else if v < 0.0 {
        format!("L{:.0}", -v * 100.0)
    } else {
        format!("R{:.0}", v * 100.0)
    }
}

fn pan_words(v: f32) -> &'static str {
    match v {
        x if x < -0.6 => "far left",
        x if x < -0.15 => "to the left",
        x if x > 0.6 => "far right",
        x if x > 0.15 => "to the right",
        _ => "in the middle",
    }
}

fn louder_words(before: f32, after: f32) -> &'static str {
    if after > before { "louder" } else { "quieter" }
}

/// One line about what a track has in a part: "12 notes, a recording, 1 moving setting".
pub fn summary(t: &Track, sec: &str) -> String {
    let clips = t.parts.get(sec).map(|c| c.as_slice()).unwrap_or(&[]);
    let notes: usize = clips.iter().map(|c| if let Clip::Notes(n) = c { n.notes.len() } else { 0 }).sum();
    let audio = clips.iter().filter(|c| matches!(c, Clip::Audio(_))).count();
    let curves = t.curves.get(sec).map(|c| c.len()).unwrap_or(0);
    let mut w = vec![];
    if notes > 0 {
        w.push(if notes == 1 { "1 note".to_string() } else { format!("{notes} notes") });
    }
    if audio > 0 {
        w.push(if audio == 1 { "a recording".to_string() } else { format!("{audio} recordings") });
    }
    if curves > 0 {
        w.push(if curves == 1 { "1 setting that moves".to_string() } else { format!("{curves} settings that move") });
    }
    if w.is_empty() { "nothing yet".into() } else { w.join(", ") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_lists_are_read_loosely() {
        let d = json!({
            "instruments": [{"name": "keys", "title": "Electric piano"}, "organ"],
            "kits": [{"id": "hits", "rows": ["kick", "clap"]}, {"sound": "kit:other", "rows": {"a": {}, "b": {}}}],
            "samplers": [{"id": "stab"}],
            "custom": [{"id": "wobble"}]
        });
        let s = parse_sounds(&d);
        let names: Vec<&str> = s.iter().map(|x| x.name.as_str()).collect();
        assert!(names.contains(&"keys") && names.contains(&"organ") && names.contains(&"kit:hits") && names.contains(&"kit:other") && names.contains(&"sampler:stab") && names.contains(&"custom:wobble"));
        assert_eq!(s.iter().find(|x| x.name == "kit:hits").unwrap().rows, vec!["kick", "clap"]);
        assert_eq!(s.iter().find(|x| x.name == "keys").unwrap().label, "Electric piano");
    }

    #[test]
    fn a_track_says_what_it_has() {
        let t: Track = serde_json::from_value(json!({"id": "t1", "name": "Kick", "parts": {"a": [{"kind": "notes", "id": "main", "notes": [[0, 240, "kick", 100], [960, 240, "kick", 100]]}, {"kind": "audio", "id": "x", "file": "a.wav"}]}, "curves": {"a": [{"param": "level", "points": [[0, 0]]}]}})).unwrap();
        assert_eq!(summary(&t, "a"), "2 notes, a recording, 1 setting that moves");
        assert_eq!(summary(&t, "b"), "nothing yet");
    }
}

/// True on the second of two clicks close together on the same thing. egui's own double click is missed
/// when a frame is slow, so the Song tab counts its own (as its part names do).
pub(super) fn second_click(ui: &Ui, resp: &egui::Response, what: &str) -> bool {
    let Some(p) = resp.interact_pointer_pos() else { return false };
    let now = ui.input(|i| i.time);
    let key = egui::Id::new("track-second-click");
    let last: Option<(f64, egui::Pos2, String)> = ui.data(|d| d.get_temp(key));
    if resp.double_clicked() || last.as_ref().is_some_and(|(t0, p0, w0)| now - t0 < 0.55 && p0.distance(p) < 8.0 && w0 == what) {
        ui.data_mut(|d| d.remove::<(f64, egui::Pos2, String)>(key));
        return true;
    }
    ui.data_mut(|d| d.insert_temp(key, (now, p, what.to_string())));
    false
}
