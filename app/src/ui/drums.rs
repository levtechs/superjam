//! The Drums panel: the drummer of the idea or song section that is looping,
//! as a grid to click or tap hits into, a search for a real drummer's groove,
//! one-click changes and three feel sliders. Every change goes through
//! `set_drums` as the human, so the agent sees it and Undo takes it back.

use super::St;
use crate::builder::View;
use crate::widgets::{BAD, BRAND, dim, target_colour};
use band::hand::{Change, Level, ROWS, row_of, step_of};
use band::{DrumHit, Pattern};
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, Ui, vec2};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Wait this long after the last click before sending, so a run of clicks is one change.
const SETTLE: Duration = Duration::from_millis(450);
/// A tap is heard and felt a little after the sound it answers: take this much off.
pub const TAP_LATE_S: f64 = 0.02;

/// The drums of the looping section, worked out in the background thread.
#[derive(Clone)]
pub struct DrumsView {
    pub section: String,
    /// The song version it was made from.
    pub rev: u64,
    pub bars: u32,
    /// Beats in a bar as counted (the meter's top number) and quarter beats per bar.
    pub meter: (u8, u8),
    pub quarters_per_bar: f64,
    /// Grid steps per quarter beat.
    pub grid: u32,
    /// What the loop plays.
    pub played: Pattern,
    /// The same without the fills and the loudness of "How hard", as a written beat would hold it.
    pub base: Pattern,
    pub part: song::model::DrumPart,
    pub style: String,
    pub seed: u64,
    /// In plain words, whose groove this is: "a real drummer's rock groove (recorded at 100 bpm)",
    /// empty for the person's own version.
    pub about: String,
    /// The section's tempo: what the drummer plays at.
    pub tempo: f64,
    pub problem: Option<String>,
}

impl DrumsView {
    pub fn steps(&self) -> i64 {
        (self.quarters_per_bar * self.bars as f64 * self.grid as f64).round() as i64
    }
    pub fn steps_per_bar(&self) -> i64 {
        (self.quarters_per_bar * self.grid as f64).round() as i64
    }
    /// The loudest hit of every (row, step) of what the loop plays.
    pub fn cells(&self) -> BTreeMap<(usize, i64), DrumHit> {
        let total = self.steps();
        let mut out: BTreeMap<(usize, i64), DrumHit> = BTreeMap::new();
        for h in &self.played.hits {
            let Some(r) = row_of(h.key) else { continue };
            let s = step_of(h.beat, self.grid, total);
            let e = out.entry((r, s)).or_insert(*h);
            if h.vel > e.vel {
                *e = *h;
            }
        }
        out
    }
}

/// Works out the drums of `section` of `song`, as the loop plays them.
pub fn view_for(song: Option<&song::Song>, section: Option<&str>) -> Option<Arc<DrumsView>> {
    let song = song?;
    let sec = song.section(section?)?;
    let part = sec.drums.clone()?;
    let seed = song::perform::seed_for(song.seed, 1, "drums");
    // Shown as the part plays in the song when another part follows it, so a crash at the start
    // and a fill at the end that the person switched on can be seen on the grid.
    let looped = part.clone();
    let qpb = sec.quarters_per_bar();
    let empty = Pattern::new(sec.tempo, (sec.meter[0], sec.meter[1]), sec.bars);
    let (played, problem) = match song::perform::section_drums(song, sec, &looped, 1, true, true, seed) {
        Ok((p, _)) => (p, None),
        Err(e) => (empty.clone(), Some(format!("{e:#}"))),
    };
    // Gain 1 for the hits: 0.72 + 0.47 * x = 1.
    let mut plain = looped.clone();
    plain.intensity = 0.28 / 0.47;
    plain.fill = "none".into();
    let base = song::perform::section_drums(song, sec, &plain, 1, false, false, seed).map(|r| r.0).unwrap_or(empty);
    // From the hits alone, so the grid stays the same when a recorded groove
    // becomes the person's own version (whose written grid can be finer).
    let grid = band::pattern::best_grid(&base.hits);
    Some(Arc::new(DrumsView {
        section: sec.id.clone(),
        rev: song.rev,
        bars: sec.bars,
        meter: (sec.meter[0], sec.meter[1]),
        quarters_per_bar: qpb,
        grid,
        about: about(&part),
        tempo: sec.tempo,
        played,
        base,
        part,
        style: song.style.clone(),
        seed,
        problem,
    }))
}

fn about(part: &song::model::DrumPart) -> String {
    let Some(id) = &part.groove else { return String::new() };
    match song::perform::index().ok().and_then(|ix| ix.find(id)) {
        Some(fi) => groove_words(&fi.entry.full_style, fi.bpm),
        None => "a real drummer's groove".into(),
    }
}

/// "a real drummer's blues, shuffle groove (recorded at 72 bpm)".
fn groove_words(style: &str, bpm: f64) -> String {
    let style = style.replace('/', ", ").replace(['-', '_'], " ");
    let style = if style.trim().is_empty() { String::new() } else { format!("{} ", style.trim()) };
    format!("a real drummer's {style}groove (recorded at {bpm:.0} bpm)")
}

/// The header sentence, worded the same way whatever the drums are.
pub fn header(dv: &DrumsView, origin: Option<&str>) -> String {
    let what = match (dv.part.groove.is_some(), origin) {
        (true, _) => dv.about.clone(),
        (false, Some(o)) if !o.is_empty() => format!("your own version of {o}"),
        (false, _) => "your own version of a real drummer's groove".into(),
    };
    format!("Drummer: {what}, playing at {:.0} bpm.", dv.tempo)
}

/// One found groove.
#[derive(Clone, Debug)]
pub struct Found {
    pub id: String,
    pub style: String,
    pub bpm: f64,
    pub why: String,
}

fn about_found(f: &Found) -> String {
    groove_words(&f.style, f.bpm)
}

