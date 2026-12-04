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
/// The "how hard" strip folded, when the panel is short.
const VEL_THIN: f32 = 16.0;
/// The thin lane under the setting lanes where a new moving setting starts.
const ADD_H: f32 = 16.0;
/// The bar numbers over the grid.
const RULER_H: f32 = 13.0;
/// Row heights Option + pinch goes between.
const ROW_MIN: f32 = 8.0;
const ROW_MAX: f32 = 36.0;

fn is_black(p: u8) -> bool {
    matches!(p % 12, 1 | 3 | 6 | 8 | 10)
}

/// One piano key in the row of note `n`: white keys run the full width and meet where a real keyboard's do (between
/// E and F, and B and C, on the row's edge; elsewhere half-way under the black key); black keys are shorter and dark.
/// Every C has its name, and so does the key under the pointer. `on`: a note on it is sounding or selected.
fn piano_key(p: &egui::Painter, r: Rect, n: u8, on: bool, hover: bool, colour: Color32) {
    let lit = |base: Color32| if on { crate::widgets::dim(colour, 1.0) } else if hover { base.lerp_to_gamma(Color32::from_rgb(150, 170, 200), 0.35) } else { base };
    let edge = Color32::from_gray(120);
    let black_w = r.width() * 0.6;
    if is_black(n) {
        // The white keys either side reach into this row; the black key sits on top of them.
        p.rect_filled(r, 0.0, Color32::from_gray(228));
        p.line_segment([pos2(r.left() + black_w, r.center().y), pos2(r.right(), r.center().y)], Stroke::new(1.0, edge));
        let k = Rect::from_min_max(r.min + vec2(0.0, 0.5), pos2(r.left() + black_w, r.bottom() - 0.5));
        p.rect_filled(k, egui::CornerRadius { nw: 0, sw: 0, ne: 2, se: 2 }, if on { crate::widgets::dim(colour, 1.0) } else if hover { Color32::from_gray(70) } else { Color32::from_gray(24) });
    } else {
        p.rect_filled(r, 0.0, lit(Color32::from_gray(228)));
        // E/F and B/C meet on the row edge.
        if matches!(n % 12, 4 | 11) {
            p.line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, edge));
        }
    }
    if n % 12 == 0 || hover {
        let name = song::theory::key_name(n);
        let ink = if on { Color32::WHITE } else { Color32::from_gray(40) };
        let size = (r.height() * 0.72).clamp(8.0, 12.0);
        p.text(pos2(r.right() - 4.0, r.center().y), egui::Align2::RIGHT_CENTER, name, egui::FontId::proportional(size), ink);
    }
}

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
    /// Width of one beat on screen; 0 fits the whole part to the panel.
    px_beat: f32,
    /// The tick at the left edge of the grid.
    left_t: f32,
    /// Height of one row; 0 is the starting height.
    row_h: f32,
    /// How far the rows are scrolled down, on screen.
    scroll_y: f32,
    /// Once, when opened: the piano key to put in the middle of the rows.
    centre: Option<u8>,
    /// The song version the working copy was read from.
    rev: u64,
    loaded: bool,
    notes: Vec<Note>,
    audio: Vec<AudioClip>,
    curves: Vec<Curve>,
    selected: Option<usize>,
    drag: Option<Drag>,
    /// Lowest and highest piano key there are rows for (a piano's, wider when notes are outside it).
    lo: u8,
    hi: u8,
    new_row: String,
    /// Kit rows on show; it only grows while the editor is open, so a row never vanishes under a drag.
    used: Vec<String>,
    /// The kit's other rows are shown too.
    more: bool,
    /// The path typed in a row's "Use a sound file" menu.
    file_path: String,
    /// Just opened: the Editor panel should come to the front.
    pub fresh: bool,
    /// The band's own drums in this part (the jam's groove), not a track.
    pub band_drums: bool,
    /// The pointer is over the editor (Space then loops its part).
    hovered: bool,
    drawn: bool,
    /// What was looping before Space in the editor looped this part, to go back to when it stops.
    restore: Option<Option<String>>,
    /// How long a clicked note is (ticks): the last length drawn or used, a quarter at first.
    last_len: i64,
    /// The editor's own playhead in the part (ticks), put there with a click on the bar numbers.
    cursor: Option<i64>,
}

/// How an editor was zoomed and scrolled, kept per track and part while the window is open.
#[derive(Clone, Copy)]
struct ViewKept {
    px_beat: f32,
    left_t: f32,
    row_h: f32,
    scroll_y: f32,
}

fn kept_id(track: &str, section: &str, clip: &str) -> egui::Id {
    egui::Id::new(("editor-view", track, section, clip))
}

/// Space in the editor: only this clip plays (or with the band), round its bars.
#[derive(Clone, Debug)]
pub(crate) struct ClipPlay {
    pub track: String,
    pub section: String,
    pub name: String,
    pub band: bool,
    /// The frame where the part (tick 0) starts.
    zero: usize,
    /// Frames the clip runs over in the song.
    range: (usize, usize),
    /// The loop the window had set, seen when this started (a change there means it was put back).
    seen: (Option<(usize, usize)>, bool),
}

