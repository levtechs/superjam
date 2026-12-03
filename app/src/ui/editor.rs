//! The editor for one free track in one part: a grid of notes (a kit's named rows, or piano keys), a velocity
//! strip, its recordings with their settings, and a lane per moving setting. Each finished gesture is saved
//! once, through `set_clip`, `remove_clip` or `set_curve`, as the person.

use super::St;
use super::tracks::{SecInfo, TracksView, track_colour};
use crate::widgets::BRAND;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};
use song::tracks::{AudioClip, Clip, Curve, Key, Note, Point, Shape, Track};

const TPQ: i64 = song::TPQ as i64;
const KEYS_W: f32 = 84.0;
const VEL_H: f32 = 44.0;
const CURVE_H: f32 = 54.0;

pub const SNAPS: [(&str, i64); 6] = [("1 beat", TPQ), ("1/8", TPQ / 2), ("1/16", TPQ / 4), ("1/32", TPQ / 8), ("triplet 1/8", TPQ / 3), ("off", 1)];

#[derive(Clone, Debug, PartialEq)]
enum Drag {
    /// A note being moved: its index, where on it it was picked up (ticks), and its key when picked up.
    Move { idx: usize, grab: i64 },
    Resize { idx: usize },
    Vel { idx: usize },
    Point { curve: usize, idx: usize },
    Audio { idx: usize, grab: i64 },
}

/// The editor's working copy and what the mouse is doing.
pub struct Editor {
    pub track: String,
    pub section: String,
    /// The notes clip being edited.
    clip: String,
    snap: i64,
    /// Width of one beat on screen.
    zoom: f32,
    /// The song version the working copy was read from.
    rev: u64,
    loaded: bool,
    notes: Vec<Note>,
    audio: Vec<AudioClip>,
    curves: Vec<Curve>,
    selected: Option<usize>,
    drag: Option<Drag>,
    /// Lowest and highest piano key shown.
    lo: u8,
    hi: u8,
    new_row: String,
    /// Kit rows on show; it only grows while the editor is open, so a row never vanishes under a drag.
    used: Vec<String>,
    /// The kit's other rows are shown too.
    more: bool,
    /// The path typed in a row's "Use a sound file" menu.
    file_path: String,
    /// Where the grid should scroll to once, in ticks: the first note when the editor opens.
    scroll_to: Option<i64>,
    /// Just opened: the Editor panel should come to the front.
    pub fresh: bool,
    /// The band's own drums in this part (the jam's groove), not a track.
    pub band_drums: bool,
    /// The pointer is over the editor (Space then loops its part).
    hovered: bool,
    drawn: bool,
    /// What was looping before Space in the editor looped this part, to go back to when it stops.
    restore: Option<Option<String>>,
}

impl Editor {
    pub fn new(track: &str, section: &str) -> Editor {
        Editor {
            track: track.into(),
            section: section.into(),
            clip: String::new(),
            snap: TPQ / 4,
            zoom: 64.0,
            rev: 0,
            loaded: false,
            notes: vec![],
            audio: vec![],
            curves: vec![],
            selected: None,
            drag: None,
            lo: 48,
            hi: 84,
            new_row: String::new(),
            used: vec![],
            more: false,
            file_path: String::new(),
            scroll_to: None,
            fresh: true,
            band_drums: false,
            hovered: false,
            drawn: false,
            restore: None,
        }
    }

    /// The band's drums in one part.
    pub fn band_drums(section: &str) -> Editor {
        Editor { band_drums: true, ..Editor::new("", section) }
    }

    /// Reads the track's clips in the section afresh (when the song changed and nothing is held).
    fn load(&mut self, t: &Track, rev: u64) {
        let clips = t.parts.get(&self.section).cloned().unwrap_or_default();
        let note_clips: Vec<&song::tracks::NoteClip> = clips.iter().filter_map(|c| if let Clip::Notes(n) = c { Some(n) } else { None }).collect();
        if self.clip.is_empty() || !note_clips.iter().any(|n| n.id == self.clip) {
            if !(self.loaded && self.clip_is_new(&clips)) {
                self.clip = note_clips.first().map(|n| n.id.clone()).unwrap_or_else(|| "main".into());
            }
        }
        self.notes = note_clips.iter().find(|n| n.id == self.clip).map(|n| n.notes.clone()).unwrap_or_default();
        self.audio = clips.iter().filter_map(|c| if let Clip::Audio(a) = c { Some(a.clone()) } else { None }).collect();
        self.curves = t.curves.get(&self.section).cloned().unwrap_or_default();
        if !self.loaded {
            // A part whose notes start late (bar 9 of 16) opens where they are, not on empty bars.
            let first = self.notes.iter().map(|n| n.at).chain(self.audio.iter().map(|a| a.at)).min().unwrap_or(0);
            self.scroll_to = (first >= TPQ * 4).then_some(first);
            let (lo, hi) = self.notes.iter().fold((127u8, 0u8), |m, n| match n.key {
                Key::Pitch(k) => (m.0.min(k), m.1.max(k)),
                _ => m,
            });
            if lo <= hi {
                self.lo = lo.saturating_sub(7).max(12);
                self.hi = (hi + 7).min(115).max(self.lo + 24);
            }
        }
        self.selected = self.selected.filter(|i| *i < self.notes.len());
        self.rev = rev;
        self.loaded = true;
    }

    /// A clip id the person just made that the song does not have yet.
    fn clip_is_new(&self, clips: &[Clip]) -> bool {
        !clips.iter().any(|c| c.id() == self.clip)
    }
}

/// Rounds to the nearest step of `snap`.
pub fn snap_to(t: i64, snap: i64) -> i64 {
    if snap <= 1 {
        return t;
    }
    ((t as f64 / snap as f64).round() as i64) * snap
}

/// Rounds down to a step of `snap` (where a click lands).
pub fn snap_down(t: i64, snap: i64) -> i64 {
    if snap <= 1 { t } else { t.div_euclid(snap) * snap }
}

/// The range a moving setting is drawn and dragged in.
pub fn param_range(param: &str) -> (f32, f32) {
    match param {
        "level" => (-40.0, 12.0),
        "pan" => (-1.0, 1.0),
        p if p.starts_with("send:") => (-40.0, 6.0),
        p if p.starts_with("fx:") && !p.contains('.') => (0.0, 1.0),
        _ => (0.0, 1.0),
    }
}

/// The name of a moving setting in plain words.
pub fn param_words(param: &str) -> String {
    match param {
        "level" => "How loud".into(),
        "pan" => "Left to right".into(),
        p => {
            if let Some(b) = p.strip_prefix("send:") {
                format!("How much goes to {b}")
            } else if let Some(f) = p.strip_prefix("fx:") {
                match f.split_once('.') {
                    Some((fx, opt)) => format!("{fx}: {opt}"),
                    None => format!("{f} (its slider)"),
                }
            } else if let Some(c) = p.strip_prefix("sound:") {
                format!("The sound's {c}")
            } else {
                p.to_string()
            }
        }
    }
}