/// What the panel remembers between frames.
#[derive(Default)]
pub struct DrumsSt {
    /// "Drums only" is on: the loop and solo that were in place before, to put back.
    pub solo_prev: Option<(Option<String>, Option<String>)>,
    /// Clicked or tapped, not sent yet.
    pub pending: Vec<Change>,
    last_click: Option<Instant>,
    /// Sent, shown until the song moves past `sent_rev`.
    sent: Vec<Change>,
    sent_rev: Option<u64>,
    sent_at: Option<Instant>,
    /// The beat with the clicks in, worked out off the window's thread, and what to say.
    worked: Arc<Mutex<Option<(Value, String)>>>,
    working: bool,
    /// Per section, the words about the recorded groove it last played.
    origin: std::collections::HashMap<String, String>,
    pub search: String,
    pub found: Arc<Mutex<Option<Result<Vec<Found>, String>>>>,
    pub searching: bool,
    pub results: Vec<Found>,
    pub tap: bool,
    /// The grid as last drawn: its rect, the label column width and the row height.
    pub grid_rect: Option<Rect>,
    pub label_w: f32,
    /// Slider values being moved, before they are sent.
    sliders: Option<(f32, f32, f32)>,
    /// The frame the panel was last drawn in.
    drawn: u64,
    /// Taps since tapping started, and whether the loop has played while tapping.
    pub tapped: usize,
    tap_heard: bool,
    /// The steps the grid shows: from, and how many (a page of bars when all would be too small).
    pub view_from: i64,
    pub view_len: i64,
    /// The page the person picked, and when (while playing, the grid follows the playhead otherwise).
    page: usize,
    page_set: Option<Instant>,
}

impl DrumsSt {
    /// Where the cell (row, step) was drawn, for tests.
    pub fn cell_center(&self, v: &DrumsView, row: usize, step: i64) -> Option<Pos2> {
        let r = self.grid_rect?;
        let (cells, rows) = cell_rects(r, self.label_w, v.steps());
        let len = if self.view_len > 0 { self.view_len } else { v.steps() };
        let local = step - self.view_from;
        if !(0..len).contains(&local) {
            return None;
        }
        Some(Pos2::new(cells.left() + (local as f32 + 0.5) * cells.width() / len as f32, rows.top() + (row as f32 + 0.5) * rows.height() / ROWS.len() as f32))
    }

    /// Clicks and taps on top of what the view shows, until the song has them.
    /// Every click and tap is in the song.
    pub fn saved(&self) -> bool {
        self.pending.is_empty() && self.sent.is_empty()
    }

    pub fn overlay(&self) -> impl Iterator<Item = &Change> {
        self.sent.iter().chain(self.pending.iter())
    }
}

/// The ruler height above the rows.
const RULER: f32 = 14.0;

/// (cells area, rows area) of a grid rect.
fn cell_rects(r: Rect, label_w: f32, _steps: i64) -> (Rect, Rect) {
    let cells = Rect::from_min_max(Pos2::new(r.left() + label_w, r.top() + RULER), r.max);
    (cells, cells)
}

fn level_colour(row: usize, level: Level) -> Color32 {
    let base = match row {
        0 | 1 => target_colour("overheads"),
        2 => target_colour("hats"),
        3 => target_colour("toms"),
        4 => target_colour("snare"),
        _ => target_colour("kick"),
    };
    // Kick, snare and toms are darker colours than the cymbals: lift them toward white
    // so a kick reads as well as a hi-hat.
    let lift = if row >= 3 { 0.3 } else { 0.1 };
    let base = base.lerp_to_gamma(Color32::WHITE, lift);
    match level {
        Level::Soft => dim(base, 0.7),
        Level::Normal => base,
        Level::Loud => Color32::from_rgb(255, 240, 210),
    }
}