impl Editor {
    pub fn new(track: &str, section: &str) -> Editor {
        Editor {
            track: track.into(),
            section: section.into(),
            clip: String::new(),
            snap: TPQ,
            px_beat: 0.0,
            left_t: 0.0,
            row_h: 0.0,
            scroll_y: 0.0,
            centre: None,
            rev: 0,
            loaded: false,
            notes: vec![],
            audio: vec![],
            curves: vec![],
            selected: None,
            drag: None,
            lo: 21,
            hi: 108,
            new_row: String::new(),
            used: vec![],
            more: false,
            file_path: String::new(),
            fresh: true,
            band_drums: false,
            hovered: false,
            drawn: false,
            restore: None,
            last_len: TPQ,
            cursor: None,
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
        let was = self.selected.and_then(|i| self.notes.get(i)).map(|n| (n.at, n.key.clone()));
        self.notes = note_clips.iter().find(|n| n.id == self.clip).map(|n| n.notes.clone()).unwrap_or_default();
        self.audio = clips.iter().filter_map(|c| if let Clip::Audio(a) = c { Some(a.clone()) } else { None }).collect();
        self.curves = t.curves.get(&self.section).cloned().unwrap_or_default();
        if !self.loaded {
            // The whole part fits the width; the rows open around the notes (middle C when there are none).
            let (lo, hi) = self.notes.iter().fold((127u8, 0u8), |m, n| match n.key {
                Key::Pitch(k) => (m.0.min(k), m.1.max(k)),
                _ => m,
            });
            self.centre = Some(if lo <= hi { ((lo as u16 + hi as u16) / 2) as u8 } else { 60 });
            // Drum hits are short and sit on sixteenths; other notes start a beat long, on the beat.
            if t.sound.starts_with("kit") || self.notes.iter().any(|n| matches!(n.key, Key::Row(_))) {
                self.snap = TPQ / 4;
            }
        }
        for n in &self.notes {
            if let Key::Pitch(k) = n.key {
                self.lo = self.lo.min(k);
                self.hi = self.hi.max(k);
            }
        }
        // The song keeps notes in time order, so the selected note is found again by where it is.
        self.selected = was.and_then(|(at, key)| self.notes.iter().position(|n| n.at == at && n.key == key)).or(self.selected.filter(|i| *i < self.notes.len()));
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
        self.keep_clip_play();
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

    /// Space: with the editor in front or under the pointer, plays only the clip it shows, round its bars, from
    /// its first bar (or the editor's playhead); `band` (Shift+Space) plays it with the other tracks. A band-drums
    /// editor loops its part. Space again stops. Elsewhere, plays or stops as usual.
    pub(super) fn space(&mut self, editor_focused: bool, band: bool) {
        if self.clip_play.is_some() {
            if self.playing || self.play_when_ready {
                self.toggle_play();
            }
            return self.end_clip_play();
        }
        let Some(ed) = self.tracks_ui.editor.as_mut() else { return self.toggle_play() };
        if !(editor_focused || ed.hovered) {
            return self.toggle_play();
        }
        if !ed.band_drums {
            if self.playing {
                return self.toggle_play();
            }
            return self.start_clip_play(band);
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

    /// Plays the editor's clip alone (or with the band), round the bars its notes are in.
    fn start_clip_play(&mut self, band: bool) {
        let Some(ed) = self.tracks_ui.editor.as_ref() else { return };
        let Some(v) = self.view.as_ref() else { return };
        let nth = if v.section.as_deref() == Some(ed.section.as_str()) { self.sel_copy } else { 0 };
        let (Some(song), Some(tv)) = (v.song.as_ref(), v.tracks.as_ref()) else { return };
        let (Some(s), Some(sec)) = (super::song::copy_of(song, &ed.section, nth).or_else(|| super::song::copy_of(song, &ed.section, 0)), tv.secs.get(&ed.section)) else { return };
        let ticks = sec.ticks().max(1);
        let bar = sec.bar_ticks().max(1);
        // The clip's bars: from the bar of its first note to the end of the bar of its last; the whole part when empty.
        let (mut a, mut b) = (0, ticks);
        if let (Some(first), Some(last)) = (ed.notes.iter().map(|n| n.at).min(), ed.notes.iter().map(|n| n.at + n.len).max()) {
            a = snap_down(first.max(0), bar);
            b = (((last + bar - 1) / bar) * bar).clamp(a + bar, ticks.max(a + bar));
        }
        let start = ed.cursor.filter(|c| *c >= a && *c < b).unwrap_or(a);
        let rate = v.rate.max(1) as f64;
        let per_tick = 60.0 / (s.tempo.max(1.0) * TPQ as f64);
        let frame = |t: i64| (((s.start_s + t as f64 * per_tick) * rate) as usize).min(v.frames);
        let range = (frame(a), frame(b).max(frame(a) + 1));
        let name = tv.track(&ed.track).map(|t| t.name.clone()).unwrap_or_default();
        let _ = self.remote.send(crate::engine::Msg::Range { range: Some(range), stop_at_end: false });
        let _ = self.remote.send(crate::engine::Msg::Seek(frame(start)));
        self.clip_play = Some(ClipPlay { track: ed.track.clone(), section: ed.section.clone(), name: name.clone(), band, range, zero: frame(0), seen: self.view_range });
        self.push_levels();
        self.toggle_play();
        let bars = (b - a) / bar;
        let bars = if bars == 1 { "1 bar".to_string() } else { format!("{bars} bars") };
        self.say(&if band { format!("Playing {name}'s clip with the band, round its {bars}. Space stops.") } else { format!("Playing only {name}'s clip, round its {bars}. Shift+Space plays it with the band; Space stops.") }, false);
    }

    /// Back to the song's own loop and every track heard.
    pub(crate) fn end_clip_play(&mut self) {
        if self.clip_play.take().is_none() {
            return;
        }
        if let Some(v) = self.view.as_ref() {
            let _ = self.remote.send(crate::engine::Msg::Range { range: v.range, stop_at_end: v.whole });
            self.view_range = (v.range, v.whole);
        }
        self.push_levels();
    }

    /// The top bar's words while a clip plays alone.
    pub(crate) fn clip_play_label(&self) -> Option<String> {
        self.clip_play.as_ref().map(|c| if c.band { format!("Playing {}'s clip + band", c.name) } else { format!("Playing {}'s clip", c.name) })
    }

    /// While a clip plays alone: the free track heard, if any other is to be silent (`None`: all as usual).
    pub(crate) fn clip_only(&self) -> Option<&str> {
        self.clip_play.as_ref().filter(|c| !c.band).map(|c| c.track.as_str())
    }

    /// After each frame: a clip playing alone ends when play stops; its loop wins over the song's.
    fn keep_clip_play(&mut self) {
        let Some(cp) = self.clip_play.as_mut() else { return };
        if !self.playing && !self.play_when_ready {
            return self.end_clip_play();
        }
        if self.view_range != cp.seen {
            cp.seen = self.view_range;
            let _ = self.remote.send(crate::engine::Msg::Range { range: Some(cp.range), stop_at_end: false });
        }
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
            egui::ScrollArea::both().id_salt("editor-band-drums").auto_shrink([false, false]).show(ui, |ui| self.editor_band_drums(ui, &ed));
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
        // The top line: which notes, snap, the kit's other rows; a hint while there is nothing yet.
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
            ui.label("Notes").on_hover_text("How long a note is when you click one in, and the steps notes start on and move by.");
            let shown = SNAPS.iter().find(|s| s.1 == ed.snap).map(|s| s.0).unwrap_or("1/16");
            egui::ComboBox::from_id_salt("editor-snap").selected_text(shown).width(90.0).show_ui(ui, |ui| {
                for (w, v) in SNAPS {
                    ui.selectable_value(&mut ed.snap, v, w);
                }
            });
            if is_kit && (hidden > 0 || ed.more) {
                let label = if ed.more { "Fewer sounds".to_string() } else { format!("More sounds ({hidden})") };
                if ui.small_button(label).on_hover_text("The kit's other sounds, as more rows.").clicked() {
                    ed.more = !ed.more;
                }
                if ed.more {
                    ui.add(egui::TextEdit::singleline(&mut ed.new_row).hint_text("another row").desired_width(80.0));
                }
            }
            if ed.notes.is_empty() && ed.audio.is_empty() {
                ui.add(egui::Label::new(RichText::new("Click to add a note; drag it or its end; right-click removes it.").weak().small()).truncate());
            } else {
                let n = ed.notes.len();
                ui.label(RichText::new(if n == 1 { "1 note".to_string() } else { format!("{n} notes") }).weak().small());
            }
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
        let mut commit_notes = false;
        let mut commit_curve: Option<usize> = None;
        let mut commit_audio: Option<usize> = None;
        let mut remove_curve: Option<usize> = None;
        // A note to hear: its key, how hard and how long (ticks).
        let mut hear: Option<(Key, u8, i64)> = None;
        // What the last change to the notes was, in words, for the status line.
        let mut said: Option<String> = None;
        // Where the playhead is in this part, when this part is the one looping.
        let clip_tick = self.clip_play.as_ref().filter(|c| c.track == ed.track && c.section == ed.section).and_then(|c| {
            let at = self.playhead();
            let rate = self.view.as_ref()?.rate.max(1) as f64;
            (at >= c.zero).then(|| ((at - c.zero) as f64 / rate * sec.tempo / 60.0 * TPQ as f64) as i64)
        });
        let play_tick = if self.clip_play.is_some() { clip_tick } else { None }.or_else(|| self.view.as_ref().filter(|v| self.clip_play.is_none() && v.section.as_deref() == Some(ed.section.as_str())).and_then(|v| {
            let (a, b) = v.range?;
            let at = self.playhead();
            (at >= a && at < b).then(|| ((at - a) as f64 / v.rate.max(1) as f64 * sec.tempo / 60.0 * TPQ as f64) as i64)
        }));
        // A sound file for a row (from its menu), and what a file dropped now would go to.
        let mut file_act: Option<(super::tracks::FileTo, String)> = None;
        let mut drop_to: Option<super::tracks::FileTo> = None;
        // The grid takes the panel's room; under it, the "how hard" strip, recordings and setting lanes, then one
        // line for a recording's settings and "make a setting move". The names on the left never scroll.
        let curves_h = ed.curves.len() as f32 * CURVE_H;
        let audio_h = if ed.audio.is_empty() { 0.0 } else { 30.0 };
        let footer = if ed.audio.is_empty() { 0.0 } else { 40.0 * ed.audio.len() as f32 };
        // When the panel is short the "how hard" strip folds to a thin bar, so the notes keep the room.
        let vel_h = if ui.available_height() - footer < 330.0 { VEL_THIN } else { VEL_H };
        let below = vel_h + audio_h + curves_h + ADD_H + 8.0;
        // The panel's own height, however short: the rows give way first, never the strips under them.
        let total_h = (ui.available_height() - footer).max(below + RULER_H + 40.0);
        let (outer, _) = ui.allocate_exact_size(vec2(ui.available_width().max(KEYS_W + 80.0), total_h), Sense::hover());
        let lanes_l = outer.left() + KEYS_W;
        // A thin ruler with the bar numbers on top: a click there puts the editor's playhead (where Space starts).
        let ruler = Rect::from_min_max(pos2(lanes_l, outer.top()), pos2(outer.right(), outer.top() + RULER_H));
        let nv = Rect::from_min_max(pos2(lanes_l, ruler.bottom()), pos2(outer.right(), outer.bottom() - below));
        let ticks = sec.ticks().max(TPQ);
        let lanes_w = (outer.right() - lanes_l - 2.0).max(40.0);
        let fit = lanes_w / ticks as f32;
        let mut px_tick = if ed.px_beat <= 0.0 { fit } else { (ed.px_beat / TPQ as f32).max(fit) };
        let mut row_h = if ed.row_h > 0.0 {
            ed.row_h
        } else if is_kit {
            (nv.height() / rows.len() as f32).clamp(16.0, ROW_MAX)
        } else {
            14.0
        };
        // Pinch or Cmd + wheel: wider or narrower beats. Option + pinch or Option + wheel: taller or shorter rows.
        // Swiping moves around.
        if ui.rect_contains_pointer(outer) {
            let (zoom, scroll, alt, at) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.modifiers.alt, i.pointer.hover_pos()));
            let at = at.unwrap_or(nv.center());
            if alt {
                let f = zoom * (scroll.y * 0.01).exp();
                if (f - 1.0).abs() > 1e-4 {
                    let y = (at.y - nv.top()).clamp(0.0, nv.height());
                    let row_at = (y + ed.scroll_y) / row_h;
                    row_h = (row_h * f).clamp(ROW_MIN, ROW_MAX);
                    ed.row_h = row_h;
                    ed.scroll_y = row_at * row_h - y;
                }
            } else {
                if (zoom - 1.0).abs() > 1e-4 {
                    let x = (at.x - lanes_l).max(0.0);
                    let t_at = ed.left_t + x / px_tick;
                    px_tick = (px_tick * zoom).clamp(fit, 600.0 / TPQ as f32 * 4.0);
                    ed.left_t = t_at - x / px_tick;
                    ed.px_beat = if px_tick <= fit * 1.0005 { 0.0 } else { px_tick * TPQ as f32 };
                }
                ed.left_t -= scroll.x / px_tick;
                ed.scroll_y -= scroll.y;
            }
            ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        }
        // Opened again: the zoom and place it had last time.
        let kid = kept_id(&ed.track, &ed.section, &ed.clip);
        if ed.centre.is_some()
            && let Some(k) = ui.data(|d| d.get_temp::<ViewKept>(kid))
        {
            ed.centre = None;
            (ed.px_beat, ed.left_t, ed.row_h, ed.scroll_y) = (k.px_beat, k.left_t, k.row_h, k.scroll_y);
            row_h = if k.row_h > 0.0 { k.row_h } else { row_h };
            px_tick = if k.px_beat <= 0.0 { fit } else { (k.px_beat / TPQ as f32).max(fit) };
        }
        if let Some(c) = ed.centre.take() {
            let i = rows.iter().position(|k| *k == Key::Pitch(c)).unwrap_or(0) as f32;
            ed.scroll_y = (i + 0.5) * row_h - nv.height() / 2.0;
        }
        let visible_t = lanes_w / px_tick;
        // While it plays, the grid turns the page when the playhead reaches its edge.
        if let Some(pt) = play_tick
            && self.playing
            && ed.drag.is_none()
            && (pt as f32 >= ed.left_t + visible_t * 0.97 || (pt as f32) < ed.left_t)
        {
            ed.left_t = pt as f32 - visible_t * 0.1;
        }
        ed.left_t = ed.left_t.clamp(0.0, (ticks as f32 - visible_t).max(0.0));
        ed.scroll_y = ed.scroll_y.clamp(0.0, (rows.len() as f32 * row_h - nv.height()).max(0.0));
        let grid_w = ticks as f32 * px_tick;
        {
            let grid = Rect::from_min_size(pos2(lanes_l - ed.left_t * px_tick, nv.top() - ed.scroll_y), vec2(grid_w, rows.len() as f32 * row_h));
            let vel = Rect::from_min_size(pos2(grid.left(), nv.bottom() + 4.0), vec2(grid_w, vel_h - 4.0));
            let audio_r = Rect::from_min_size(vel.left_bottom() + vec2(0.0, 4.0), vec2(grid_w, audio_h - 4.0));
            let x_of = |tick: i64| grid.left() + tick as f32 * px_tick;
            let tick_of = |x: f32| ((x - grid.left()) / px_tick).round() as i64;
            let lanes = Rect::from_min_max(pos2(lanes_l, outer.top()), outer.max);
            // Everything that moves with time is cut at the names; the notes also at the "how hard" strip.
            let p = ui.painter().with_clip_rect(lanes.intersect(ui.clip_rect()));
            let pg = ui.painter().with_clip_rect(nv.intersect(ui.clip_rect()));
            let gutter = Rect::from_min_max(outer.min, pos2(lanes_l, outer.bottom()));
            let pk = ui.painter().with_clip_rect(gutter.intersect(ui.clip_rect()));
            let pkeys = ui.painter().with_clip_rect(Rect::from_x_y_ranges(gutter.x_range(), nv.y_range()).intersect(ui.clip_rect()));
            let v = ui.visuals().clone();
            let kx = outer.left();
            let visible_rows = |i: usize| {
                let top = grid.top() + i as f32 * row_h;
                top + row_h > nv.top() && top < nv.bottom()
            };
            // Keys lit: under the selected or held note, and under notes sounding at the playhead.
            let mut lit: Vec<Key> = ed.selected.and_then(|i| ed.notes.get(i)).map(|n| n.key.clone()).into_iter().collect();
            if let Some(pt) = play_tick.filter(|_| self.playing) {
                lit.extend(ed.notes.iter().filter(|n| n.at <= pt && pt < n.at + n.len).map(|n| n.key.clone()));
            }
            let hover = ui.input(|i| i.pointer.hover_pos());
            // Rows and their names.
            for (i, k) in rows.iter().enumerate() {
                if !visible_rows(i) {
                    continue;
                }
                let r = Rect::from_min_size(pos2(grid.left(), grid.top() + i as f32 * row_h), vec2(grid_w, row_h));
                let black = matches!(k, Key::Pitch(p) if is_black(*p));
                pg.rect_filled(r, 0.0, if black { v.extreme_bg_color.gamma_multiply(0.75) } else { v.extreme_bg_color });
                let c_line = matches!(k, Key::Pitch(p) if p % 12 == 0);
                pg.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(if c_line { 1.0 } else { 0.5 }, if c_line { Color32::from_gray(70) } else { v.faint_bg_color }));
                let kr = Rect::from_min_size(pos2(kx, r.top()), vec2(KEYS_W - 2.0, row_h));
                let on = lit.contains(k);
                // The key is named under the pointer, on the keys or anywhere along its row in the grid.
                let hovered = hover.is_some_and(|h| nv.y_range().contains(h.y) && r.y_range().contains(h.y) && (kr.contains(h) || nv.x_range().contains(h.x)));
                match k {
                    Key::Pitch(n) => piano_key(&pkeys, kr, *n, on, hovered, colour),
                    Key::Row(_) => {
                        let bg = if on { crate::widgets::dim(colour, 0.6) } else if hovered { Color32::from_gray(64) } else { Color32::from_gray(48) };
                        pkeys.rect_filled(kr.shrink2(vec2(0.0, 0.5)), 2.0, bg);
                        pkeys.text(kr.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, k.label(), egui::FontId::proportional(11.0), if on { Color32::WHITE } else { v.text_color() });
                    }
                }
                // The row's name: right-click for a sound file of its own; a file dropped on it goes there.
                let to = match k {
                    Key::Row(r) => super::tracks::FileTo::Row(r.clone()),
                    Key::Pitch(n) => super::tracks::FileTo::Zone(Some(*n)),
                };
                let kresp = ui.interact(kr.intersect(Rect::from_x_y_ranges(gutter.x_range(), nv.y_range())), ui.id().with(("editor-key", i)), Sense::click());
                if kresp.clicked() {
                    hear = Some((k.clone(), 100, TPQ));
                }
                if kresp.hovered() {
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
            // Where the rows run out (a short kit), the gutter stays plain.
            pk.line_segment([pos2(lanes_l - 1.0, nv.top()), pos2(lanes_l - 1.0, nv.bottom())], Stroke::new(1.0, Color32::from_gray(20)));
            // Beats and bars.
            let bar = sec.bar_ticks().max(1);
            let mut tk = 0;
            while tk <= ticks {
                let strong = tk % bar == 0;
                let x = x_of(tk);
                p.line_segment([pos2(x, nv.top()), pos2(x, vel.bottom())], Stroke::new(if strong { 1.2 } else { 0.5 }, if strong { Color32::from_gray(110) } else { Color32::from_gray(60) }));
                if strong {
                    p.text(pos2(x + 2.0, ruler.top()), egui::Align2::LEFT_TOP, format!("{}", tk / bar + 1), egui::FontId::proportional(9.0), v.weak_text_color());
                }
                tk += TPQ;
            }
            let row_of = |k: &Key| rows.iter().position(|r| r == k);
            let note_rect = |n: &Note| row_of(&n.key).map(|i| Rect::from_min_max(pos2(x_of(n.at), grid.top() + i as f32 * row_h + 1.0), pos2(x_of(n.at + n.len).max(x_of(n.at) + 4.0), grid.top() + (i + 1) as f32 * row_h - 1.0)));
            for (i, n) in ed.notes.iter().enumerate() {
                if let Some(r) = note_rect(n) {
                    let a = 0.45 + 0.55 * n.vel as f32 / 127.0;
                    pg.rect_filled(r, 2.0, crate::widgets::dim(colour, a));
                    if ed.selected == Some(i) {
                        pg.rect_stroke(r, 2.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
                    }
                }
                let x = x_of(n.at);
                let h = n.vel as f32 / 127.0 * (vel.height() - 2.0);
                p.line_segment([pos2(x + 1.0, vel.bottom()), pos2(x + 1.0, vel.bottom() - h)], Stroke::new(2.5, if ed.selected == Some(i) { Color32::WHITE } else { colour }));
            }
            if let Some(pt) = play_tick {
                let x = x_of(pt);
                p.line_segment([pos2(x, nv.top()), pos2(x, vel.bottom())], Stroke::new(1.5, Color32::WHITE));
            }
            // The editor's own playhead: a click on the bar numbers puts it, a second click there takes it away.
            let rresp = ui.interact(ruler, ui.id().with("editor-ruler"), Sense::click()).on_hover_text("Click to start from here when Space plays the clip.");
            if rresp.clicked()
                && let Some(pos) = rresp.interact_pointer_pos()
            {
                let at = snap_down(tick_of(pos.x), ed.snap.max(1)).clamp(0, ticks - 1);
                ed.cursor = if ed.cursor == Some(at) { None } else { Some(at) };
            }
            if let Some(c) = ed.cursor {
                let x = x_of(c);
                p.line_segment([pos2(x, nv.top()), pos2(x, nv.bottom())], Stroke::new(1.0, BRAND));
                p.add(egui::Shape::convex_polygon(vec![pos2(x - 5.0, ruler.top()), pos2(x + 5.0, ruler.top()), pos2(x, ruler.bottom())], BRAND, Stroke::NONE));
            }
            p.rect_stroke(vel, 0.0, Stroke::new(0.5, Color32::from_gray(70)), egui::StrokeKind::Inside);
            pk.text(pos2(kx + 4.0, vel.center().y), egui::Align2::LEFT_CENTER, "How hard", egui::FontId::proportional(10.0), v.weak_text_color());

            // The grid: add, move, lengthen, remove.
            // Not under the names: a right-click there is the row's menu, not "remove this note".
            let hit = grid.intersect(nv);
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
                match ed.drag {
                    Some(Drag::Resize { idx }) => {
                        if let Some(n) = ed.notes.get(idx) {
                            hear = Some((n.key.clone(), n.vel, n.len));
                            ed.last_len = n.len.max(1);
                            said = Some(format!("{} is {} long now", note_words(n, sec), len_words(n.len)));
                        }
                    }
                    Some(Drag::Move { idx, .. }) => said = ed.notes.get(idx).map(|n| format!("Moved a note to {}", note_words(n, sec))),
                    _ => {}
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
                            // As long as the Notes box says, starting on that step (a beat lands on a beat).
                            // With the steps off: as long as the last note stretched (a beat at first).
                            let at = snap_down(tick_of(pos.x), ed.snap).max(0);
                            let len = if ed.snap > 1 { ed.snap } else { ed.last_len.max(1) };
                            ed.notes.push(Note { at, len, key: rows[row].clone(), vel: 100, glide: 0 });
                            said = ed.notes.last().map(|n| format!("Added {}", note_words(n, sec)));
                            hear = Some((rows[row].clone(), 100, len));
                            ed.selected = Some(ed.notes.len() - 1);
                            commit_notes = true;
                        }
                    }
                }
            }
            if resp.secondary_clicked() {
                if let Some(i) = resp.interact_pointer_pos().and_then(|pos| hit(pos, &ed.notes)) {
                    said = Some(format!("Took out {}", note_words(&ed.notes[i], sec)));
                    ed.notes.remove(i);
                    ed.selected = None;
                    commit_notes = true;
                }
            }
            if let Some(i) = ed.selected {
                if ui.input(|inp| inp.key_pressed(egui::Key::Delete) || inp.key_pressed(egui::Key::Backspace)) && !super::typing_now(ui.ctx()) && i < ed.notes.len() {
                    said = Some(format!("Took out {}", note_words(&ed.notes[i], sec)));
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
            let vresp = ui.interact(vel.intersect(lanes), ui.id().with("editor-vel"), Sense::click_and_drag());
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
                        said = Some(format!("{} plays {}% as hard as it can now", note_words(n, sec), (n.vel as u32 * 100 + 63) / 127));
                    }
                    ed.drag = None;
                    commit_notes = true;
                }
            }

            // Recordings: blocks to slide along.
            if !ed.audio.is_empty() {
                pk.text(pos2(outer.left() + 4.0, audio_r.center().y), egui::Align2::LEFT_CENTER, "Recordings", egui::FontId::proportional(10.0), v.weak_text_color());
                let n_audio = ed.audio.len().max(1) as f32;
                let mut rects = vec![];
                for (i, a) in ed.audio.iter().enumerate() {
                    let len = super::tracks::audio_ticks(a, sec, None).max(TPQ / 4);
                    let h = audio_r.height() / n_audio;
                    let r = Rect::from_min_max(pos2(x_of(a.at), audio_r.top() + i as f32 * h), pos2(x_of(a.at + len), audio_r.top() + (i + 1) as f32 * h - 1.0));
                    p.rect_filled(r, 2.0, crate::widgets::dim(colour, 0.4));
                    p.rect_stroke(r, 2.0, Stroke::new(1.0, colour), egui::StrokeKind::Inside);
                    let name = std::path::Path::new(&a.file).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    p.with_clip_rect(r).text(r.left_center() + vec2(3.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(9.5), v.text_color());
                    rects.push(r);
                }
                let aresp = ui.interact(audio_r.intersect(lanes), ui.id().with("editor-audio"), Sense::click_and_drag());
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
                pk.text(pos2(outer.left() + 4.0, lane.top() + 2.0), egui::Align2::LEFT_TOP, param_words(&cv.param), egui::FontId::proportional(9.5), v.text_color());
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
                    let seen = lane.intersect(lanes);
                    line = (0..=(seen.width() / 2.0) as usize)
                        .filter_map(|k| {
                            let x = seen.left() + k as f32 * 2.0;
                            cv.value_at((x - grid.left()) as f64 / px_tick as f64).map(|val| pos2(x, y_of(val)))
                        })
                        .collect();
                }
                p.add(egui::Shape::line(line, Stroke::new(1.5, BRAND)));
                for pt in &cv.points {
                    p.circle_filled(pos2(x_of(pt.at), y_of(pt.value)), 4.0, Color32::WHITE);
                }
                let cresp = ui.interact(lane.intersect(lanes), ui.id().with(("editor-curve", ci)), Sense::click_and_drag()).on_hover_text("Drag a dot to move it, double-click to add one, right-click a dot to remove it, right-click elsewhere to make it wobble in time.");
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

            // Under the setting lanes: a thin lane where a new one starts. Hover shows a "+"; a click (or a
            // drag) offers the settings that can move.
            let add = Rect::from_min_size(pos2(lanes_l, audio_r.bottom() + 4.0 + curves_h), vec2(lanes.width(), ADD_H - 2.0));
            let aresp = ui.interact(add, ui.id().with("editor-add-move"), Sense::click_and_drag()).on_hover_text("Make a setting (how loud, left-right, an effect) rise and fall through the part.");
            let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&aresp));
            if aresp.hovered() || open {
                p.rect_filled(add, 2.0, v.faint_bg_color);
                p.text(pos2(add.left() + 6.0, add.center().y), egui::Align2::LEFT_CENTER, "+  make a setting move", egui::FontId::proportional(10.0), v.text_color());
            } else {
                p.text(pos2(add.left() + 6.0, add.center().y), egui::Align2::LEFT_CENTER, "+", egui::FontId::proportional(11.0), v.weak_text_color());
            }
            pk.text(pos2(kx + 4.0, add.center().y), egui::Align2::LEFT_CENTER, "Moves", egui::FontId::proportional(10.0), v.weak_text_color());
            if aresp.drag_started() {
                egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&aresp));
            }
            egui::Popup::menu(&aresp).show(|ui| {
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
        }
        ed.left_t = ed.left_t.max(0.0);
        let kept = ViewKept { px_beat: ed.px_beat, left_t: ed.left_t, row_h: ed.row_h, scroll_y: ed.scroll_y };
        ui.data_mut(|d| d.insert_temp(kid, kept));
        // Below the grid: the recordings' settings and adding a moving setting.
        for i in 0..ed.audio.len() {
            if audio_strip(ui, &mut ed.audio[i]) {
                commit_audio = Some(i);
            }
        }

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
                    self.track_call("remove_clip", json!({ "track": track, "section": section, "clip": ed.clip }), format!("{name} plays nothing in {part} now."), format!("the notes of {name} in {part}"));
                }
            } else {
                let mut notes = ed.notes.clone();
                notes.sort_by(|a, b| a.at.cmp(&b.at).then(a.key.cmp(&b.key)));
                self.track_call("set_clip", notes_args(&track, &section, &ed.clip, &notes), said.as_ref().map(|s| format!("{s} ({name}, {part}).")).unwrap_or_else(|| format!("Changed the notes of {name} in {part}.")), if said.is_some() { format!("a note of {name} in {part}") } else { format!("the notes of {name} in {part}") });
            }
        }
        if let Some(i) = commit_audio {
            if let Some(a) = ed.audio.get(i) {
                self.track_call("set_clip", audio_args(&track, &section, a), format!("Changed the recording of {name} in {part}."), format!("the recording of {name} in {part}"));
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
/// A note in words: "C4 at 2.1" (bar 2, beat 1 of the part), or a drum's name.
fn note_words(n: &Note, sec: &SecInfo) -> String {
    let bar = sec.bar_ticks().max(1);
    let at = n.at.max(0);
    let beat = at % bar;
    // "beat 4 of bar 1", "beat 2 and a half of bar 3": the bar.beat numbers mean nothing to a guitarist.
    // Off the sixteenths it is "just after" or "just before" the nearest beat.
    let beats = (bar / TPQ).max(1);
    let (b, part) = (beat / TPQ + 1, beat % TPQ);
    let pos = match part * 4 {
        0 => format!("at beat {b} of bar {}", at / bar + 1),
        x if x == TPQ => format!("at beat {b} and a quarter of bar {}", at / bar + 1),
        x if x == 2 * TPQ => format!("at beat {b} and a half of bar {}", at / bar + 1),
        x if x == 3 * TPQ => format!("at beat {b} and three quarters of bar {}", at / bar + 1),
        _ if part * 2 < TPQ => format!("just after beat {b} of bar {}", at / bar + 1),
        _ if b < beats => format!("just before beat {} of bar {}", b + 1, at / bar + 1),
        _ => format!("just before bar {}", at / bar + 2),
    };
    let what = match &n.key {
        Key::Pitch(k) => song::theory::key_name(*k),
        Key::Row(r) => r.clone(),
    };
    format!("{what} {pos}")
}

/// A note's length in beats: "1 beat", "2 beats", "1/2 beat", "3/4 beat".
fn len_words(len: i64) -> String {
    let len = len.max(1);
    // The note values a musician names, shortest first.
    let named: [(i64, &str); 14] = [
        (TPQ / 8, "a thirty-second note"),
        (TPQ / 6, "a triplet sixteenth"),
        (TPQ / 4, "a sixteenth note"),
        (TPQ / 3, "a triplet eighth"),
        (3 * TPQ / 8, "a dotted sixteenth"),
        (TPQ / 2, "an eighth note"),
        (2 * TPQ / 3, "a triplet quarter"),
        (3 * TPQ / 4, "a dotted eighth"),
        (TPQ, "a quarter note (one beat)"),
        (3 * TPQ / 2, "a dotted quarter"),
        (2 * TPQ, "a half note (two beats)"),
        (3 * TPQ, "a dotted half (three beats)"),
        (4 * TPQ, "a whole note (four beats)"),
        (6 * TPQ, "six beats"),
    ];
    if let Some((_, w)) = named.iter().find(|(t, _)| *t == len) {
        return w.to_string();
    }
    if len % TPQ == 0 {
        return format!("{} beats", len / TPQ);
    }
    if len > 4 * TPQ {
        return format!("a bit {} than {} beats", if len % TPQ * 2 < TPQ { "more" } else { "less" }, if len % TPQ * 2 < TPQ { len / TPQ } else { len / TPQ + 1 });
    }
    // Not one of them: near which, and which side.
    let (t, w) = named.iter().min_by_key(|(t, _)| (t - len).abs()).copied().unwrap_or((TPQ, "a beat"));
    let w = w.split(" (").next().unwrap_or(w);
    format!("a bit {} than {w}", if len < t { "less" } else { "more" })
}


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
    fn lengths_and_places_in_words() {
        assert_eq!(len_words(TPQ / 4), "a sixteenth note");
        assert_eq!(len_words(3 * TPQ / 4), "a dotted eighth");
        assert_eq!(len_words(TPQ / 3), "a triplet eighth");
        assert_eq!(len_words(TPQ), "a quarter note (one beat)");
        assert_eq!(len_words(19 * TPQ / 24), "a bit more than a dotted eighth");
        assert_eq!(len_words(5 * TPQ), "5 beats");
        let sec = SecInfo { bars: 4, bar_q: 4.0, tempo: 120.0 };
        let at = |t: i64| note_words(&Note { at: t, len: TPQ, key: Key::Row("hat".into()), vel: 100, glide: 0 }, &sec);
        assert_eq!(at(0), "hat at beat 1 of bar 1");
        assert_eq!(at(TPQ / 2), "hat at beat 1 and a half of bar 1");
        assert_eq!(at(TPQ / 12), "hat just after beat 1 of bar 1");
        assert_eq!(at(4 * TPQ - TPQ / 12), "hat just before bar 2");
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