impl St {
    /// After each frame: brings a freshly opened editor to the front, and sends notes ready to be heard.
    pub(super) fn editor_window(&mut self, ctx: &egui::Context) {
        while let Some(v) = audition::ready() {
            let _ = self.remote.send(crate::engine::Msg::Preview(v));
        }
        // A track the person just added opens in the editor, on the part that loops (or the first), so the
        // first note is one click away.
        if let Some(name) = self.tracks_ui.open_new.clone()
            && let Some(v) = self.view.as_ref()
            && let Some(t) = v.tracks.as_ref().and_then(|tv| tv.tracks.iter().find(|t| t.name.eq_ignore_ascii_case(&name)))
        {
            let first = v.song.as_ref().and_then(|s| s.sections.first()).map(|s| s.id.clone());
            if let Some(sec) = v.section.clone().or(first) {
                let id = t.id.clone();
                self.tracks_ui.open_new = None;
                self.open_editor(&id, &sec);
            }
        }
        let Some(ed) = self.tracks_ui.editor.as_mut() else { return };
        if !std::mem::take(&mut ed.drawn) {
            ed.hovered = false;
        }
        if std::mem::take(&mut ed.fresh) {
            let (drums, section) = (ed.band_drums, ed.section.clone());
            if drums && self.view.as_ref().is_some_and(|v| v.section.as_deref() != Some(section.as_str())) {
                // The drum grid works on the part that loops.
                self.select(Some(section));
            }
            self.want_panel = Some(super::Tab::Editor);
            ctx.request_repaint();
        }
    }

    /// The Editor tab's name: what it edits.
    pub(super) fn editor_title(&self) -> String {
        let Some(ed) = self.tracks_ui.editor.as_ref() else { return "Editor".into() };
        let part = self.view.as_ref().map(|v| super::song::section_label(v, &ed.section)).unwrap_or_else(|| ed.section.clone());
        if ed.band_drums {
            return format!("Drums in {part}");
        }
        let name = self.view.as_ref().and_then(|v| v.tracks.as_ref()).and_then(|tv| tv.track(&ed.track)).map(|t| t.name.clone()).unwrap_or_else(|| ed.track.clone());
        format!("{name} in {part}")
    }

    /// Opens the band's drums of one part in the editor.
    pub fn open_band_drums(&mut self, section: &str) {
        self.tracks_ui.editor = Some(Editor::band_drums(section));
    }

    /// Space: with the editor in front or under the pointer, loops its part (with the band, as it sounds in the
    /// song); otherwise plays or stops as usual.
    pub(super) fn space(&mut self, editor_focused: bool) {
        let Some(ed) = self.tracks_ui.editor.as_mut() else { return self.toggle_play() };
        if !(editor_focused || ed.hovered) {
            return self.toggle_play();
        }
        let section = ed.section.clone();
        if self.playing {
            let back = ed.restore.take();
            self.toggle_play();
            // Back to what looped before, unless the person has looped something else meanwhile.
            if let Some(back) = back
                && self.view.as_ref().is_some_and(|v| v.section.as_deref() == Some(section.as_str()))
                && back.as_deref() != Some(section.as_str())
            {
                self.select(back);
            }
            return;
        }
        let looping = self.view.as_ref().and_then(|v| v.section.clone());
        if looping.as_deref() != Some(section.as_str()) {
            ed.restore = Some(looping);
            self.select(Some(section));
        } else {
            ed.restore = None;
        }
        self.toggle_play();
    }

    /// The Editor panel: the notes of the track (or the band's drums) the person double-clicked.
    pub(super) fn editor_panel(&mut self, ui: &mut Ui) {
        let Some(mut ed) = self.tracks_ui.editor.take() else {
            ui.add_space(8.0);
            ui.label(RichText::new("Double-click a track in a part (on the Song tab) to write its notes here.").weak());
            return;
        };
        ed.drawn = true;
        ed.hovered = ui.rect_contains_pointer(ui.max_rect());
        if ed.band_drums {
            self.editor_band_drums(ui, &ed);
            self.tracks_ui.editor = Some(ed);
            return;
        }
        // While the view is being rebuilt the editor waits.
        let Some(tv) = self.view.as_ref().and_then(|v| v.tracks.clone()) else {
            self.tracks_ui.editor = Some(ed);
            return;
        };
        let (Some(t), Some(sec)) = (tv.track(&ed.track).cloned(), tv.secs.get(&ed.section).cloned()) else {
            // The track or the part went away (removed or undone).
            ui.label(RichText::new("That track or part is gone. Double-click another on the Song tab.").weak());
            return;
        };
        if !ed.loaded {
            // The sound loads now, so the first note placed is heard at once.
            let key = t.parts.get(&ed.section).and_then(|c| c.iter().find_map(|c| if let Clip::Notes(n) = c { n.notes.first().map(|n| n.key.clone()) } else { None }));
            let key = key.or_else(|| tv.is_kit(&t).then(|| tv.rows_of(&t).first().cloned().map(Key::Row)).flatten()).unwrap_or(Key::Pitch(60));
            audition::warm(&t, Some(tv.dir.clone()), key, self.remote.rate);
        }
        if !ed.loaded || (ed.rev != tv.rev && ed.drag.is_none()) {
            ed.load(&t, tv.rev);
        }
        self.editor_body(ui, &mut ed, &tv, &t, &sec);
        // Something in the body may have opened another editor (it replaces this one).
        if self.tracks_ui.editor.is_none() {
            self.tracks_ui.editor = Some(ed);
        }
    }

    /// The band's drums in the editor: the drum grid of the part that loops.
    fn editor_band_drums(&mut self, ui: &mut Ui, ed: &Editor) {
        if !self.view.as_ref().and_then(|v| v.drums.as_ref()).is_some_and(|d| d.section == ed.section) {
            ui.horizontal(|ui| {
                ui.label(RichText::new("The drum grid shows the part that loops.").weak());
                if ui.button("Loop this part").clicked() {
                    self.select(Some(ed.section.clone()));
                }
            });
            return;
        }
        ui.push_id(("editor-drums", &ed.section), |ui| self.drums_panel(ui));
    }