impl St {
    pub(super) fn drums_panel(&mut self, ui: &mut Ui) {
        let Some(view) = self.view.clone() else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("Loading...").weak());
            });
            return;
        };
        let Some(dv) = view.drums.clone() else {
            ui.centered_and_justified(|ui| {
                let text = if view.section.is_some() {
                    "This part has no drummer yet. Ask your agent for one, or keep a phrase in Jam and pick a drummer on its card."
                } else if view.song.is_some() {
                    "No part of this song has drums yet. Ask your agent for a drummer, or pick one on an idea's card in Jam."
                } else {
                    "Keep a phrase in Jam and its drummer shows here."
                };
                ui.label(RichText::new(text).weak());
            });
            return;
        };
        self.drums.drawn = ui.ctx().cumulative_frame_nr();
        self.drums_settle(&dv);
        if self.drums.tap && !self.playing && self.drums.tap_heard {
            // The loop was stopped: tapping is over.
            self.drums_tap_end(&dv);
        }
        self.drums_tap(ui, &view, &dv);
        let name = self.section_name(&view, &dv.section);
        // Remember which recorded groove a written beat grew from, to say so.
        if dv.part.groove.is_some() {
            self.drums.origin.insert(dv.section.clone(), dv.about.clone());
        }
        let about = header(&dv, self.drums.origin.get(&dv.section).map(|s| s.as_str()));
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Drums of {name}")).strong());
            ui.label(RichText::new(about).weak()).on_hover_text("Hits the drummer recorded keep their exact timing and loudness. Hits you add are played the way that drummer would.");
        });
        if let Some(p) = &dv.problem {
            ui.colored_label(crate::widgets::BAD, p);
        }
        ui.horizontal(|ui| {
            let mut tap = self.drums.tap;
            let label = if tap { RichText::new("Tapping... click or press Enter when done").strong().color(Color32::WHITE) } else { RichText::new("Tap a beat") };
            let b = egui::Button::new(label).selected(tap).fill(if tap { BAD } else { ui.visuals().widgets.inactive.weak_bg_fill });
            if ui.add(b).on_hover_text("Plays the loop; tap keys in time: each tap lands on the nearest step and is heard the next time round. Taps add hits, they never take any out.").clicked() {
                tap = !tap;
            }
            if tap && !self.drums.tap {
                self.drums.tap = true;
                self.drums.tapped = 0;
                self.drums.tap_heard = false;
                // Taps land on this part's grid, so loop it.
                if view.section.as_deref() != Some(dv.section.as_str()) {
                    self.select(Some(dv.section.clone()));
                }
                if !self.playing {
                    self.toggle_play();
                }
            } else if !tap && self.drums.tap {
                self.drums_tap_end(&dv);
            }
            let only = self.drums.solo_prev.is_some() && view.solo.as_deref() == Some("drums");
            if !only && self.drums.solo_prev.is_some() {
                // Solo was changed elsewhere: "Drums only" is over.
                self.drums.solo_prev = None;
            }
            let b = egui::Button::new(if only { "Hear the band again" } else { "Play drums only" }).selected(only);
            if ui.add(b).on_hover_text("Loops this part and plays only its drums, so you can hear the beat on its own. Click again to hear the whole band.").clicked() {
                if only {
                    let (lp, solo) = self.drums.solo_prev.take().unwrap_or((None, None));
                    self.set_solo(solo.as_deref().unwrap_or(""));
                    if lp != view.section {
                        self.select(lp);
                    }
                    self.say("The whole band plays again.", false);
                } else {
                    self.drums.solo_prev = Some((view.section.clone(), view.solo.clone()));
                    if view.section.as_deref() != Some(dv.section.as_str()) {
                        self.select(Some(dv.section.clone()));
                    }
                    self.set_solo("drums");
                    if !self.playing {
                        self.toggle_play();
                    }
                    let name = self.section_name(&view, &dv.section);
                    self.say(&format!("Only the drums of {name} play, looping. Click \"Hear the band again\" for everyone."), false);
                }
            }
            for (k, what) in [("F", "kick"), ("J", "snare"), ("H", "hi-hat")] {
                let key = RichText::new(format!(" {k} ")).monospace().strong();
                ui.label(if self.drums.tap { key.background_color(dim(BRAND, 0.6)).color(Color32::WHITE) } else { key.weak() });
                ui.label(if self.drums.tap { RichText::new(what) } else { RichText::new(what).weak() });
            }
            if self.drums.tap && self.drums.tapped > 0 {
                ui.label(RichText::new(format!("{} tapped", self.drums.tapped)).weak());
            }
            ui.separator();
            ui.label(RichText::new("Click a step: hit, loud, soft, off. Right-click: off.").weak().small());
        });
        ui.add_space(2.0);
        // The grid gets the room: bigger steps are easier to hit. The changes go in one narrow column beside it.
        let side = 330.0_f32.min(ui.available_width() * 0.34);
        let h = ui.available_height().clamp(120.0, 600.0);
        let down = egui::Layout::top_down(egui::Align::Min);
        ui.horizontal_top(|ui| {
            let gw = (ui.available_width() - side - 12.0).max(200.0);
            ui.allocate_ui_with_layout(vec2(gw, h), down, |ui| {
                ui.set_width(gw);
                self.drums_grid(ui, &view, &dv)
            });
            ui.allocate_ui_with_layout(vec2(side, h), down, |ui| {
                ui.set_width(side);
                egui::ScrollArea::vertical().id_salt("drums side").max_height(h).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).show(ui, |ui| {
                    ui.set_width(side - 14.0);
                    self.drums_side(ui, &dv)
                });
            });
        });
        if !self.drums.pending.is_empty() || self.drums.searching || self.drums.working {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }
    }

    /// After every frame: sends clicks that have settled even when the tab is
    /// not shown, and ends tapping when the tab was left.
    pub(crate) fn drums_after_frame(&mut self, ctx: &egui::Context) {
        let Some(dv) = self.view.as_ref().and_then(|v| v.drums.clone()) else {
            self.drums.tap = false;
            return;
        };
        if self.drums.drawn != ctx.cumulative_frame_nr() && self.drums.tap {
            self.drums_tap_end(&dv);
        }
        self.drums_settle(&dv);
        if !self.drums.pending.is_empty() || self.drums.working {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }

    /// Stops tapping: what was tapped is sent at once.
    fn drums_tap_end(&mut self, dv: &DrumsView) {
        self.drums.tap = false;
        if self.drums.pending.is_empty() && self.drums.tapped == 0 {
            let say = self.drums_say(&dv.section, "tapping stopped, nothing tapped");
            self.say(say, false);
        } else {
            self.drums.last_click = Some(Instant::now() - SETTLE);
        }
        self.drums.tapped = 0;
    }

    fn section_name(&self, view: &View, id: &str) -> String {
        let _ = view;
        crate::builder::part_title(id)
    }

    /// Sends the clicks once they have settled; forgets what was sent once the song has it.
    fn drums_settle(&mut self, dv: &Arc<DrumsView>) {
        // Our change is in once the song has moved on and nothing of ours is under way
        // (or, if it failed, after a while with nothing under way).
        let worked = self.drums.worked.lock().unwrap().take();
        if let Some((args, say)) = worked {
            self.drums.working = false;
            self.drums.sent_at = Some(Instant::now());
            let sec = args["section"].as_str().map(str::to_string);
            self.call_undo("set_drums", args, say, sec);
        }
        if let Some(r) = self.drums.sent_rev {
            let stale = self.drums.sent_at.map(|t| t.elapsed() > Duration::from_secs(4)).unwrap_or(true);
            if self.busy == 0 && !self.drums.working && (dv.rev != r || stale) {
                self.drums.sent.clear();
                self.drums.sent_rev = None;
            }
        }
        // A run of taps is one change, sent when tapping ends.
        let due = !self.drums.tap && self.drums.last_click.map(|t| t.elapsed() >= SETTLE).unwrap_or(false);
        if !self.drums.pending.is_empty() && due && self.drums.sent.is_empty() && self.busy == 0 {
            let changes = std::mem::take(&mut self.drums.pending);
            self.drums.sent = changes.clone();
            self.drums.sent_rev = Some(dv.rev);
            self.drums.sent_at = Some(Instant::now());
            self.send_hand(dv.clone(), changes);
        }
    }

    /// One change to the drummer, said in plain words, that Undo takes back.
    fn drums_change(&mut self, args: Value, say: impl Into<String>) {
        let sec = args["section"].as_str().unwrap_or("").to_string();
        let say = self.drums_say(&sec, &say.into());
        self.call_undo("set_drums", args, say, Some(sec));
    }

    /// "Idea A: drummer is now simpler".
    fn drums_say(&self, section: &str, what: &str) -> String {
        let name = self.view.as_ref().map(|v| St::section_title(v, section)).unwrap_or_else(|| section.to_string());
        let mut c = name.chars();
        let name = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        let what = what.trim_end();
        let stop = if what.ends_with(['.', '!', '?']) { "" } else { "." };
        format!("{name}: {what}{stop}")
    }

    /// Works out the new beat off the window's thread and sends it.
    fn send_hand(&mut self, dv: Arc<DrumsView>, changes: Vec<Change>) {
        self.drums.working = true;
        let out = self.drums.worked.clone();
        let say = self.drums_say(&dv.section, &say_changes(&changes, &dv.cells()));
        std::thread::spawn(move || {
            let p = band::hand::apply(&dv.base, dv.grid, &changes, &dv.style, dv.seed ^ changes.len() as u64);
            let tab = band::tab::to_tab(&p, true);
            *out.lock().unwrap() = Some((json!({"section": dv.section, "tab": tab, "edits": []}), say));
        });
    }

    /// How far through the grid the playhead is (0 to 1), `late_s` seconds ago, or None when the
    /// playhead is not in this part. The grid shows `dv.bars` bars at the part's tempo, wherever the
    /// part sits in the song, so the line moves one bar per bar of music.
    fn drum_frac(&self, view: &View, dv: &DrumsView, late_s: f64) -> Option<f64> {
        let rate = view.rate.max(1) as f64;
        let t = self.playhead() as f64 / rate - late_s;
        let bar_s = dv.quarters_per_bar * 60.0 / dv.tempo.max(1.0);
        let grid_s = bar_s * dv.bars.max(1) as f64;
        if let Some(song) = view.song.as_ref().filter(|_| view.whole) {
            let s = song.sections.iter().find(|s| s.id == dv.section && t >= s.start_s - 1e-6 && t < s.start_s + s.dur_s)?;
            return Some(((t - s.start_s).max(0.0) % grid_s) / grid_s);
        }
        if view.frames == 0 {
            return None;
        }
        let loop_s = view.frames as f64 / rate;
        Some((t.rem_euclid(loop_s) % grid_s) / grid_s)
    }

    /// The step a tap right now would land on (for tests), or None when the playhead is not in the part.
    pub fn drums_tap_step(&self) -> Option<i64> {
        let view = self.view.as_ref()?;
        let dv = view.drums.as_ref()?;
        let frac = self.drum_frac(view, dv, TAP_LATE_S)?;
        Some(((frac * dv.steps() as f64).round() as i64).rem_euclid(dv.steps().max(1)))
    }

    fn drums_tap(&mut self, ui: &mut Ui, view: &View, dv: &DrumsView) {
        if !self.drums.tap || super::typing_now(ui.ctx()) || view.frames == 0 {
            return;
        }
        self.drums.tap_heard |= self.playing;
        // Taken, so a focused button does not also see the key.
        let done = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) | i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if done {
            self.drums_tap_end(dv);
            return;
        }
        for (key, row) in [(egui::Key::F, 5usize), (egui::Key::J, 4), (egui::Key::H, 2)] {
            if !ui.input(|i| i.key_pressed(key)) || !self.playing {
                continue;
            }
            let Some(frac) = self.drum_frac(view, dv, TAP_LATE_S) else {
                continue;
            };
            let step = ((frac * dv.steps() as f64).round() as i64).rem_euclid(dv.steps().max(1));
            if self.drums_cell(dv, row, step).is_none() {
                self.drums.tapped += 1;
            }
            self.drums_click(dv, row, step, Some(Level::Normal), true);
        }
    }

    /// A change to one cell. With `only_add`, a cell that already has a hit stays as it is.
    fn drums_click(&mut self, dv: &DrumsView, row: usize, step: i64, level: Option<Level>, only_add: bool) {
        if only_add && self.drums_cell(dv, row, step).is_some() {
            return;
        }
        self.drums.pending.push(Change { row, key: ROWS[row].1, step, level });
        self.drums.last_click = Some(Instant::now());
    }

    /// The level shown in a cell, with the clicks not yet in the song.
    fn drums_cell(&self, dv: &DrumsView, row: usize, step: i64) -> Option<(Level, u8)> {
        let mut cell = dv.cells().get(&(row, step)).map(|h| (Level::of(h.vel), h.key));
        for c in self.drums.overlay() {
            if c.row == row && c.step == step {
                cell = c.level.map(|l| (l, cell.map(|x| x.1).unwrap_or(c.key)));
            }
        }
        cell
    }

    /// Plays one hit of the band's kit at once.
    fn hear_band_drum(&self, ctx: &egui::Context, key: u8, vel: u8) {
        let kit = song::tracks::Track { sound: "kit:naked-drums".into(), ..Default::default() };
        super::editor::audition::hear(ctx, &kit, None, song::tracks::Key::Pitch(key), vel, 0.6, self.remote.rate);
    }

    fn drums_grid(&mut self, ui: &mut Ui, view: &View, dv: &DrumsView) {
        let label_w = 92.0;
        let all = dv.steps();
        let spb = dv.steps_per_bar().max(1);
        let bars = (all / spb).max(1);
        // How many bars fit with steps big enough to click (13 points), in whole halves of the part.
        let room = (ui.available_width() - label_w).max(100.0);
        let mut per_page = bars;
        while per_page > 1 && room / ((per_page * spb) as f32) < 13.0 {
            per_page = (per_page + 1) / 2;
        }
        let pages = ((bars + per_page - 1) / per_page) as usize;
        if pages > 1 {
            // While playing, follow the playhead unless a page was picked in the last 8 seconds.
            let picked = self.drums.page_set.is_some_and(|t| t.elapsed().as_secs_f32() < 8.0);
            if self.playing && !picked {
                if let Some(f) = self.drum_frac(view, dv, 0.0) {
                    self.drums.page = (((f * all as f64) as i64 / (per_page * spb)) as usize).min(pages - 1);
                }
            }
            self.drums.page = self.drums.page.min(pages - 1);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Showing").weak().small());
                for p in 0..pages {
                    let a = p as i64 * per_page + 1;
                    let b = ((p as i64 + 1) * per_page).min(bars);
                    let label = if a == b { format!("bar {a}") } else { format!("bars {a}-{b}") };
                    if ui.selectable_label(self.drums.page == p, label).clicked() {
                        self.drums.page = p;
                        self.drums.page_set = Some(Instant::now());
                    }
                }
                ui.label(RichText::new("(a wider panel shows every bar at once; while playing, this follows the playhead)").weak().small());
            });
        } else {
            self.drums.page = 0;
        }
        self.drums.view_from = self.drums.page as i64 * per_page * spb;
        self.drums.view_len = (per_page * spb).min(all - self.drums.view_from).max(1);
        let s0 = self.drums.view_from;
        let avail = ui.available_size();
        let row_h = ((avail.y - RULER - 24.0) / ROWS.len() as f32).clamp(16.0, 50.0);
        let size = vec2(avail.x.max(200.0), RULER + row_h * ROWS.len() as f32);
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        self.drums.grid_rect = Some(rect);
        self.drums.label_w = label_w;
        let total = dv.steps();
        let vis = self.drums.view_len;
        let (cells, _) = cell_rects(rect, label_w, total);
        let cw = cells.width() / vis.max(1) as f32;
        let painter = ui.painter_at(rect);
        let v = ui.visuals();
        painter.rect_filled(cells, 3.0, v.extreme_bg_color);
        let weak = v.weak_text_color();
        let text_col = v.text_color();
        // Beats and bars.
        let per_beat = (dv.grid as f64 * dv.quarters_per_bar / dv.meter.0 as f64).round().max(1.0) as i64;
        for s in s0..s0 + vis {
            let x = cells.left() + (s - s0) as f32 * cw;
            if s % spb == 0 {
                painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, cells.bottom())], Stroke::new(1.5, dim(text_col, 0.5)));
                painter.text(Pos2::new(x + 3.0, rect.top()), Align2::LEFT_TOP, format!("{}", s / spb + 1), FontId::proportional(11.0), text_col);
            } else if s % per_beat == 0 {
                painter.line_segment([Pos2::new(x, cells.top()), Pos2::new(x, cells.bottom())], Stroke::new(1.0, dim(text_col, 0.22)));
                if cw * per_beat as f32 > 22.0 {
                    painter.text(Pos2::new(x + 2.0, rect.top() + 1.0), Align2::LEFT_TOP, format!("{}", (s % spb) / per_beat + 1), FontId::proportional(9.5), weak);
                }
            }
        }
        // Rows.
        let mut clear: Option<usize> = None;
        for (r, (name, _)) in ROWS.iter().enumerate() {
            let y0 = cells.top() + r as f32 * row_h;
            let lr = Rect::from_min_size(Pos2::new(rect.left(), y0), vec2(label_w - 4.0, row_h));
            if r % 2 == 1 {
                painter.rect_filled(Rect::from_min_size(Pos2::new(cells.left(), y0), vec2(cells.width(), row_h)), 0.0, Color32::from_white_alpha(5));
            }
            painter.text(Pos2::new(lr.left() + 4.0, lr.center().y), Align2::LEFT_CENTER, *name, FontId::proportional(13.0), text_col);
            // A click on the drum's name plays it.
            if ui.interact(lr, ui.id().with(("hear row", r)), egui::Sense::click()).clicked() {
                self.hear_band_drum(ui.ctx(), ROWS[r].1, 100);
            }
            let xr = Rect::from_center_size(Pos2::new(lr.right() - 10.0, lr.center().y), vec2(16.0, 16.0));
            let xresp = ui.interact(xr, ui.id().with(("clear row", r)), egui::Sense::click()).on_hover_text(format!("Clear this drum: takes every {} hit out", name.to_lowercase()));
            let xc = if xresp.hovered() { crate::widgets::BAD } else { weak };
            painter.text(xr.center(), Align2::CENTER_CENTER, "x", FontId::proportional(12.0), xc);
            if xresp.clicked() {
                clear = Some(r);
            }
            painter.line_segment([Pos2::new(cells.left(), y0 + row_h), Pos2::new(cells.right(), y0 + row_h)], Stroke::new(1.0, Color32::from_white_alpha(10)));
            for s in s0..s0 + vis {
                let Some((level, key)) = self.drums_cell(dv, r, s) else { continue };
                let c = Pos2::new(cells.left() + ((s - s0) as f32 + 0.5) * cw, y0 + row_h / 2.0);
                let full = (cw.min(row_h) * 0.5 - 1.0).max(2.0);
                let rad = match level {
                    Level::Soft => (full * 0.55).max(2.5),
                    Level::Normal => full * 0.8,
                    Level::Loud => full,
                };
                let col = level_colour(r, level);
                if key == 46 || key == 49 {
                    // Open hi-hat: a ring.
                    painter.circle_stroke(c, rad.max(3.0), Stroke::new(2.0, col));
                } else if key == 44 {
                    // The hi-hat pedal: a small bar.
                    painter.rect_filled(Rect::from_center_size(c + vec2(0.0, rad * 0.5), vec2(rad * 1.6, 3.0)), 1.0, col);
                } else if matches!(key, 37 | 40) {
                    // Side stick or rim: a diamond.
                    let pts = vec![c + vec2(0.0, -rad), c + vec2(rad, 0.0), c + vec2(0.0, rad), c + vec2(-rad, 0.0)];
                    painter.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
                } else {
                    painter.circle_filled(c, rad, col);
                }
            }
        }
        // The playhead.
        if let Some(f) = self.drum_frac(&view, &dv, 0.0).filter(|_| self.playing || self.playhead() > 0) {
            let at = f * total as f64 - s0 as f64;
            if (0.0..vis as f64).contains(&at) {
                let x = cells.left() + at as f32 * cw;
                painter.line_segment([Pos2::new(x, cells.top()), Pos2::new(x, cells.bottom())], Stroke::new(2.0, Color32::WHITE));
            }
        }
        if let Some(r) = clear {
            let steps: Vec<i64> = (0..total).filter(|s| self.drums_cell(dv, r, *s).is_some()).collect();
            for s in steps {
                self.drums.pending.push(Change { row: r, key: ROWS[r].1, step: s, level: None });
            }
            // Sent at once.
            self.drums.last_click = Some(Instant::now() - SETTLE);
        }
        // Clicks.
        let at = |p: Pos2| -> Option<(usize, i64)> {
            if !cells.contains(p) {
                return None;
            }
            let s = s0 + ((p.x - cells.left()) / cw).floor() as i64;
            let r = ((p.y - cells.top()) / row_h).floor() as usize;
            (r < ROWS.len() && (s0..s0 + vis).contains(&s)).then_some((r, s))
        };
        if let Some((r, s)) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.secondary_clicked()).and_then(at) {
            let next = if resp.secondary_clicked() {
                None
            } else {
                match self.drums_cell(dv, r, s).map(|x| x.0) {
                    None => Some(Level::Normal),
                    Some(Level::Normal) => Some(Level::Loud),
                    Some(Level::Loud) => Some(Level::Soft),
                    Some(Level::Soft) => None,
                }
            };
            if next.is_some() || self.drums_cell(dv, r, s).is_some() {
                self.drums_click(dv, r, s, next, false);
            }
            if let Some(level) = next {
                let key = self.drums_cell(dv, r, s).map(|x| x.1).unwrap_or(ROWS[r].1);
                self.hear_band_drum(ui.ctx(), key, match level {
                    Level::Soft => 50,
                    Level::Normal => 100,
                    Level::Loud => 127,
                });
            }
        }
        if let Some((r, s)) = resp.hover_pos().and_then(at) {
            let x = cells.left() + (s - s0) as f32 * cw;
            let y = cells.top() + r as f32 * row_h;
            painter.rect_stroke(Rect::from_min_size(Pos2::new(x, y), vec2(cw, row_h)), 2.0, Stroke::new(1.0, dim(BRAND, 0.8)), egui::StrokeKind::Inside);
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Big and bright: loud. Small: soft (a quiet ghost note). Diamond: hit on the rim. Ring: open hi-hat. Bar: hi-hat pedal. x after a name: take that drum out.").weak().small());
            if !self.drums.pending.is_empty() || !self.drums.sent.is_empty() {
                ui.label(RichText::new("Saving...").weak().small());
            }
        });
    }

    /// The column right of the grid: a real groove to start from, and the changes, side by side.
    fn drums_side(&mut self, ui: &mut Ui, dv: &Arc<DrumsView>) {
        ui.spacing_mut().item_spacing.y = 3.0;
        let w = ui.available_width();
        if w < 480.0 {
            // Narrow: the changes first (what is used most), then a real groove to start from.
            self.drums_changes(ui, dv);
            ui.separator();
            self.drums_find(ui, dv);
            return;
        }
        let left = (w * 0.42).max(160.0);
        let down = egui::Layout::top_down(egui::Align::Min);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(left, 0.0), down, |ui| {
                ui.set_width(left);
                self.drums_find(ui, dv);
            });
            ui.separator();
            let right = ui.available_width();
            ui.allocate_ui_with_layout(vec2(right, 0.0), down, |ui| {
                ui.set_width(right);
                self.drums_changes(ui, dv);
            });
        });
    }

    fn drums_find(&mut self, ui: &mut Ui, dv: &Arc<DrumsView>) {
        let section = dv.section.clone();
        ui.label(RichText::new("Start from a real groove").strong());
        let mut go = false;
        ui.horizontal(|ui| {
            let field = ui.add(egui::TextEdit::singleline(&mut self.drums.search).hint_text("describe the beat: rock driving, shuffle, bossa ...").desired_width(ui.available_width() - 44.0));
            go = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Find").clicked() {
                go = true;
            }
        });
        if go && !self.drums.search.trim().is_empty() {
            self.find_grooves();
        }
        let found = self.drums.found.lock().unwrap().take();
        if let Some(r) = found {
            self.drums.searching = false;
            match r {
                Ok(f) => self.drums.results = best_first(f, &self.drums.search),
                Err(e) => self.say(e, true),
            }
        }
        if self.drums.searching {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Looking...").weak().small());
            });
        }
        let mut pick = None;
        if !self.drums.results.is_empty() {
            ui.label(RichText::new(format!("Best match first. Any groove plays at this part's {:.0} bpm.", dv.tempo)).weak().small());
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (i, f) in self.drums.results.iter().enumerate() {
                let now = dv.part.groove.as_deref() == Some(f.id.as_str());
                let text = chip_label(&self.drums.results, i);
                let text = if i == 0 { RichText::new(text).strong() } else { RichText::new(text) };
                let hint = format!("{}{}. Recorded at {:.0} bpm; here it plays at {:.0} bpm.", if i == 0 { "Best match. " } else { "" }, f.why, f.bpm, dv.tempo);
                if ui.selectable_label(now, text).on_hover_text(hint).clicked() {
                    pick = Some(f.clone());
                }
            }
        });
        if let Some(f) = pick {
            self.drums.pending.clear();
            let say = format!("now plays {}", about_found(&f));
            self.drums_change(json!({"section": section, "groove": f.id, "words": self.drums.search.trim(), "edits": []}), say);
        }
    }

    fn drums_changes(&mut self, ui: &mut Ui, dv: &Arc<DrumsView>) {
        let section = dv.section.clone();
        let mut edit = None;
        let mut crash = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (label, e, hint) in [
                ("Half time", "half time", "The snare on 3 only: the beat feels half as fast."),
                ("Double time", "double time", "Twice as busy: the snare on every beat."),
                ("Ride instead of hi-hat", "ride", "Moves the hi-hat part to the ride cymbal."),
                ("Simpler", "simpler", "Takes out the small extra notes."),
                ("Busier", "busier", "Adds kick and soft snare notes in the gaps."),
                ("Swing", "swing", "Lilts the eighth notes, long-short."),
                ("Softer", "softer", "Plays everything more gently."),
            ] {
                if ui.button(label).on_hover_text(hint).clicked() {
                    edit = Some(e);
                }
            }
            if lit(ui, dv.part.crash, "Crash at the start").on_hover_text("A crash cymbal on the first beat when this part comes after a different one.").clicked() {
                crash = Some(!dv.part.crash);
            }
        });
        if let Some(e) = edit {
            let mut edits = dv.part.edits.clone();
            edits.push(e.to_string());
            let what = match e {
                "swing" => "the drummer swings now".to_string(),
                "ride" => "the drummer plays the ride instead of the hi-hat now".to_string(),
                "softer" => "the drummer plays more gently now".to_string(),
                e => format!("the drummer plays {e} now"),
            };
            let say = band::edit::apply(&dv.base, e, dv.seed).and_then(|np| edit_words(&dv.base, &np)).map(|w| format!("{what}: {w}")).unwrap_or(what);
            self.drums_change(json!({"section": section, "edits": edits}), say);
        }
        if let Some(c) = crash {
            self.drums_change(json!({"section": section, "crash": c}), if c { "crash at the start" } else { "no crash at the start" });
        }
        if !dv.part.edits.is_empty() {
            ui.label(RichText::new(format!("Changed: {}", dv.part.edits.join(", "))).weak().small());
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label("Fill:").on_hover_text("A drum fill leads into the next, different part of the song. A loop going round does not get the one at the end.");
            let f = dv.part.fill.to_lowercase();
            for (label, val) in [("at the end", "end"), ("every 4 bars", "end+every 4"), ("none", "none")] {
                let on = if val == "end" { f.is_empty() || f == "end" } else { f == val };
                if lit(ui, on, label).clicked() && !on {
                    self.drums_change(json!({"section": section, "fill": val}), format!("fill {label}"));
                }
            }
        });
        // Three sliders, one line each, the words at their two ends.
        let cur = (dv.part.intensity, dv.part.tightness.unwrap_or(0.5), dv.part.feel.unwrap_or(0.0));
        let (mut hard, mut tight, mut lean) = self.drums.sliders.unwrap_or(cur);
        let mut stopped = false;
        let mut moving = false;
        egui::Grid::new("drum feel").num_columns(3).spacing(vec2(6.0, 3.0)).show(ui, |ui| {
            for (val, range, left, right, hint) in [
                (&mut hard, 0.0..=1.0, "Gentle", "Hit hard", "How hard the drummer hits. The middle is as recorded."),
                (&mut tight, 0.0..=1.0, "Loose", "Tight", "How close to the beat every hit lands. Moving it plays the beat again with a model of real drummers."),
                (&mut lean, -1.0..=1.0, "Pushing", "Laid back", "Ahead of the beat (urgent) or behind it (relaxed), the snare most of all."),
            ] {
                ui.label(left).on_hover_text(hint);
                let r = ui.add(egui::Slider::new(val, range).show_value(false)).on_hover_text(hint);
                ui.label(right).on_hover_text(hint);
                ui.end_row();
                stopped |= r.drag_stopped() || (r.changed() && !r.dragged());
                moving |= r.dragged() || r.changed();
            }
        });
        if moving || stopped {
            self.drums.sliders = Some((hard, tight, lean));
        }
        if stopped {
            self.drums.sliders = None;
            let mut args = json!({"section": section});
            if (hard - cur.0).abs() > 1e-4 {
                args["intensity"] = json!(hard);
            }
            let feel_moved = (tight - cur.1).abs() > 1e-4 || (lean - cur.2).abs() > 1e-4;
            if feel_moved {
                args["tightness"] = json!(tight);
                args["feel"] = json!(lean);
            }
            let say = "drummer's feel changed".to_string();
            if feel_moved && dv.part.groove.is_none() {
                // A written beat holds its own timing: play it again from the grid, off the window's thread.
                let c = band::feel::Controls { tightness: tight, dynamics: dv.part.dynamics.unwrap_or(0.5), feel: lean };
                let dv = dv.clone();
                let out = self.drums.worked.clone();
                let say = self.drums_say(&dv.section, &say);
                self.drums.working = true;
                std::thread::spawn(move || {
                    let p = band::hand::replay(&dv.base, dv.grid, &dv.style, &c, dv.seed);
                    args["tab"] = Value::String(band::tab::to_tab(&p, true));
                    args["edits"] = json!([]);
                    *out.lock().unwrap() = Some((args, say));
                });
            } else if args.as_object().map(|o| o.len() > 1).unwrap_or(false) {
                self.drums_change(args, say);
            }
        }
    }

    /// Looks for grooves off the window's thread.
    fn find_grooves(&mut self) {
        self.drums.searching = true;
        let words = self.drums.search.trim().to_string();
        let dir = self.project.clone();
        let out = self.drums.found.clone();
        std::thread::spawn(move || {
            let r = (|| -> Result<Vec<Found>, String> {
                let session = sj::session::Session::open(Some(dir)).map_err(|e| format!("{e:#}"))?;
                let mut ctx = sj::ctx::Ctx::new(session);
                let o = sj::tools::call(&mut ctx, "find_grooves", &json!({"words": words, "n": 8}), Some("human".into()));
                if o.is_error {
                    return Err(o.text);
                }
                let list = o.data.as_ref().and_then(|d| d.as_array().cloned().or_else(|| d.get("grooves").and_then(|g| g.as_array()).cloned())).unwrap_or_default();
                Ok(list
                    .iter()
                    .filter_map(|g| {
                        Some(Found {
                            id: g.get("id")?.as_str()?.to_string(),
                            style: g.get("style").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            bpm: g.get("bpm").and_then(|x| x.as_f64()).unwrap_or(0.0),
                            why: g.get("why").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        })
                    })
                    .collect())
            })();
            *out.lock().unwrap() = Some(r);
        });
    }
}