    fn editor_body(&mut self, ui: &mut Ui, ed: &mut Editor, tv: &TracksView, t: &Track, sec: &SecInfo) {
        // Notes need something to play them: ask for a sound first.
        if t.sound.is_empty() && t.parts.get(&ed.section).is_none_or(|c| c.iter().all(|c| matches!(c, Clip::Notes(n) if n.sound.is_empty()))) {
            ui.label(format!("{} has no sound yet. Pick what plays its notes:", t.name));
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt("editor-sounds").max_height(360.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for s in &tv.sounds {
                        if ui.button(&s.label).clicked() {
                            self.track_call("set_track", json!({ "track": t.id, "sound": s.name }), format!("{} now plays {}. Click in the grid to add notes.", t.name, s.label), format!("the sound of {}", t.name));
                        }
                    }
                });
            });
            return;
        }
        let is_kit = tv.is_kit(t);
        let colour = track_colour(t);
        // Kit rows: the ones in use on top (in the kit's order), the rest folded under "More sounds".
        let (kit_shown, hidden) = if is_kit {
            let mut all = tv.rows_of(t);
            if all.is_empty() {
                all = ["kick", "snare", "clap", "hat", "open-hat"].iter().map(|s| s.to_string()).collect();
            }
            let (shown, hidden) = kit_rows(&all, &mut ed.used, &ed.notes, ed.more);
            (shown, hidden)
        } else {
            (vec![], 0)
        };
        // The top line: which notes, snap, zoom, more keys.
        ui.horizontal(|ui| {
            let ids: Vec<String> = t.parts.get(&ed.section).map(|c| c.iter().filter(|c| matches!(c, Clip::Notes(_))).map(|c| c.id().to_string()).collect()).unwrap_or_default();
            if ids.len() > 1 || (!ids.is_empty() && !ids.contains(&ed.clip)) {
                egui::ComboBox::from_id_salt("editor-clip").selected_text(format!("Notes: {}", ed.clip)).show_ui(ui, |ui| {
                    for id in &ids {
                        if ui.selectable_label(*id == ed.clip, id).clicked() && *id != ed.clip {
                            ed.clip = id.clone();
                            ed.loaded = false;
                            ed.load(t, tv.rev);
                        }
                    }
                });
            }
            ui.label("Snap");
            let shown = SNAPS.iter().find(|s| s.1 == ed.snap).map(|s| s.0).unwrap_or("1/16");
            egui::ComboBox::from_id_salt("editor-snap").selected_text(shown).width(90.0).show_ui(ui, |ui| {
                for (w, v) in SNAPS {
                    ui.selectable_value(&mut ed.snap, v, w);
                }
            });
            ui.label("Zoom");
            ui.add(egui::Slider::new(&mut ed.zoom, 16.0..=240.0).show_value(false));
            if !is_kit {
                if ui.small_button("Lower keys").clicked() {
                    ed.lo = ed.lo.saturating_sub(12).max(0);
                }
                if ui.small_button("Higher keys").clicked() {
                    ed.hi = (ed.hi + 12).min(127);
                }
            } else if hidden > 0 || ed.more {
                let label = if ed.more { "Fewer sounds".to_string() } else { format!("More sounds ({hidden})") };
                if ui.small_button(label).on_hover_text("The kit's other sounds, as more rows.").clicked() {
                    ed.more = !ed.more;
                }
                if ed.more {
                    ui.add(egui::TextEdit::singleline(&mut ed.new_row).hint_text("another row").desired_width(80.0));
                }
            }
            ui.label(RichText::new("Click to add a note, drag to move it, drag its end to make it longer, right-click to remove it.").weak().small());
        });
        let mut rows: Vec<Key> = if is_kit {
            let mut r = kit_shown;
            let extra = ed.new_row.trim().to_string();
            if ed.more && !extra.is_empty() && !r.contains(&extra) {
                r.push(extra);
            }
            r.into_iter().map(Key::Row).collect()
        } else {
            (ed.lo..=ed.hi).rev().map(Key::Pitch).collect()
        };
        if rows.is_empty() {
            rows.push(Key::Pitch(60));
        }
        let ticks = sec.ticks().max(TPQ);
        let px_tick = ed.zoom / TPQ as f32;
        let grid_w = ticks as f32 * px_tick;
        let mut commit_notes = false;
        let mut commit_curve: Option<usize> = None;
        let mut commit_audio: Option<usize> = None;
        let mut remove_curve: Option<usize> = None;
        // A note to hear: its key, how hard and how long (ticks).
        let mut hear: Option<(Key, u8, i64)> = None;
        // Where the playhead is in this part, when this part is the one looping.
        let play_tick = self.view.as_ref().filter(|v| v.section.as_deref() == Some(ed.section.as_str())).and_then(|v| {
            let (a, b) = v.range?;
            let at = self.playhead();
            (at >= a && at < b).then(|| ((at - a) as f64 / v.rate.max(1) as f64 * sec.tempo / 60.0 * TPQ as f64) as i64)
        });
        // A sound file for a row (from its menu), and what a file dropped now would go to.
        let mut file_act: Option<(super::tracks::FileTo, String)> = None;
        let mut drop_to: Option<super::tracks::FileTo> = None;
        // Room is kept under the grid for a recording's settings and the "make a setting move" line.
        let grid_max = (ui.available_height() - if ed.audio.is_empty() { 40.0 } else { 80.0 }).max(160.0);
        // Rows shrink (down to a limit) so the "how hard" strip and the setting lanes stay in view.
        let below = VEL_H + ed.curves.len() as f32 * CURVE_H + if ed.audio.is_empty() { 0.0 } else { 30.0 } + 24.0;
        let fit = (grid_max - below) / rows.len() as f32;
        let row_h = if is_kit { fit.clamp(15.0, 22.0) } else { fit.clamp(9.0, 13.0) };
        let mut area = egui::ScrollArea::both().id_salt(("editor-grid", &ed.track, &ed.section)).auto_shrink([false, true]).max_height(grid_max);
        if let Some(at) = ed.scroll_to.take() {
            // Lands a bar before the first note, so the start of the phrase is in view.
            let bar = sec.bar_ticks().max(TPQ);
            area = area.horizontal_scroll_offset(((at / bar - 1).max(0) * bar) as f32 * px_tick);
        }
        let follow = self.playing;
        area.show(ui, |ui| {
            let curves_h = ed.curves.len() as f32 * CURVE_H;
            let audio_h = if ed.audio.is_empty() { 0.0 } else { 30.0 };
            let total_h = rows.len() as f32 * row_h + VEL_H + audio_h + curves_h + 8.0;
            let (outer, _) = ui.allocate_exact_size(vec2(KEYS_W + grid_w + 4.0, total_h), Sense::hover());
            let grid = Rect::from_min_size(outer.min + vec2(KEYS_W, 0.0), vec2(grid_w, rows.len() as f32 * row_h));
            let vel = Rect::from_min_size(grid.left_bottom() + vec2(0.0, 4.0), vec2(grid_w, VEL_H - 4.0));
            let audio_r = Rect::from_min_size(vel.left_bottom() + vec2(0.0, 4.0), vec2(grid_w, audio_h - 4.0));
            let x_of = |tick: i64| grid.left() + tick as f32 * px_tick;
            let tick_of = |x: f32| ((x - grid.left()) / px_tick).round() as i64;
            let p = ui.painter().clone();
            let v = ui.visuals().clone();
            // The names stay at the left edge while the grid scrolls under them (painted after the notes).
            let kx = ui.clip_rect().left().max(outer.left());
            let mut key_shapes: Vec<egui::Shape> = Vec::new();
            // Rows and their names.
            for (i, k) in rows.iter().enumerate() {
                let r = Rect::from_min_size(pos2(grid.left(), grid.top() + i as f32 * row_h), vec2(grid_w, row_h));
                let black = matches!(k, Key::Pitch(p) if matches!(p % 12, 1 | 3 | 6 | 8 | 10));
                p.rect_filled(r, 0.0, if black { v.extreme_bg_color.gamma_multiply(0.75) } else { v.extreme_bg_color });
                p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(0.5, v.faint_bg_color));
                let kr = Rect::from_min_size(pos2(kx, r.top()), vec2(KEYS_W - 2.0, row_h));
                key_shapes.push(egui::Shape::rect_filled(kr, 0.0, if black { Color32::from_gray(30) } else { Color32::from_gray(52) }));
                let show = is_kit || matches!(k, Key::Pitch(p) if p % 12 == 0) || row_h > 16.0;
                if show {
                    key_shapes.push(ui.fonts_mut(|f| egui::Shape::text(f, kr.left_center() + vec2(4.0, 0.0), egui::Align2::LEFT_CENTER, k.label(), egui::FontId::proportional(10.0), v.text_color())));
                }
                // The row's name: right-click for a sound file of its own; a file dropped on it goes there.
                let to = match k {
                    Key::Row(r) => super::tracks::FileTo::Row(r.clone()),
                    Key::Pitch(n) => super::tracks::FileTo::Zone(Some(*n)),
                };
                let kresp = ui.interact(kr, ui.id().with(("editor-key", i)), Sense::click());
                if kresp.clicked() {
                    hear = Some((k.clone(), 100, TPQ));
                }
                if ui.rect_contains_pointer(kr) {
                    drop_to = Some(to.clone());
                }
                egui::Popup::context_menu(&kresp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.label(if is_kit { format!("A sound file for {}", k.label()) } else { format!("A recording to play from {}", k.label()) });
                    ui.add(egui::TextEdit::singleline(&mut ed.file_path).hint_text("Path of a WAV or MP3 file").desired_width(260.0));
                    ui.label(RichText::new("Or drop the file on this name.").weak().small());
                    let path = ed.file_path.trim().trim_matches(['\'', '"']).to_string();
                    ui.add_enabled_ui(!path.is_empty(), |ui| {
                        if is_kit {
                            if ui.button(format!("Use a sound file for {}", k.label())).clicked() {
                                file_act = Some((to.clone(), path.clone()));
                                ui.close();
                            }
                            if ui.button("Add a row from a file").clicked() {
                                file_act = Some((super::tracks::FileTo::NewRow, path.clone()));
                                ui.close();
                            }
                        } else if ui.button(format!("Add a zone from a file, played as recorded on {}", k.label())).clicked() {
                            file_act = Some((to.clone(), path.clone()));
                            ui.close();
                        }
                    });
                });
            }
            // Beats and bars.
            let bar = sec.bar_ticks().max(1);
            let mut tk = 0;
            while tk <= ticks {
                let strong = tk % bar == 0;
                let x = x_of(tk);
                p.line_segment([pos2(x, grid.top()), pos2(x, vel.bottom())], Stroke::new(if strong { 1.2 } else { 0.5 }, if strong { Color32::from_gray(110) } else { Color32::from_gray(60) }));
                if strong {
                    p.text(pos2(x + 2.0, grid.top()), egui::Align2::LEFT_TOP, format!("{}", tk / bar + 1), egui::FontId::proportional(9.0), v.weak_text_color());
                }
                tk += TPQ;
            }
            let row_of = |k: &Key| rows.iter().position(|r| r == k);
            let note_rect = |n: &Note| row_of(&n.key).map(|i| Rect::from_min_max(pos2(x_of(n.at), grid.top() + i as f32 * row_h + 1.0), pos2(x_of(n.at + n.len).max(x_of(n.at) + 4.0), grid.top() + (i + 1) as f32 * row_h - 1.0)));
            for (i, n) in ed.notes.iter().enumerate() {
                if let Some(r) = note_rect(n) {
                    let a = 0.45 + 0.55 * n.vel as f32 / 127.0;
                    p.rect_filled(r, 2.0, crate::widgets::dim(colour, a));
                    if ed.selected == Some(i) {
                        p.rect_stroke(r, 2.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
                    }
                }
                let x = x_of(n.at);
                let h = n.vel as f32 / 127.0 * (vel.height() - 2.0);
                p.line_segment([pos2(x + 1.0, vel.bottom()), pos2(x + 1.0, vel.bottom() - h)], Stroke::new(2.5, if ed.selected == Some(i) { Color32::WHITE } else { colour }));
            }
            if let Some(pt) = play_tick {
                let x = x_of(pt);
                p.line_segment([pos2(x, grid.top()), pos2(x, vel.bottom())], Stroke::new(1.5, Color32::WHITE));
                // While it plays, the grid turns the page when the playhead reaches its edge.
                let clip = ui.clip_rect();
                if follow && ed.drag.is_none() && (x > clip.right() - 8.0 || x < clip.left() + 60.0) {
                    ui.scroll_to_rect(Rect::from_x_y_ranges(x - 60.0..=x - 59.0, grid.top()..=grid.top() + 1.0), Some(egui::Align::Min));
                }
            }
            p.extend(key_shapes);
            p.rect_stroke(vel, 0.0, Stroke::new(0.5, Color32::from_gray(70)), egui::StrokeKind::Inside);
            p.text(pos2(kx + 4.0, vel.center().y), egui::Align2::LEFT_CENTER, "How hard", egui::FontId::proportional(10.0), v.weak_text_color());

            // The grid: add, move, lengthen, remove.
            // Not under the names: a right-click there is the row's menu, not "remove this note".
            let hit = Rect::from_min_max(pos2(grid.left().max(kx + KEYS_W), grid.top()), grid.max);
            let resp = ui.interact(hit, ui.id().with("editor-notes"), Sense::click_and_drag());
            let hit = |pos: Pos2, notes: &[Note]| notes.iter().enumerate().rev().find(|(_, n)| note_rect(n).is_some_and(|r| r.expand(1.0).contains(pos))).map(|(i, _)| i);
            // Where the press began: by the time a drag starts the pointer has already left a short note.
            let origin = ui.input(|i| i.pointer.press_origin());
            if resp.drag_started() {
                if let Some(pos) = origin.or(resp.interact_pointer_pos()) {
                    if let Some(i) = hit(pos, &ed.notes) {
                        let r = note_rect(&ed.notes[i]).unwrap();
                        ed.selected = Some(i);
                        ed.drag = Some(if pos.x > r.right() - 6.0_f32.min(r.width() / 3.0) { Drag::Resize { idx: i } } else { Drag::Move { idx: i, grab: tick_of(pos.x) - ed.notes[i].at } });
                        let n = &ed.notes[i];
                        hear = Some((n.key.clone(), n.vel, n.len));
                    }
                }
            }
            if resp.dragged() {
                if let (Some(pos), Some(d)) = (resp.interact_pointer_pos(), ed.drag.clone()) {
                    match d {
                        Drag::Move { idx, grab } => {
                            let at = snap_to(tick_of(pos.x) - grab, ed.snap).clamp(-sec.bar_ticks(), ticks - 1);
                            let row = (((pos.y - grid.top()) / row_h).floor() as isize).clamp(0, rows.len() as isize - 1) as usize;
                            if let Some(n) = ed.notes.get_mut(idx) {
                                if n.key != rows[row] {
                                    hear = Some((rows[row].clone(), n.vel, n.len));
                                }
                                n.at = at;
                                n.key = rows[row].clone();
                            }
                        }
                        Drag::Resize { idx } => {
                            if let Some(n) = ed.notes.get_mut(idx) {
                                let end = snap_to(tick_of(pos.x), ed.snap).max(n.at + ed.snap.max(TPQ / 16));
                                n.len = end - n.at;
                            }
                        }
                        _ => {}
                    }
                }
            }
            if resp.drag_stopped() && matches!(ed.drag, Some(Drag::Move { .. } | Drag::Resize { .. })) {
                if let Some(Drag::Resize { idx }) = ed.drag
                    && let Some(n) = ed.notes.get(idx)
                {
                    hear = Some((n.key.clone(), n.vel, n.len));
                }
                ed.drag = None;
                commit_notes = true;
            }
            if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    match hit(pos, &ed.notes) {
                        Some(i) => ed.selected = Some(i),
                        None => {
                            let row = (((pos.y - grid.top()) / row_h).floor() as usize).min(rows.len() - 1);
                            let at = snap_down(tick_of(pos.x), ed.snap).max(0);
                            let len = if ed.snap > 1 { ed.snap } else { TPQ / 4 };
                            ed.notes.push(Note { at, len, key: rows[row].clone(), vel: 100, glide: 0 });
                            hear = Some((rows[row].clone(), 100, len));
                            ed.selected = Some(ed.notes.len() - 1);
                            commit_notes = true;
                        }
                    }
                }
            }
            if resp.secondary_clicked() {
                if let Some(i) = resp.interact_pointer_pos().and_then(|pos| hit(pos, &ed.notes)) {
                    ed.notes.remove(i);
                    ed.selected = None;
                    commit_notes = true;
                }
            }
            if let Some(i) = ed.selected {
                if ui.input(|inp| inp.key_pressed(egui::Key::Delete) || inp.key_pressed(egui::Key::Backspace)) && !super::typing_now(ui.ctx()) && i < ed.notes.len() {
                    ed.notes.remove(i);
                    ed.selected = None;
                    commit_notes = true;
                }
            }
            if let Some(pos) = resp.hover_pos() {
                if let Some(i) = hit(pos, &ed.notes) {
                    let r = note_rect(&ed.notes[i]).unwrap();
                    if pos.x > r.right() - 6.0_f32.min(r.width() / 3.0) {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    } else {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                    }
                }
            }

            // The velocity strip: drag a note's line up or down.
            let vresp = ui.interact(vel, ui.id().with("editor-vel"), Sense::click_and_drag());
            let near = |x: f32, notes: &[Note], sel: Option<usize>| {
                if let Some(s) = sel.filter(|s| notes.get(*s).is_some_and(|n| (x_of(n.at) - x).abs() < 8.0)) {
                    return Some(s);
                }
                notes.iter().enumerate().map(|(i, n)| (i, (x_of(n.at) - x).abs())).filter(|(_, d)| *d < 8.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
            };
            if vresp.drag_started() || vresp.clicked() {
                if let Some(pos) = vresp.interact_pointer_pos() {
                    if let Some(i) = near(pos.x, &ed.notes, ed.selected) {
                        ed.selected = Some(i);
                        ed.drag = Some(Drag::Vel { idx: i });
                    }
                }
            }
            if let (Some(Drag::Vel { idx }), Some(pos)) = (ed.drag.clone(), vresp.interact_pointer_pos()) {
                if vresp.dragged() || vresp.clicked() {
                    if let Some(n) = ed.notes.get_mut(idx) {
                        n.vel = (((vel.bottom() - pos.y) / (vel.height() - 2.0)) * 127.0).round().clamp(1.0, 127.0) as u8;
                    }
                }
                if vresp.drag_stopped() || vresp.clicked() {
                    if let Some(n) = ed.notes.get(idx) {
                        hear = Some((n.key.clone(), n.vel, n.len));
                    }
                    ed.drag = None;
                    commit_notes = true;
                }
            }

            // Recordings: blocks to slide along.
            if !ed.audio.is_empty() {
                p.text(pos2(outer.left() + 4.0, audio_r.center().y), egui::Align2::LEFT_CENTER, "Recordings", egui::FontId::proportional(10.0), v.weak_text_color());
                let lanes = ed.audio.len().max(1) as f32;
                let mut rects = vec![];
                for (i, a) in ed.audio.iter().enumerate() {
                    let len = super::tracks::audio_ticks(a, sec, None).max(TPQ / 4);
                    let h = audio_r.height() / lanes;
                    let r = Rect::from_min_max(pos2(x_of(a.at), audio_r.top() + i as f32 * h), pos2(x_of(a.at + len), audio_r.top() + (i + 1) as f32 * h - 1.0));
                    p.rect_filled(r, 2.0, crate::widgets::dim(colour, 0.4));
                    p.rect_stroke(r, 2.0, Stroke::new(1.0, colour), egui::StrokeKind::Inside);
                    let name = std::path::Path::new(&a.file).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    p.with_clip_rect(r).text(r.left_center() + vec2(3.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(9.5), v.text_color());
                    rects.push(r);
                }
                let aresp = ui.interact(audio_r, ui.id().with("editor-audio"), Sense::click_and_drag());
                if aresp.drag_started() {
                    if let Some(pos) = ui.input(|i| i.pointer.press_origin()).or(aresp.interact_pointer_pos()) {
                        if let Some(i) = rects.iter().position(|r| r.contains(pos)) {
                            ed.drag = Some(Drag::Audio { idx: i, grab: tick_of(pos.x) - ed.audio[i].at });
                        }
                    }
                }
                if let (Some(Drag::Audio { idx, grab }), Some(pos)) = (ed.drag.clone(), aresp.interact_pointer_pos()) {
                    if aresp.dragged() {
                        ed.audio[idx].at = snap_to(tick_of(pos.x) - grab, ed.snap).clamp(-sec.bar_ticks(), ticks - 1);
                    }
                    if aresp.drag_stopped() {
                        ed.drag = None;
                        commit_audio = Some(idx);
                    }
                }
            }

            // A lane per moving setting.
            for (ci, cv) in ed.curves.iter_mut().enumerate() {
                let lane = Rect::from_min_size(pos2(grid.left(), audio_r.bottom() + 4.0 + ci as f32 * CURVE_H), vec2(grid_w, CURVE_H - 6.0));
                p.rect_filled(lane, 0.0, v.extreme_bg_color);
                p.text(pos2(outer.left() + 4.0, lane.top() + 2.0), egui::Align2::LEFT_TOP, param_words(&cv.param), egui::FontId::proportional(9.5), v.text_color());
                let (mut lo, mut hi) = param_range(&cv.param);
                for v in cv.points.iter().map(|pt| pt.value).chain(cv.lfos.iter().flat_map(|l| [l.lo, l.hi])) {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
                let y_of = |val: f32| lane.bottom() - (val - lo) / (hi - lo).max(1e-6) * lane.height();
                let val_of = |y: f32| (lo + (lane.bottom() - y) / lane.height() * (hi - lo)).clamp(lo, hi);
                let mut line = vec![];
                for (k, pt) in cv.points.iter().enumerate() {
                    if k > 0 && cv.points[k - 1].shape == Shape::Step {
                        line.push(pos2(x_of(pt.at), y_of(cv.points[k - 1].value)));
                    }
                    line.push(pos2(x_of(pt.at), y_of(pt.value)));
                }
                if let (Some(f), Some(l)) = (line.first().copied(), line.last().copied()) {
                    line.insert(0, pos2(lane.left(), f.y));
                    line.push(pos2(lane.right(), l.y));
                }
                if !cv.lfos.is_empty() {
                    // A wobble: read the curve every two pixels.
                    line = (0..=(lane.width() / 2.0) as usize)
                        .filter_map(|k| {
                            let x = lane.left() + k as f32 * 2.0;
                            cv.value_at((x - grid.left()) as f64 / px_tick as f64).map(|val| pos2(x, y_of(val)))
                        })
                        .collect();
                }
                p.add(egui::Shape::line(line, Stroke::new(1.5, BRAND)));
                for pt in &cv.points {
                    p.circle_filled(pos2(x_of(pt.at), y_of(pt.value)), 4.0, Color32::WHITE);
                }
                let cresp = ui.interact(lane, ui.id().with(("editor-curve", ci)), Sense::click_and_drag()).on_hover_text("Drag a dot to move it, double-click to add one, right-click a dot to remove it, right-click elsewhere to make it wobble in time.");
                let hit_pt = |pos: Pos2, pts: &[Point]| pts.iter().position(|pt| pos2(x_of(pt.at), y_of(pt.value)).distance(pos) < 7.0);
                if cresp.drag_started() {
                    if let Some(i) = ui.input(|i| i.pointer.press_origin()).or(cresp.interact_pointer_pos()).and_then(|pos| hit_pt(pos, &cv.points)) {
                        ed.drag = Some(Drag::Point { curve: ci, idx: i });
                    }
                }
                if let (Some(Drag::Point { curve, idx }), Some(pos)) = (ed.drag.clone(), cresp.interact_pointer_pos()) {
                    if curve == ci {
                        if cresp.dragged() {
                            if let Some(pt) = cv.points.get_mut(idx) {
                                pt.at = snap_to(tick_of(pos.x), ed.snap).clamp(0, ticks);
                                pt.value = val_of(pos.y);
                            }
                        }
                        if cresp.drag_stopped() {
                            ed.drag = None;
                            cv.points.sort_by_key(|p| p.at);
                            commit_curve = Some(ci);
                        }
                    }
                }
                if cresp.clicked() && super::tracks::second_click(ui, &cresp, &format!("curve-{ci}")) {
                    if let Some(pos) = cresp.interact_pointer_pos() {
                        if hit_pt(pos, &cv.points).is_none() {
                            cv.points.push(Point { at: snap_to(tick_of(pos.x), ed.snap).clamp(0, ticks), value: val_of(pos.y), shape: Shape::Lin });
                            cv.points.sort_by_key(|p| p.at);
                            commit_curve = Some(ci);
                        }
                    }
                }
                // Right-click off the dots: a menu to make the setting wobble in time.
                let menu_ok = ui.id().with(("editor-curve-wobble", ci));
                if cresp.secondary_clicked() {
                    let on_dot = ui.input(|i| i.pointer.press_origin()).or(cresp.interact_pointer_pos()).and_then(|pos| hit_pt(pos, &cv.points)).is_some();
                    ui.data_mut(|d| d.insert_temp(menu_ok, !on_dot));
                }
                if ui.data(|d| d.get_temp::<bool>(menu_ok)).unwrap_or(false) {
                    cresp.context_menu(|ui| {
                        if wobble_menu(ui, cv, ticks) {
                            commit_curve = Some(ci);
                        }
                    });
                }
                if cresp.secondary_clicked() {
                    if let Some(i) = ui.input(|i| i.pointer.press_origin()).or(cresp.interact_pointer_pos()).and_then(|pos| hit_pt(pos, &cv.points)) {
                        cv.points.remove(i);
                        if cv.points.is_empty() && cv.lfos.is_empty() {
                            remove_curve = Some(ci);
                        } else {
                            commit_curve = Some(ci);
                        }
                    }
                }
            }
        });
        // Below the grid: the recordings' settings and adding a moving setting.
        for i in 0..ed.audio.len() {
            if audio_strip(ui, &mut ed.audio[i]) {
                commit_audio = Some(i);
            }
        }
        ui.horizontal(|ui| {
            ui.menu_button("Make a setting move", |ui| {
                let mut params: Vec<String> = vec!["level".into(), "pan".into()];
                params.extend(tv.buses.iter().map(|b| format!("send:{}", b.name)));
                params.extend(t.fx.iter().map(|f| format!("fx:{}", f.label())));
                for prm in params {
                    let have = ed.curves.iter().any(|c| c.param == prm);
                    if ui.add_enabled(!have, egui::Button::new(param_words(&prm))).clicked() {
                        let (lo, hi) = param_range(&prm);
                        let mid = if prm == "level" || prm.starts_with("send:") { 0.0f32.clamp(lo, hi) } else { (lo + hi) / 2.0 };
                        ed.curves.push(Curve { param: prm, points: vec![Point { at: 0, value: mid, shape: Shape::Lin }, Point { at: ticks, value: mid, shape: Shape::Lin }], lfos: vec![] });
                        commit_curve = Some(ed.curves.len() - 1);
                        ui.close();
                    }
                }
            });
            let n = ed.notes.len();
            ui.label(RichText::new(match n {
                0 => "No notes yet.".to_string(),
                1 => "1 note.".to_string(),
                n => format!("{n} notes."),
            }).weak());
        });

        if let Some((key, vel, len)) = hear {
            let secs = len.max(1) as f64 * 60.0 / (sec.tempo.max(1.0) * TPQ as f64);
            audition::hear(ui.ctx(), t, Some(tv.dir.clone()), key, vel, secs, self.remote.rate);
        }
        // Save what the gesture did, once.
        let (track, section, name) = (t.id.clone(), ed.section.clone(), t.name.clone());
        let part = crate::builder::part_title(&section);
        if let Some(to) = drop_to {
            self.tracks_ui.under_ptr = Some((t.id.clone(), to));
        }
        if let Some((to, path)) = file_act {
            ed.file_path.clear();
            self.file_to_track(&t.id, to, std::path::Path::new(&path));
        }
        if commit_notes {
            if ed.notes.is_empty() {
                if t.parts.get(&section).is_some_and(|c| c.iter().any(|c| c.id() == ed.clip)) {
                    self.track_call("remove_clip", json!({ "track": track, "section": section, "clip": ed.clip }), format!("{name} plays nothing in {part} now."), format!("removing {name}'s notes in {part}"));
                }
            } else {
                let mut notes = ed.notes.clone();
                notes.sort_by(|a, b| a.at.cmp(&b.at).then(a.key.cmp(&b.key)));
                self.track_call("set_clip", notes_args(&track, &section, &ed.clip, &notes), format!("Changed {name}'s notes in {part}."), format!("{name}'s notes in {part}"));
            }
        }
        if let Some(i) = commit_audio {
            if let Some(a) = ed.audio.get(i) {
                self.track_call("set_clip", audio_args(&track, &section, a), format!("Changed {name}'s recording in {part}."), format!("{name}'s recording in {part}"));
            }
        }
        if let Some(i) = remove_curve {
            let param = ed.curves.remove(i).param;
            self.track_call("set_curve", json!({ "track": track, "section": section, "param": param, "points": [] }), format!("{} stays put again in {part}.", param_words(&param)), format!("a moving setting in {part}"));
        } else if let Some(i) = commit_curve {
            if let Some(c) = ed.curves.get(i) {
                self.track_call("set_curve", json!({ "track": track, "section": section, "param": c.param, "points": c.points, "lfos": c.lfos }), format!("{} moves in {part} now.", param_words(&c.param)), format!("a moving setting in {part}"));
            }
        }
    }
}