/// "added 2 kick hits, took out 1 snare hit" and the like.
fn say_changes(changes: &[Change], before: &BTreeMap<(usize, i64), DrumHit>) -> String {
    // The last change of each cell counts, against what the cell had before.
    let mut last: BTreeMap<(usize, i64), Option<Level>> = BTreeMap::new();
    for c in changes {
        last.insert((c.row, c.step), c.level);
    }
    let rank = |l: Level| match l {
        Level::Soft => 0,
        Level::Normal => 1,
        Level::Loud => 2,
    };
    let mut parts = vec![];
    for (r, (name, _)) in ROWS.iter().enumerate() {
        let (mut on, mut off, mut up, mut down) = (0, 0, 0, 0);
        for ((row, step), now) in &last {
            if *row != r {
                continue;
            }
            let was = before.get(&(*row, *step)).map(|h| Level::of(h.vel));
            match (was, now) {
                (None, Some(_)) => on += 1,
                (Some(_), None) => off += 1,
                (Some(a), Some(b)) if rank(*b) > rank(a) => up += 1,
                (Some(a), Some(b)) if rank(*b) < rank(a) => down += 1,
                _ => {}
            }
        }
        let name = name.to_lowercase();
        let n = |k: usize| if k == 1 { format!("a {name} hit") } else { format!("{k} {name} hits") };
        if on > 0 {
            parts.push(format!("{} put in", n(on)));
        }
        if off > 0 {
            parts.push(format!("{} taken out", n(off)));
        }
        if up > 0 {
            parts.push(format!("{} made louder", n(up)));
        }
        if down > 0 {
            parts.push(format!("{} made softer", n(down)));
        }
    }
    if parts.is_empty() { "the drums are as they were".into() } else { parts.join(", ") }
}