/// Hearing one note at once, through the track's own sound. Notes are made on a thread of their own (a synth or a
/// sample can take a moment the first time) and handed to the engine by the window after the frame.
pub(crate) mod audition {
    use crate::engine::Voice;
    use song::tracks::{Key, Track};
    use std::path::PathBuf;
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Mutex, OnceLock};

    struct Job {
        track: Track,
        dir: Option<PathBuf>,
        key: Key,
        vel: u8,
        dur_s: f64,
        rate: u32,
        /// Only made ready (loaded), not heard.
        warm: bool,
        ctx: Option<egui::Context>,
    }

    static TX: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
    static READY: Mutex<Option<Box<Voice>>> = Mutex::new(None);

    fn send(job: Job) {
        let tx = TX.get_or_init(|| {
            let (tx, rx) = channel::<Job>();
            std::thread::Builder::new()
                .name("audition".into())
                .spawn(move || {
                    while let Ok(mut job) = rx.recv() {
                        // Only the newest note matters: a fast drag leaves older ones behind.
                        while let Ok(next) = rx.try_recv() {
                            job = next;
                        }
                        let Ok(st) = song::track_render::audition(&job.track, job.dir.as_deref(), job.key, job.vel, job.dur_s, job.rate, 2.0) else { continue };
                        if job.warm || st.l.is_empty() {
                            continue;
                        }
                        *READY.lock().unwrap() = Some(Box::new(Voice { l: st.l, r: st.r }));
                        if let Some(c) = job.ctx {
                            c.request_repaint();
                        }
                    }
                })
                .expect("audition thread");
            Mutex::new(tx)
        });
        let _ = tx.lock().unwrap().send(job);
    }

    /// Plays one note of the track (its length capped at a second and a half).
    pub fn hear(ctx: &egui::Context, track: &Track, dir: Option<PathBuf>, key: Key, vel: u8, dur_s: f64, rate: u32) {
        if track.sound.trim().is_empty() {
            return;
        }
        send(Job { track: track.clone(), dir, key, vel, dur_s: dur_s.clamp(0.05, 1.5), rate, warm: false, ctx: Some(ctx.clone()) });
    }

    /// Loads the track's sound ahead of the first note.
    pub fn warm(track: &Track, dir: Option<PathBuf>, key: Key, rate: u32) {
        if track.sound.trim().is_empty() {
            return;
        }
        send(Job { track: track.clone(), dir, key, vel: 1, dur_s: 0.05, rate, warm: true, ctx: None });
    }

    /// A note made and waiting to be sent to the engine.
    pub fn ready() -> Option<Box<Voice>> {
        READY.lock().unwrap().take()
    }
}

/// The arguments of `set_clip` for a notes clip.
pub fn notes_args(track: &str, section: &str, clip: &str, notes: &[Note]) -> Value {
    json!({ "track": track, "section": section, "clip": clip, "notes": notes })
}

/// The arguments of `set_clip` for a recording: all its settings, as `kind: "audio"`.
pub fn audio_args(track: &str, section: &str, a: &AudioClip) -> Value {
    let mut v = serde_json::to_value(Clip::Audio(a.clone())).unwrap_or_default();
    if let Some(o) = v.as_object_mut() {
        let id = o.remove("id").unwrap_or(json!(a.id));
        o.insert("clip".into(), id);
        o.insert("track".into(), json!(track));
        o.insert("section".into(), json!(section));
    }
    v
}

/// One line of settings for a recording; true when one was changed and let go.
fn audio_strip(ui: &mut Ui, a: &mut AudioClip) -> bool {
    let mut done = false;
    let name = std::path::Path::new(&a.file).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(name).strong());
        let mut fin = |_ui: &mut Ui, r: egui::Response| {
            if r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged() && !r.has_focus()) {
                done = true;
            }
        };
        ui.label("Louder");
        let r = ui.add(egui::DragValue::new(&mut a.gain_db).range(-40.0..=12.0).speed(0.2).suffix(" steps"));
        fin(ui, r);
        ui.label("Fade in");
        let mut f = a.fade_in_s.unwrap_or(0.005);
        let r = ui.add(egui::DragValue::new(&mut f).range(0.0..=10.0).speed(0.01).suffix(" s"));
        if r.changed() {
            a.fade_in_s = Some(f);
        }
        fin(ui, r);
        ui.label("Fade out");
        let mut f = a.fade_out_s.unwrap_or(0.005);
        let r = ui.add(egui::DragValue::new(&mut f).range(0.0..=10.0).speed(0.01).suffix(" s"));
        if r.changed() {
            a.fade_out_s = Some(f);
        }
        fin(ui, r);
        ui.label("Higher/lower");
        let r = ui.add(egui::DragValue::new(&mut a.semitones).range(-24.0..=24.0).speed(0.1));
        fin(ui, r);
        let r = ui.checkbox(&mut a.reverse, "Backwards");
        fin(ui, r);
        let mut sp = a.speed.unwrap_or([1.0, 1.0]);
        ui.label("Speed from");
        let r1 = ui.add(egui::DragValue::new(&mut sp[0]).range(0.05..=4.0).speed(0.01));
        ui.label("to");
        let r2 = ui.add(egui::DragValue::new(&mut sp[1]).range(0.05..=4.0).speed(0.01));
        if r1.changed() || r2.changed() {
            a.speed = if sp == [1.0, 1.0] { None } else { Some(sp) };
        }
        fin(ui, r1);
        fin(ui, r2);
    });
    done
}