/// The grooves whose style names a word the person typed come first; otherwise the search's order.
pub fn best_first(mut found: Vec<Found>, words: &str) -> Vec<Found> {
    let words: Vec<String> = words.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2).map(str::to_string).collect();
    let hits = |f: &Found| {
        let style = f.style.to_lowercase();
        words.iter().filter(|w| style.contains(w.as_str())).count()
    };
    found.sort_by_key(|f| std::cmp::Reverse(hits(f)));
    found
}

/// The words on the chip of found groove `i`: its style and tempo, and a number
/// when two read the same.
pub fn chip_label(found: &[Found], i: usize) -> String {
    let words = |f: &Found| {
        let s = f.style.rsplit('/').next().unwrap_or("").replace(['-', '_'], " ");
        format!("{} {:.0} bpm", if s.is_empty() { "groove".into() } else { s }, f.bpm)
    };
    let me = words(&found[i]);
    let same = found.iter().filter(|f| words(f) == me).count();
    if same > 1 {
        let n = found[..=i].iter().filter(|f| words(f) == me).count();
        format!("{me} ({n})")
    } else {
        me
    }
}

/// The grid step a tap at `pos` frames into a loop of `frames` frames lands on.
pub fn tap_step(pos: usize, frames: usize, steps: i64) -> i64 {
    ((pos as f64 / frames as f64 * steps as f64).round() as i64).rem_euclid(steps.max(1))
}