/// The kit rows to draw and how many are folded away. `used` remembers rows already on show (it starts as
/// the rows the notes use, or the plain drum rows) and only grows, so a row never vanishes mid-drag.
fn kit_rows(all: &[String], used: &mut Vec<String>, notes: &[Note], more: bool) -> (Vec<String>, usize) {
    let in_notes: Vec<String> = notes.iter().filter_map(|n| if let Key::Row(r) = &n.key { Some(r.clone()) } else { None }).collect();
    if used.is_empty() {
        *used = if in_notes.is_empty() { super::tracks::core_rows(all) } else { in_notes.clone() };
    }
    for r in in_notes {
        if !used.contains(&r) {
            used.push(r);
        }
    }
    // In the kit's order; rows the kit does not have (written by a script) come after.
    let mut shown: Vec<String> = all.iter().filter(|r| used.contains(r)).cloned().collect();
    shown.extend(used.iter().filter(|r| !all.contains(r)).cloned());
    let rest: Vec<String> = all.iter().filter(|r| !shown.contains(r)).cloned().collect();
    let hidden = rest.len();
    if more {
        shown.extend(rest);
    }
    (shown, hidden)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kit_rows_used_first_rest_folded() {
        let all: Vec<String> = sj::track_check::CLUB_ROWS.iter().map(|s| s.to_string()).collect();
        let mut sorted = all.clone();
        sorted.sort();
        sorted.sort_by_key(|r| super::super::tracks::kit_rank("kit:club", r));
        assert_eq!(sorted, all, "the kit's own order comes back from a sorted list");
        let mut used = vec![];
        let (shown, hidden) = kit_rows(&all, &mut used, &[], false);
        assert_eq!(shown, vec!["kick", "clap", "snare", "hat", "open-hat"]);
        assert_eq!(hidden, all.len() - 5);
        let n = |k: &str| Note { at: 0, len: 240, key: Key::Row(k.into()), vel: 100, glide: 0 };
        let (shown, _) = kit_rows(&all, &mut used, &[n("shaker"), n("kick")], false);
        assert_eq!(shown.last().map(|s| s.as_str()), Some("shaker"));
        assert!(shown.contains(&"snare".to_string()), "rows on show stay while the editor is open");
        let (shown, hidden) = kit_rows(&all, &mut used, &[], true);
        assert_eq!(shown.len(), all.len());
        assert_eq!(hidden, all.len() - 6, "the folded count stays for the button");
        let mut fresh = vec![];
        let (shown, _) = kit_rows(&all, &mut fresh, &[n("ride")], false);
        assert_eq!(shown, vec!["ride"]);
    }

    #[test]
    fn snapping() {
        assert_eq!(snap_to(250, 240), 240);
        assert_eq!(snap_to(370, 240), 480);
        assert_eq!(snap_down(470, 240), 240);
        assert_eq!(snap_down(-10, 240), -240);
        assert_eq!(snap_to(333, 1), 333);
    }

    #[test]
    fn notes_go_out_as_the_tool_reads_them() {
        let notes = vec![Note { at: 0, len: 240, key: Key::Row("kick".into()), vel: 100, glide: 0 }, Note { at: 480, len: 240, key: Key::Pitch(60), vel: 90, glide: 0 }];
        let v = notes_args("t1", "a", "main", &notes);
        assert_eq!(v["notes"], json!([[0, 240, "kick", 100], [480, 240, 60, 90]]));
        let back: Vec<Note> = serde_json::from_value(v["notes"].clone()).unwrap();
        assert_eq!(back, notes);
    }

    #[test]
    fn a_recording_keeps_its_settings() {
        let a = AudioClip { id: "horns".into(), file: "takes/h.wav".into(), at: 960, gain_db: -3.0, reverse: true, ..Default::default() };
        let v = audio_args("t1", "a", &a);
        assert_eq!(v["kind"], "audio");
        assert_eq!(v["clip"], "horns");
        assert!(v.get("id").is_none());
        assert_eq!(v["at"], 960);
        assert_eq!(v["reverse"], true);
    }
}