/// A choice that shows clearly when it is on: filled in the brand colour, dark text.
fn lit(ui: &mut egui::Ui, on: bool, label: &str) -> egui::Response {
    if on {
        ui.add(egui::Button::new(RichText::new(label).color(Color32::from_gray(20)).strong()).fill(crate::widgets::BRAND))
    } else {
        ui.button(label)
    }
}

/// What a one-click change did to the notes, counted per drum: "4 fewer hi-hat notes and 2 fewer kicks".
/// None when the counts did not change (swing, softer, ...).
fn edit_words(old: &Pattern, new: &Pattern) -> Option<String> {
    use band::pattern::{Inst, INSTS};
    let name = |i: Inst, n: i64| {
        let one = match i {
            Inst::Kick => "kick",
            Inst::Snare => "snare note",
            Inst::Hat => "hi-hat note",
            Inst::Ride => "ride note",
            Inst::Tom => "tom note",
            Inst::Crash => "crash",
            Inst::Pedal => "foot hi-hat note",
        };
        if n.abs() == 1 { one.to_string() } else { format!("{one}s") }
    };
    let count = |p: &Pattern, i: Inst| p.hits.iter().filter(|h| Inst::of(h.key) == Some(i)).count() as i64;
    let mut parts = Vec::new();
    let (mut fewer, mut more) = (false, false);
    for i in INSTS {
        let d = count(new, i) - count(old, i);
        fewer |= d < 0;
        more |= d > 0;
        if d != 0 {
            parts.push(format!("{} {} {}", d.abs(), if d < 0 { "fewer" } else { "more" }, name(i, d)));
        }
    }
    let undo = match (fewer, more) {
        (true, false) => "Undo puts them back",
        (false, true) => "Undo takes them out",
        _ => "Undo goes back",
    };
    match parts.len() {
        0 => None,
        1 => Some(format!("{}. {undo}", parts[0])),
        _ => {
            let last = parts.pop().unwrap();
            Some(format!("{} and {last}. {undo}", parts.join(", ")))
        }
    }
}