/// The right-click menu of a curve lane: wobble the setting in time with the song, across the whole part.
/// Returns true when the curve changed.
fn wobble_menu(ui: &mut egui::Ui, cv: &mut Curve, ticks: i64) -> bool {
    use song::tracks::{Lfo, LfoShape};
    let mut changed = false;
    ui.label("Wobble in time with the song");
    let (lo, hi) = param_range(&cv.param);
    let (wlo, whi) = if cv.param == "level" || cv.param.starts_with("send:") {
        (hi.min(0.0) - 18.0, hi.min(0.0))
    } else {
        (lo + (hi - lo) * 0.15, lo + (hi - lo) * 0.85)
    };
    let shape = cv.lfos.first().map(|l| l.shape).unwrap_or_default();
    for (words, every) in [("Once a beat", 960), ("Twice a beat", 480), ("Four times a beat", 240), ("Eight times a beat", 120)] {
        let on = cv.lfos.len() == 1 && cv.lfos[0].every == every;
        if ui.selectable_label(on, words).clicked() {
            let (l, h) = cv.lfos.first().map(|l| (l.lo, l.hi)).unwrap_or((wlo, whi));
            cv.lfos = vec![Lfo { from: 0, to: ticks.max(1), every, shape, lo: l, hi: h, phase: 0.0 }];
            changed = true;
            ui.close();
        }
    }
    if !cv.lfos.is_empty() {
        ui.separator();
        for (words, s) in [("Smooth", LfoShape::Sine), ("Up and down", LfoShape::Tri), ("Falling", LfoShape::Saw), ("Rising", LfoShape::Ramp), ("On and off", LfoShape::Square)] {
            if ui.selectable_label(shape == s, words).clicked() {
                cv.lfos.iter_mut().for_each(|l| l.shape = s);
                changed = true;
                ui.close();
            }
        }
        ui.separator();
        if ui.button("Stop wobbling").clicked() {
            cv.lfos.clear();
            if cv.points.is_empty() {
                let mid = (wlo + whi) / 2.0;
                cv.points = vec![Point { at: 0, value: mid, shape: Shape::Lin }];
            }
            changed = true;
            ui.close();
        }
    }
    changed
}
