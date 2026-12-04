//! The Mixer panel: one list of everything that sounds (the free tracks, their groups and echoes, the band's
//! parts that play, the whole kit, everything together), one row each, every row the same columns:
//! name | M | S | level | pan | sends, ducking, effects. A row with no such control leaves its column empty, so
//! the faders line up. When the panel is too narrow for the sends, ducking and effects in a row, they fold into
//! three small menus.

use super::tracks::{TracksView, held_slider, louder_words, pan_words, track_colour};
use super::*;
use std::collections::BTreeMap;
use ::song::tracks::{Bus, Fx, Track};

const ROW_H: f32 = 22.0;
const BTN: f32 = 22.0;
const PAN: f32 = 46.0;
const GAP: f32 = 4.0;
/// The three menus (Sends, Duck, Effects) when there is no room to show them in a row.
const MENUS: f32 = 150.0;
/// One "More" menu holding sends, ducking and effects, when even three menus leave the fader too short.
const MORE: f32 = 52.0;
/// The least a fader keeps before its sends, ducking and effects fold into one menu.
const FADER_LEAST: f32 = 130.0;
/// The level fader never gets narrower than this to make room for sends in a row.
const FADER_ROOM: f32 = 220.0;
/// A fader longer than this is no easier to set; the rest of a wide panel stays empty on the right.
const FADER_MAX: f32 = 420.0;
/// The room a divider between sends, ducking and effects takes.
const DIVIDER: f32 = 2.0 * GAP + 6.0;

/// The columns' widths, worked out once a frame from the panel's width so every row lines up.
#[derive(Clone, Copy)]
struct Cols {
    name: f32,
    fader: f32,
    extra: f32,
    inline: bool,
    /// Sends, ducking and effects are one "More" menu (a narrow panel).
    one: bool,
    /// The pan rail's width: narrower in a narrow panel, so the fader keeps its length.
    pan: f32,
}

impl Cols {
    /// `inline_need` is the width the widest row's sends, ducking and effects take in a row (0: no row has any).
    /// `names` is the widest name; the name column grows to it (up to 180) while the fader keeps its room.
    fn new(width: f32, inline_need: f32, names: f32) -> Cols {
        let least = (width * 0.2).clamp(64.0, 140.0);
        // A narrow panel (the Mixer under the song at 900 wide): a shorter name and pan keep the fader long enough
        // to set (at least about 90).
        if inline_need > 0.0 && width - least - 2.0 * BTN - PAN - 5.0 * GAP - MENUS < FADER_LEAST {
            let name = (width * 0.21).clamp(60.0, 140.0);
            let (pan, more) = (30.0, 44.0);
            let fader = (width - name - 2.0 * BTN - pan - 5.0 * GAP - more).clamp(60.0, FADER_MAX);
            return Cols { name, fader, extra: more, inline: false, one: true, pan };
        }
        let want = (names + 8.0).clamp(least, 180.0);
        let rest = 2.0 * BTN + PAN + 5.0 * GAP + if inline_need > 0.0 { MENUS } else { 0.0 };
        let name = if width - want - rest >= FADER_LEAST + 40.0 { want } else { least };
        let fixed = name + 2.0 * BTN + PAN + 5.0 * GAP;
        let inline = inline_need > 0.0 && width - fixed - inline_need >= FADER_ROOM;
        let one = inline_need > 0.0 && !inline && width - fixed - MENUS < FADER_LEAST;
        let extra = if inline_need <= 0.0 {
            0.0
        } else if inline {
            inline_need
        } else if one {
            MORE
        } else {
            MENUS
        };
        Cols { name, fader: (width - fixed - extra).clamp(60.0, FADER_MAX), extra, inline, one, pan: PAN }
    }
}

/// One cell of a row: exactly `w` wide whatever is in it (cut at its edge), so the next column starts where it
/// starts on every other row.
fn cell<R>(ui: &mut Ui, w: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
    let (_, rect) = ui.allocate_space(vec2(w.max(0.0), ROW_H));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing.x = GAP;
    f(&mut child)
}

fn blank(ui: &mut Ui, w: f32) {
    cell(ui, w, |_| ());
}

fn row(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        f(ui)
    });
}

/// Where 0 dB sits along a fader: three quarters of the way up, as on a desk.
const UNITY: f32 = 0.75;

/// A fader position (0 to 1) as dB. Below 0 dB the scale bends, so the last few dB before 0 take the most room
/// (a short drag near 0 is a small change); above 0 it is straight.
fn pos_db(pos: f32, lo: f32, hi: f32) -> f32 {
    let pos = pos.clamp(0.0, 1.0);
    if pos >= UNITY { hi * (pos - UNITY) / (1.0 - UNITY) } else { lo * ((UNITY - pos) / UNITY).powf(1.6) }
}

fn db_pos(db: f32, lo: f32, hi: f32) -> f32 {
    if db >= 0.0 { UNITY + (1.0 - UNITY) * (db / hi).min(1.0) } else { UNITY - UNITY * (db / lo).clamp(0.0, 1.0).powf(1.0 / 1.6) }
}

/// What a fader did this frame: `v` is the value to show (it follows the drag), `done` is set once, when the
/// person lets go (or double-clicks it back to 0).
struct Fade {
    v: f32,
    done: bool,
}

/// A level fader `w` wide (the value after it when there is room), from `lo` to `hi` dB. Drag it; hold Shift
/// to move it finely; double-click for 0. The value it is being dragged to is kept under `key` until let go.
fn fader(ui: &mut Ui, key: &str, now: f32, lo: f32, hi: f32, w: f32, tip: &str) -> Fade {
    let id = egui::Id::new(("fader", key));
    let held: Option<f32> = ui.data(|d| d.get_temp(id));
    let mut v = held.unwrap_or(now);
    let text_w = if w < 120.0 { 0.0 } else { 60.0 };
    let rail_w = (w - text_w - 4.0).max(30.0);
    let (rect, r) = ui.allocate_exact_size(vec2(rail_w, ROW_H), egui::Sense::click_and_drag());
    let r = r.on_hover_text(format!("{tip}\nDrag; hold Shift to move it finely. Double-click for 0.")).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    let mut done = false;
    let inner = rect.shrink2(vec2(7.0, 0.0));
    if r.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let dx = r.drag_delta().x / inner.width().max(1.0) * if fine { 0.15 } else { 1.0 };
        if dx != 0.0 {
            v = pos_db(db_pos(v, lo, hi) + dx, lo, hi);
        }
        ui.data_mut(|d| d.insert_temp(id, v));
    } else if held.is_some() {
        ui.data_mut(|d| d.remove::<f32>(id));
    }
    if r.drag_stopped() {
        done = true;
    }
    if r.double_clicked() {
        v = 0.0;
        done = true;
    }
    v = (v * 10.0).round() / 10.0;
    if ui.is_rect_visible(rect) {
        let vis = ui.visuals();
        let y = rect.center().y;
        let p = |pos: f32| inner.left() + inner.width() * pos;
        let rail = egui::Rect::from_min_max(egui::pos2(inner.left(), y - 2.0), egui::pos2(inner.right(), y + 2.0));
        ui.painter().rect_filled(rail, 2.0, vis.widgets.inactive.bg_fill);
        let at = p(db_pos(v, lo, hi));
        let fill = egui::Rect::from_min_max(rail.min, egui::pos2(at, rail.max.y));
        ui.painter().rect_filled(fill, 2.0, vis.selection.bg_fill);
        // A tick at 0, where most levels end up.
        let z = p(UNITY);
        ui.painter().line_segment([egui::pos2(z, y - 6.0), egui::pos2(z, y + 6.0)], egui::Stroke::new(1.0, vis.weak_text_color()));
        let knob = if r.hovered() || r.dragged() { vis.widgets.hovered.fg_stroke.color } else { vis.widgets.inactive.fg_stroke.color };
        ui.painter().circle_filled(egui::pos2(at, y), 6.0, knob);
    }
    if text_w > 0.0 {
        ui.add_sized([text_w, ROW_H], egui::Label::new(RichText::new(format!("{v:+.1} dB")).monospace().small()));
    }
    Fade { v, done: done && (v - now).abs() > 1e-3 }
}

/// A track's or bus's level: answers once, when the person lets go.
fn held_level(ui: &mut Ui, w: f32, key: &str, now: f32, tip: &str) -> Option<f32> {
    let f = fader(ui, key, now, -40.0, 12.0, w, tip);
    f.done.then_some(f.v)
}

/// Where a track sits, left to right: a short rail with a mark in the middle and a dot, dragged sideways
/// (double-click puts it back in the middle). Answers once, when the person lets go.
fn held_pan(ui: &mut Ui, w: f32, key: &str, now: f32) -> Option<f32> {
    let id = egui::Id::new(key);
    let held: Option<f32> = ui.data(|d| d.get_temp(id));
    let v = held.unwrap_or(now);
    let (rect, r) = ui.allocate_exact_size(vec2(w, 18.0), egui::Sense::click_and_drag());
    let r = r.on_hover_text(format!("Sits {}. Drag sideways to move it left or right; double-click puts it in the middle.", pan_words(v)));
    let p = ui.painter();
    let weak = ui.visuals().weak_text_color();
    let y = rect.center().y;
    let (x0, x1) = (rect.left() + 4.0, rect.right() - 4.0);
    p.line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], Stroke::new(2.0, weak.gamma_multiply(0.6)));
    p.line_segment([egui::pos2(rect.center().x, y - 5.0), egui::pos2(rect.center().x, y + 5.0)], Stroke::new(1.0, weak));
    let x = x0 + (v + 1.0) * 0.5 * (x1 - x0);
    let col = if r.hovered() || r.dragged() { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
    p.circle_filled(egui::pos2(x, y), 4.5, col);
    if r.double_clicked() {
        ui.data_mut(|d| d.remove::<f32>(id));
        return (now.abs() > 1e-3).then_some(0.0);
    }
    if r.dragged() {
        let speed = if ui.input(|i| i.modifiers.shift) { 0.25 } else { 1.0 };
        let mut nv = v + r.drag_delta().x / (x1 - x0) * 2.0 * speed;
        // A little catch in the middle.
        if nv.abs() < 0.04 {
            nv = 0.0;
        }
        ui.data_mut(|d| d.insert_temp(id, nv.clamp(-1.0, 1.0)));
        return None;
    }
    if r.drag_stopped() || held.is_some() {
        ui.data_mut(|d| d.remove::<f32>(id));
        if let Some(h) = held {
            return ((h - now).abs() > 1e-3).then_some(h);
        }
    }
    None
}

fn button_w(ui: &Ui, text: &str) -> f32 {
    let g = egui::WidgetText::from(text).into_galley(ui, None, f32::INFINITY, egui::TextStyle::Button);
    g.size().x + 2.0 * ui.spacing().button_padding.x
}

/// An effect's name as its card in Blocks shows it, so the two lists read the same.
fn fx_name(tv: &TracksView, f: &Fx) -> String {
    super::blocks::fx_info(&tv.dir, tv.rev, f).name
}

/// The last entry of an Effects menu: the cards with the sliders live in Blocks.
fn open_blocks(ui: &mut Ui, none: bool, act: &mut Act) {
    ui.separator();
    if ui.button(if none { "Add one in Blocks" } else { "Sliders and order: open Blocks" }).clicked() {
        *act = Some((OPEN_BLOCKS.into(), Value::Null, String::new(), String::new()));
        ui.close();
    }
}

/// Not a tool: an Effects menu asking for the Blocks panel.
const OPEN_BLOCKS: &str = "open-blocks";

fn duck_text(tv: &TracksView, t: &Track) -> String {
    match &t.duck {
        Some(d) => format!("Dips under {}", tv.track(&d.by).map(|x| x.name.clone()).unwrap_or_else(|| d.by.clone())),
        None => "Does not dip".into(),
    }
}

/// The width a row of buttons takes.
fn buttons_w(items: &[f32]) -> f32 {
    items.iter().sum::<f32>() + GAP * items.len().saturating_sub(1) as f32
}

/// The width the extras take in a row when they sit inline: every echo's send button, then one Effects menu
/// (the same on every row, so the rows line up). Never 0: band parts and Everything always have an Effects menu.
fn inline_need(ui: &Ui, tv: &TracksView) -> f32 {
    let sends: Vec<f32> = tv.buses.iter().map(|b| send_w(ui, &b.name)).collect();
    let mut w = button_w(ui, "Effects");
    if !sends.is_empty() {
        w += buttons_w(&sends) + DIVIDER;
    }
    w
}

use super::blocks::Act;
use serde_json::Value;

impl St {
    pub(super) fn mixer_panel(&mut self, ui: &mut Ui) {
        let Some(view) = self.view.clone() else { return };
        let tv = view.tracks.clone();
        let need = tv.as_ref().map(|tv| inline_need(ui, tv)).unwrap_or_else(|| button_w(ui, "Effects"));
        // Room for the scroll bar, so the rows that scroll line up with the ones above them.
        let name_w = |t: &str| ui.fonts_mut(|f| f.layout_no_wrap(t.to_string(), egui::TextStyle::Body.resolve(ui.style()), Color32::WHITE).size().x);
        let mut names = name_w("Everything");
        if let Some(tv) = &tv {
            for n in tv.tracks.iter().map(|t| t.name.as_str()).chain(tv.buses.iter().map(|b| b.name.as_str())) {
                names = names.max(name_w(n));
            }
        }
        for s in SOURCES {
            names = names.max(name_w(&lane_title(&view, s)));
        }
        let c = Cols::new(ui.available_width() - 14.0, need, names);

        // Always in view, above the rows that scroll: everything together (with "Balance it for me" beside it), and
        // what solo is doing while something is soloed. One row, so a short Mixer still shows the parts.
        row(ui, |ui| {
            cell(ui, c.name, |ui| ui.add(egui::Label::new(RichText::new("Everything").strong()).truncate()));
            blank(ui, BTN);
            blank(ui, BTN);
            // Everything has blocks too (the whole mix's chain): its Effects sits at the row's end like every other
            // row's. Balance (or Hear all) goes between; when that leaves too little room, the fader gives way.
            let soloing = view.solo.as_ref().is_some_and(|s| !s.is_empty()) || tv.as_ref().is_some_and(|tv| tv.tracks.iter().any(|t| t.solo));
            let least = button_w(ui, if soloing { "Hear all" } else { "Balance" });
            // Balance takes the pan column (Everything has no pan), widened into the fader when it needs more.
            let fader = (c.fader - (least - c.pan).max(0.0)).max(60.0);
            cell(ui, fader, |ui| self.group_fader(ui, &view, 1, "master", fader, "How loud everything together is. Turn it down when the top bar says it is too loud."));
            let room = c.pan + (c.fader - fader);
            // While something is soloed, this cell says what can be heard (so the rows below never move).
            let soloed: Vec<(String, String)> = tv.as_ref().map(|tv| tv.tracks.iter().filter(|t| t.solo).map(|t| (t.id.clone(), t.name.clone())).collect()).unwrap_or_default();
            let band_solo = view.solo.clone().filter(|s| !s.is_empty());
            if band_solo.is_some() || !soloed.is_empty() {
                let mut names: Vec<String> = soloed.iter().map(|(_, n)| n.clone()).collect();
                for (k, solo) in render::mix::solo_list(&band_solo).into_iter().enumerate() {
                    names.insert(k, the_lane(&view, solo));
                }
                let list = match names.as_slice() {
                    [one] => one.clone(),
                    [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
                    [] => String::new(),
                };
                let said = format!("Only {list} can be heard.");
                cell(ui, room, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let word = if room >= 150.0 { format!("{} soloed: hear all", names.len()) } else { "Hear all".to_string() };
                        let hear = egui::Button::new(RichText::new(word).small().color(Color32::from_gray(20))).fill(DRAFT);
                        if ui.add(hear).on_hover_text(format!("{said}\nClick to end every solo: everything can be heard again (except what is muted).")).clicked() {
                            if band_solo.is_some() {
                                self.set_solo("");
                            }
                            for (id, name) in &soloed {
                                self.track_call("set_track", json!({ "track": id, "solo": false }), "Everything can be heard again (except what is muted).".to_string(), format!("soloing {name}"));
                            }
                            if soloed.is_empty() {
                                self.say("Everything can be heard again (except what is muted).", false);
                            }
                        }
                    });
                });
                self.band_fx_cell(ui, c, &view, "master");
                return;
            }
            let word = if room >= button_w(ui, "Balance it for me") { "Balance it for me" } else { "Balance" };
            cell(ui, room, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let busy = self.busy();
                    if ui.add_enabled(!busy, egui::Button::new(word).small()).on_hover_text("Balance it for me: sets each instrument's level the way a band is usually mixed: bass just under the drums, guitar close to them, keys further back, a lead or a voice on top. Your own recorded playing always ends up on top. The numbers are how far each part is turned from how it came in, not how loud it sounds. Undo puts the levels back.").clicked() && self.builder.jobs.send(crate::builder::Job::Balance).is_ok() {
                        self.busy += 1;
                    }
                });
            });
            self.band_fx_cell(ui, c, &view, "master");
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // The rows in the Song tab's order: each band part that plays (or that the person brought back), with a
            // track made from it right after where it was, then the other tracks, then the groups and echoes.
            // Without a song (a jam), every band part can be heard, so every one has its row.
            let shown: Vec<&str> = match view.song.as_ref() {
                Some(song) => self.band_rows(&view, song).iter().map(|(l, _)| *l).collect(),
                None => super::song::band_parts(),
            };
            let lane_of = |t: &Track| super::tracks::from_lane(t);
            let mut placed: Vec<usize> = vec![];
            let mut act: Act = None;
            let mut drums_open = false;
            for lane in super::song::band_parts() {
                if shown.contains(&lane) {
                    if lane == "drums" {
                        drums_open = self.drums_strip(ui, c, &view);
                    } else if let Some(i) = SOURCES.iter().position(|s| *s == lane) {
                        self.mixer_row(ui, c, &view, i, SOURCES[i]);
                    }
                }
                if let Some(tv) = &tv {
                    for (i, t) in tv.tracks.iter().enumerate().filter(|(_, t)| lane_of(t) == Some(lane)) {
                        self.mixer_track(ui, c, tv, t, &mut act);
                        placed.push(i);
                    }
                }
            }
            if let Some(tv) = &tv {
                for (_, t) in tv.tracks.iter().enumerate().filter(|(i, _)| !placed.contains(i)) {
                    self.mixer_track(ui, c, tv, t, &mut act);
                }
            }
            if let Some((tool, args, say, label)) = act.take() {
                if tool == OPEN_BLOCKS {
                    self.want_panel = Some(Tab::Blocks);
                    return;
                }
                self.live_free(&tool, &args);
                self.track_call(&tool, args, say, label);
            }
            // The single drums at the end, so opening them never pushes the rows above out from under the mouse.
            if drums_open {
                ui.add_space(4.0);
                ui.label(RichText::new("The single drums").color(target_colour("drums")).small());
                for (i, s) in SOURCES.iter().enumerate() {
                    if DRUM_BUSES.contains(s) {
                        self.mixer_row(ui, c, &view, i, s);
                    }
                }
            }
            if let Some(tv) = &tv {
                ui.add_space(6.0);
                self.mixer_buses(ui, c, tv);
            }
        });
    }

    /// The groups and echoes, then a line to make a new one.
    fn mixer_buses(&mut self, ui: &mut Ui, c: Cols, tv: &TracksView) {
        let mut act: Act = None;
        for b in &tv.buses {
            bus_row(ui, c, tv, b, &mut act);
        }
        ui.horizontal(|ui| {
            let key = egui::Id::new("new-bus-name");
            let mut name: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            let n = name.trim().to_string();
            let taken = tv.buses.iter().any(|b| b.name.eq_ignore_ascii_case(&n));
            let w = (c.name + 2.0 * (BTN + GAP) + c.fader.min(160.0)).min(ui.available_width() - 60.0).max(80.0);
            let r = ui.add(egui::TextEdit::singleline(&mut name).hint_text("New group or echo, like Reverb").desired_width(w)).on_hover_text("A place tracks can send to (for a shared reverb) or play into (to turn several down at once).");
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add_enabled(!n.is_empty() && !taken, egui::Button::new("Add").small()).clicked() || (enter && !n.is_empty() && !taken) {
                act = Some(("add_bus".into(), json!({ "name": n }), format!("Added {n}. Turn on {n} in a track's sends to send that track to it."), format!("adding {n}")));
                name.clear();
            }
            ui.data_mut(|d| d.insert_temp(key, name));
        });
        if let Some((tool, args, say, label)) = act {
            if tool == OPEN_BLOCKS {
                self.want_panel = Some(Tab::Blocks);
                return;
            }
            self.live_free(&tool, &args);
            self.track_call(&tool, args, say, label);
        }
    }

    fn mixer_track(&mut self, ui: &mut Ui, c: Cols, tv: &TracksView, t: &Track, act: &mut Act) {
        let key = format!("track-strip-{}", t.id);
        row(ui, |ui| {
            cell(ui, c.name, |ui| ui.add(egui::Label::new(RichText::new(&t.name).color(track_colour(t))).truncate()).on_hover_text(format!("{}\n{}", t.name, tv.sound_label(&t.sound))));
            cell(ui, BTN, |ui| {
                if ui.selectable_label(t.mute, "M").on_hover_text("Mute this track.").clicked() {
                    *act = Some(("set_track".into(), json!({ "track": t.id, "mute": !t.mute }), if t.mute { format!("Back: {}.", t.name) } else { format!("Muted: {}.", t.name) }, format!("muting {}", t.name)));
                }
            });
            cell(ui, BTN, |ui| {
                if ui.selectable_label(t.solo, "S").on_hover_text("Hear only this track (and other soloed tracks).").clicked() {
                    *act = Some(("set_track".into(), json!({ "track": t.id, "solo": !t.solo }), solo_words(tv, &t.id, !t.solo), format!("soloing {}", t.name)));
                }
            });
            cell(ui, c.fader, |ui| {
                if let Some(x) = held_level(ui, c.fader, &format!("{key}-level"), t.level_db, "How loud this track is. 0 is as it came in.") {
                    *act = Some(("set_track".into(), json!({ "track": t.id, "level_db": x }), format!("{} is {} now.", t.name, louder_words(t.level_db, x)), format!("the level of {}", t.name)));
                }
            });
            cell(ui, c.pan, |ui| {
                if let Some(x) = held_pan(ui, c.pan, &format!("{key}-pan"), t.pan) {
                    *act = Some(("set_track".into(), json!({ "track": t.id, "pan": x }), format!("{} sits {} now.", t.name, pan_words(x)), format!("where {} sits", t.name)));
                }
            });
            if c.extra > 0.0 {
                cell(ui, c.extra, |ui| track_extras(ui, c, tv, t, &key, act));
            }
        });
    }

    /// The whole kit as one row; says whether its single drums are open (they are drawn at the end).
    fn drums_strip(&mut self, ui: &mut Ui, c: Cols, view: &View) -> bool {
        let drums_solo = render::mix::solo_list(&view.solo).contains(&"drums");
        // The kit is one row; its six drums open below on a click (most of the time the drums are one thing).
        let open_id = egui::Id::new("mixer-drums-open");
        let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
        let drum_buses: Vec<&'static str> = SOURCES.iter().copied().filter(|s| DRUM_BUSES.contains(s)).collect();
        let all_muted = SOURCES.iter().enumerate().filter(|(_, s)| DRUM_BUSES.contains(s)).all(|(i, _)| view.mute.get(i).copied().unwrap_or(false));
        let kit = lane_title(view, "drums");
        {
            row(ui, |ui| {
                cell(ui, c.name, |ui| {
                    let arrow = if open { format!("{kit}  ⏷") } else { format!("{kit}  ⏵") };
                    if ui.add(egui::Button::new(RichText::new(arrow).strong().color(target_colour("drums"))).frame(false)).on_hover_text(if open { "Hide the single drums." } else { "Show each drum (kick, snare, hi-hat, ...) with its own level." }).clicked() {
                        open = !open;
                        if open {
                            self.say("The single drums are at the end of the Mixer.", false);
                        }
                    }
                });
                cell(ui, BTN, |ui| {
                    if ui.selectable_label(all_muted, "M").on_hover_text("Mute: silence the whole kit. Click again to bring it back.").clicked() {
                        self.set_mute(&drum_buses, !all_muted);
                        self.say(if all_muted { format!("Back: {}.", the_lane(view, "drums")) } else { format!("Muted: {}. Click M again to bring them back.", the_lane(view, "drums")) }, false);
                    }
                });
                cell(ui, BTN, |ui| {
                    if ui.selectable_label(drums_solo, "S").on_hover_text("Solo: hear only the drums, with anything else you soloed. Click again to take them out of the solo.").clicked() {
                        let (list, said) = band_solo_after(view, "drums", !drums_solo);
                        self.set_solo(&list);
                        self.say(said, false);
                    }
                });
                cell(ui, c.fader, |ui| self.group_fader(ui, view, 0, "drums", c.fader, "All the drums together, after their blocks. 0 means as the single drums set them."));
                self.band_extras(ui, c, view, "drums");
            });
            ui.data_mut(|d| d.insert_temp(open_id, open));
        }
        open
    }

    /// The level of the whole kit (0) or of everything (1).
    fn group_fader(&mut self, ui: &mut Ui, view: &View, i: usize, name: &'static str, w: f32, hint: &str) {
        let key = key_gain(name);
        let now = self.edits.get(&key).map(|e| e.value).unwrap_or(view.group_db[i]);
        let before = now;
        let f = fader(ui, &format!("group-{name}"), now, -24.0, 6.0, w, hint);
        let db = f.v;
        if f.done {
            let new = db;
            let old = view.group_db[i];
            let what = if name == "master" { "everything" } else { name };
            self.mix_change(format!("making {what} {}", if new > old { "louder" } else { "quieter" }), |me| {
                me.call("set_mix", json!({ "target": name, "level_db": new }));
            });
            if (new - old).abs() >= 0.05 {
                self.say(format!("{} is {} now. Undo puts it back.", song::cap_first(what), if new > old { "louder" } else { "quieter" }), false);
            }
        }
        if db != before {
            self.edits.insert(key, Edit { value: db, at: Instant::now() });
            self.push_levels();
        }
    }

    fn mixer_row(&mut self, ui: &mut Ui, c: Cols, view: &View, i: usize, s: &'static str) {
        fn row_hint(s: &str, silent: bool) -> String {
            let what = match s {
                "kick" => "The microphones on the kick drum.",
                "snare" => "The microphones on the snare drum.",
                "hats" => "The microphone on the hi-hat. A hi-hat closed with the foot is heard on Cymbals and Room, not here.",
                "toms" => "The microphones on the toms.",
                "overheads" => "The microphones above the kit: cymbals, and the kit as a whole.",
                "room" => "The microphones out in the room: the kit from a distance.",
                "bass" => "The bass.",
                "guitar" => "The guitar: your playing, or a written part.",
                "keys" => "Keys, or a second guitar part.",
                "lead" => "The lead line.",
                "voice" => "Your voice: singing or humming you kept, or a written vocal line.",
                _ => "",
            };
            if silent { format!("{what} Nothing plays here in what is selected now.") } else { what.to_string() }
        }
        let key = key_gain(s);
        let mut db = self.edits.get(&key).map(|e| e.value).unwrap_or(view.gains_db[i]);
        let before = db;
        let muted = view.mute[i];
        let solo = render::mix::solo_list(&view.solo).contains(&s);
        // Silent right now: muted, or something else is soloed.
        let quiet = muted || view.silent[i] || !render::mix::solo_lets(&view.solo, s);
        let (one, played) = song::lane_label(view.song.as_deref(), s);
        let title = given_name(view, s).or(one).unwrap_or_else(|| target_title(s).to_string());
        let mut hint = if played.is_empty() { row_hint(s, view.silent[i]) } else { format!("{} {played}", row_hint(s, view.silent[i])) };
        if let Some(song) = view.song.as_deref() {
            let sounds = song::lane_sounds(song, s);
            if sounds.len() > 1 {
                let names: Vec<String> = sounds.iter().map(|n| song::inst_title(n)).collect();
                hint = format!("{hint}\nPlays: {}", names.join(", "));
            }
        }
        let name = the_lane(view, s);
        row(ui, |ui| {
            cell(ui, c.name, |ui| ui.add(egui::Label::new(RichText::new(&title).color(if quiet { ui.visuals().weak_text_color() } else { target_colour(s) })).truncate()).on_hover_text(format!("{title}\n{hint}")));
            cell(ui, BTN, |ui| {
                if ui.selectable_label(muted, "M").on_hover_text("Mute: silence this. Click again to bring it back.").clicked() {
                    self.set_mute(&[s], !muted);
                    self.say(if muted { format!("Back: {name}.") } else { format!("Muted: {name}.") }, false);
                }
            });
            cell(ui, BTN, |ui| {
                if ui.selectable_label(solo, "S").on_hover_text("Solo: hear only this, with anything else you soloed. Click again to take it out of the solo.").clicked() {
                    let (list, said) = band_solo_after(view, s, !solo);
                    self.set_solo(&list);
                    self.say(said, false);
                }
            });
            cell(ui, c.fader, |ui| {
                let f = fader(ui, &format!("lane-{s}"), db, -24.0, 6.0, c.fader, "How loud this is. Higher is louder; 6 more is about twice as loud.");
                db = f.v;
                if f.done {
                    let new = db;
                    let old = view.gains_db[i];
                    self.mix_change(format!("making {name} {}", if new > old { "louder" } else { "quieter" }), |me| {
                        me.call("set_mix", json!({ "target": s, "level_db": new }));
                    });
                    if (new - old).abs() >= 0.05 {
                        self.say(format!("{} is {} now. Undo puts it back.", song::cap_first(&name), if new > old { "louder" } else { "quieter" }), false);
                    }
                }
            });
            self.band_extras(ui, c, view, s);
        });
        if db != before {
            self.edits.insert(key, Edit { value: db, at: Instant::now() });
            self.push_levels();
        }
    }
}

/// The name the person gave a band part ("Low end" for the bass), if any.
fn given_name(view: &View, lane: &str) -> Option<String> {
    view.tracks.as_ref().and_then(|t| t.lane_names.get(lane)).map(|n| n.trim().to_string()).filter(|n| !n.is_empty())
}

/// A band part's name in a heading: the person's name for it, or its usual one ("Bass", "All drums").
pub(super) fn lane_title(view: &View, lane: &str) -> String {
    given_name(view, lane).unwrap_or_else(|| target_title(lane).to_string())
}

/// A band part's name inside a sentence: "Low end" as the person wrote it, or "the bass", "the drums".
pub(super) fn the_lane(view: &View, lane: &str) -> String {
    given_name(view, lane).unwrap_or_else(|| if lane == "drums" { "the drums".to_string() } else { format!("the {}", target_title(lane).to_lowercase()) })
}

/// A group or echo: name (right-click to remove it), M, level, pan, its effects.
fn bus_row(ui: &mut Ui, c: Cols, tv: &TracksView, b: &Bus, act: &mut Act) {
    let key = format!("bus-strip-{}", b.name);
    row(ui, |ui| {
        cell(ui, c.name, |ui| {
            ui.add(egui::Label::new(RichText::new(&b.name).color(BRAND)).truncate().sense(egui::Sense::click())).on_hover_text(format!("{}: a group or echo tracks send to. Right-click to remove it.", b.name)).context_menu(|ui| {
                if ui.button("Remove").on_hover_text("Tracks that went to it go straight out again. Undo brings it back.").clicked() {
                    *act = Some(("remove_bus".into(), json!({ "name": b.name }), format!("Removed {}.", b.name), format!("removing {}", b.name)));
                    ui.close();
                }
            });
        });
        cell(ui, BTN, |ui| {
            if ui.selectable_label(b.mute, "M").on_hover_text("Mute everything in it.").clicked() {
                *act = Some(("set_bus".into(), json!({ "name": b.name, "mute": !b.mute }), if b.mute { format!("Back: {}.", b.name) } else { format!("Muted: {}.", b.name) }, format!("muting {}", b.name)));
            }
        });
        blank(ui, BTN);
        cell(ui, c.fader, |ui| {
            if let Some(x) = held_level(ui, c.fader, &format!("{key}-level"), b.level_db, "How loud everything in it is.") {
                *act = Some(("set_bus".into(), json!({ "name": b.name, "level_db": x }), format!("{} is {} now.", b.name, louder_words(b.level_db, x)), format!("the level of {}", b.name)));
            }
        });
        cell(ui, c.pan, |ui| {
            if let Some(x) = held_pan(ui, c.pan, &format!("{key}-pan"), b.pan) {
                *act = Some(("set_bus".into(), json!({ "name": b.name, "pan": x }), format!("{} sits {} now.", b.name, pan_words(x)), format!("where {} sits", b.name)));
            }
        });
        if c.extra > 0.0 {
            cell(ui, c.extra, |ui| {
                let mut flip = |ui: &mut Ui| {
                    ui.label(RichText::new("Effects").small().weak());
                    if b.fx.is_empty() {
                        ui.label(RichText::new("None on this one.").weak());
                    }
                    for fi in 0..b.fx.len() {
                        let f = &b.fx[fi];
                        let name = fx_name(tv, f);
                        if ui.checkbox(&mut !f.bypass, &name).clicked() {
                            let mut fx = b.fx.clone();
                            fx[fi].bypass = !f.bypass;
                            *act = Some(("set_bus".into(), json!({ "name": b.name, "fx": fx }), fx_said(&name, &b.name, f.bypass), format!("{name} on {}", b.name)));
                        }
                    }
                    open_blocks(ui, b.fx.is_empty(), act);
                };
                let lit = b.fx.iter().any(|f| !f.bypass);
                let tip = if b.fx.is_empty() { "No effects on it yet.".to_string() } else { b.fx.iter().map(|f| format!("{}: {}", fx_name(tv, f), if f.bypass { "off" } else { "on" })).collect::<Vec<_>>().join("\n") };
                // An echo sends nowhere: its row leaves the sends' room empty, so its Effects sits under the tracks'.
                if c.one {
                    menu_lit(ui, "More", lit, |ui| flip(ui)).on_hover_text(tip);
                } else {
                    let skip = if c.inline { c.extra - button_w(ui, "Effects") - GAP } else { button_w(ui, "Sends") };
                    blank(ui, skip);
                    menu_lit(ui, "Effects", lit, |ui| flip(ui)).on_hover_text(tip);
                }
            });
        }
    });
}

fn fx_said(name: &str, on: &str, was_off: bool) -> String {
    if was_off { format!("{} is on again for {on}.", song::cap_first(name)) } else { format!("{} is off for {on}; click it again to bring it back.", song::cap_first(name)) }
}

/// A track's sends, ducking and effects: in a row when there is room, else three small menus.
fn track_extras(ui: &mut Ui, c: Cols, tv: &TracksView, t: &Track, key: &str, act: &mut Act) {
    let set_sends = |sends: BTreeMap<String, f32>, say: String, b: &str| -> Act { Some(("set_track".into(), json!({ "track": t.id, "sends": sends }), say, format!("{}'s send to {b}", t.name))) };
    let toggle_send = |b: &str, on: bool| -> Act {
        let mut sends = t.sends.clone();
        if on {
            sends.insert(b.to_string(), -12.0);
        } else {
            sends.remove(b);
        }
        set_sends(sends, if on { format!("{} goes to {b} now.", t.name) } else { format!("{} no longer goes to {b}.", t.name) }, b)
    };
    let send_amount = |ui: &mut Ui, b: &str, db: f32| -> Act {
        ui.spacing_mut().slider_width = 120.0;
        held_slider(ui, &format!("{key}-send-{b}"), db, -40.0..=6.0, &format!("How much of {} goes to {b}.", t.name), |v| format!("{v:+.1} dB")).map(|x| {
            let mut sends = t.sends.clone();
            sends.insert(b.to_string(), x);
            set_sends(sends, format!("Changed how much of {} goes to {b}.", t.name), b)
        })?
    };
    let duck_menu = |ui: &mut Ui| -> Act {
        let duck = t.duck.as_ref().map(|d| d.by.clone());
        let mut out = None;
        if ui.selectable_label(duck.is_none(), "No ducking").clicked() && duck.is_some() {
            out = Some(("set_track".into(), json!({ "track": t.id, "duck": null }), format!("{} no longer dips.", t.name), format!("{}'s dipping", t.name)));
        }
        for o in tv.tracks.iter().filter(|o| o.id != t.id) {
            let picked = duck.as_deref().is_some_and(|d| d == o.id || d == o.name);
            if ui.selectable_label(picked, format!("Under {}", o.name)).clicked() && !picked {
                out = Some(("set_track".into(), json!({ "track": t.id, "duck": { "by": o.name } }), format!("{} now dips each time {} plays.", t.name, o.name), format!("{}'s dipping", t.name)));
            }
        }
        out
    };
    let duck_tip = "The track gets quieter for a moment each time the other one hits (like a pad pumping with the kick).";
    let flip_fx = |fi: usize| -> Act {
        let f = &t.fx[fi];
        let name = fx_name(tv, f);
        let mut fx = t.fx.clone();
        fx[fi].bypass = !f.bypass;
        Some(("set_track".into(), json!({ "track": t.id, "fx": fx }), fx_said(&name, &t.name, f.bypass), format!("{name} on {}", t.name)))
    };
    // The effects and the dipping, in one menu that every track has.
    let fx_on = t.fx.iter().filter(|f| !f.bypass).count();
    let effects = |ui: &mut Ui, act: &mut Act| {
        ui.label(RichText::new("Effects").small().weak());
        if t.fx.is_empty() {
            ui.label(RichText::new("None on this track.").weak());
        }
        for (fi, f) in t.fx.iter().enumerate() {
            let name = fx_name(tv, f);
            if ui.checkbox(&mut !f.bypass, &name).on_hover_text(format!("Switches {name} on {} off.", t.name)).clicked() {
                *act = flip_fx(fi);
            }
        }
        open_blocks(ui, t.fx.is_empty(), act);
        if tv.tracks.len() > 1 || t.duck.is_some() {
            ui.separator();
            ui.menu_button(duck_text(tv, t), |ui| {
                if let Some(a) = duck_menu(ui) {
                    *act = Some(a);
                    ui.close();
                }
            })
            .response
            .on_hover_text(duck_tip);
        }
    };
    let fx_tip = {
        let mut lines: Vec<String> = t.fx.iter().map(|f| format!("{}: {}", fx_name(tv, f), if f.bypass { "off" } else { "on" })).collect();
        if t.duck.is_some() {
            lines.push(duck_text(tv, t));
        }
        if lines.is_empty() { "No effects on this track yet.".to_string() } else { lines.join("\n") }
    };
    let lit = fx_on > 0 || t.duck.is_some();
    if c.inline {
        for b in &tv.buses {
            let now = t.sends.get(&b.name).copied();
            if let Some(a) = send_button(ui, &format!("{key}-send-{}", b.name), &t.name, &b.name, now, &toggle_send, &|db| {
                let mut sends = t.sends.clone();
                sends.insert(b.name.clone(), db);
                set_sends(sends, format!("Changed how much of {} goes to {}.", t.name, b.name), &b.name)
            }) {
                *act = Some(a);
            }
        }
        if !tv.buses.is_empty() {
            ui.separator();
        }
        menu_lit(ui, "Effects", lit, |ui| effects(ui, act)).on_hover_text(fx_tip);
        return;
    }
    let sends_on = tv.buses.iter().filter(|b| t.sends.contains_key(&b.name)).count();
    let sends_menu = |ui: &mut Ui, act: &mut Act| {
        for b in &tv.buses {
            let now = t.sends.get(&b.name).copied();
            ui.horizontal(|ui| {
                if ui.checkbox(&mut now.is_some(), &b.name).clicked() {
                    *act = toggle_send(&b.name, now.is_none());
                }
                if let Some(db) = now {
                    if let Some(a) = send_amount(ui, &b.name, db) {
                        *act = Some(a);
                    }
                }
            });
        }
    };
    if c.one {
        // Narrow: one "More" menu holding the sends, the effects and the dipping.
        menu_lit(ui, "More", lit || sends_on > 0, |ui| {
            if !tv.buses.is_empty() {
                ui.label(RichText::new("Sends").small().weak());
                sends_menu(ui, act);
                ui.separator();
            }
            effects(ui, act);
        })
        .on_hover_text("Sends, effects and dipping.");
        return;
    }
    if tv.buses.is_empty() {
        blank(ui, button_w(ui, "Sends"));
    } else {
        let tip = if sends_on == 0 { format!("{} goes to no group or echo.", t.name) } else { format!("{} goes to {}.", t.name, tv.buses.iter().filter(|b| t.sends.contains_key(&b.name)).map(|b| b.name.as_str()).collect::<Vec<_>>().join(", ")) };
        menu_lit(ui, "Sends", sends_on > 0, |ui| sends_menu(ui, act)).on_hover_text(tip);
    }
    menu_lit(ui, "Effects", lit, |ui| effects(ui, act)).on_hover_text(fx_tip);
}

/// The widest a send button gets: its name and an amount.
fn send_w(ui: &Ui, bus: &str) -> f32 {
    button_w(ui, &format!("{bus} -40"))
}

/// One send in a row: a button with the echo's name and, when on, how much goes there. Click switches it;
/// drag it sideways for more or less (Shift: finely).
fn send_button(ui: &mut Ui, key: &str, track: &str, bus: &str, now: Option<f32>, toggle: &dyn Fn(&str, bool) -> Act, amount: &dyn Fn(f32) -> Act) -> Act {
    let id = egui::Id::new(("send", key));
    let held: Option<f32> = ui.data(|d| d.get_temp(id));
    let shown = held.or(now);
    let text = match shown {
        Some(db) => format!("{bus} {db:+.0}"),
        None => bus.to_string(),
    };
    let sense = if now.is_some() { egui::Sense::click_and_drag() } else { egui::Sense::click() };
    let r = ui.add_sized([send_w(ui, bus), 18.0], egui::Button::new(text).selected(now.is_some()).sense(sense)).on_hover_text(match now {
        Some(db) => format!("{track} goes to {bus} ({db:+.0} dB). Drag sideways for more or less (hold Shift to go finely); click to stop."),
        None => format!("Click to send some of {track} to {bus}."),
    });
    let r = if now.is_some() { r.on_hover_cursor(egui::CursorIcon::ResizeHorizontal) } else { r };
    if let Some(db) = now {
        if r.dragged() {
            let fine = ui.input(|i| i.modifiers.shift);
            let v = (shown.unwrap_or(db) + r.drag_delta().x * if fine { 0.03 } else { 0.15 }).clamp(-40.0, 6.0);
            ui.data_mut(|d| d.insert_temp(id, v));
        }
        if r.drag_stopped() {
            ui.data_mut(|d| d.remove::<f32>(id));
            let v = (shown.unwrap_or(db) * 2.0).round() / 2.0;
            if (v - db).abs() > 1e-3 {
                return amount(v);
            }
            return None;
        }
    }
    if r.clicked() {
        return toggle(bus, now.is_none());
    }
    None
}

/// A menu button drawn lit (like a pressed button) when what it holds is in use.
fn menu_lit(ui: &mut Ui, text: &str, lit: bool, f: impl FnOnce(&mut Ui)) -> egui::Response {
    let text = if lit { RichText::new(text).color(ui.visuals().selection.stroke.color) } else { RichText::new(text) };
    let r = ui.add(egui::Button::new(text).selected(lit));
    egui::Popup::menu(&r).show(f);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fader_is_slow_near_zero() {
        for db in [-40.0, -12.0, -3.0, 0.0, 6.0, 12.0] {
            assert!((pos_db(db_pos(db, -40.0, 12.0), -40.0, 12.0) - db).abs() < 0.01, "{db}");
        }
        // A tenth of the fader just under 0 is a few dB, not a dozen.
        let step = -pos_db(UNITY - 0.1, -40.0, 12.0);
        assert!(step > 1.0 && step < 5.0, "{step}");
    }

    #[test]
    fn columns_line_up_and_fit() {
        for w in [300.0, 500.0, 800.0, 1400.0] {
            for need in [0.0, 120.0, 600.0] {
                let c = Cols::new(w, need, 60.0);
                let total = c.name + 2.0 * BTN + c.fader + c.pan + c.extra + 5.0 * GAP;
                assert!(w < 400.0 || total <= w + 0.5, "{w} {need}: {total}");
                assert!(c.fader <= FADER_MAX);
                assert!(!c.inline || c.fader >= FADER_ROOM, "{w} {need}");
            }
        }
        assert!(!Cols::new(500.0, 300.0, 60.0).inline);
        assert!(!Cols::new(500.0, 300.0, 60.0).one);
        assert!(Cols::new(300.0, 300.0, 60.0).one);
        assert!(Cols::new(1400.0, 300.0, 60.0).inline);
    }
}

/// What can be heard after track `id`'s solo becomes `on`: every soloed track by name ("Only Hats and Clap can be
/// heard."), or that everything plays again.
fn solo_words(tv: &TracksView, id: &str, on: bool) -> String {
    let names: Vec<&str> = tv.tracks.iter().filter(|t| if t.id == id { on } else { t.solo }).map(|t| t.name.as_str()).collect();
    match names.as_slice() {
        [] => "The solo is off. Everything can be heard again (except what is muted).".to_string(),
        [one] => format!("Only {one} can be heard. Click S again to hear everything."),
        [rest @ .., last] => format!("Only {} and {last} can be heard.", rest.join(", ")),
    }
}

impl St {
    /// A band row's pan and Effects, in the same columns as a track's: the Effects menu lists the blocks on that
    /// part (its chain in Blocks), each with an on/off tick like its card's On button. Band parts send nowhere, so
    /// the sends' room stays empty and Effects lines up under the tracks' Effects.
    fn band_extras(&mut self, ui: &mut Ui, c: Cols, view: &View, target: &str) {
        // Pan, as on a track's row: drag sideways, double-click for the middle.
        let now = if target == "drums" { Some(view.drums_pan) } else { SOURCES.iter().position(|x| *x == target).and_then(|i| view.pans.get(i).copied()) };
        match now {
            Some(now) => {
                let mut moved = None;
                cell(ui, c.pan, |ui| moved = held_pan(ui, c.pan, &format!("lane-{target}-pan"), now));
                if let Some(p) = moved.filter(|p| (p - now).abs() > 0.001) {
                    let name = the_lane(view, target);
                    let t = target.to_string();
                    self.mix_change(format!("where {name} sits"), move |me| {
                        if let Some(v) = me.view.as_mut() {
                            if t == "drums" {
                                v.drums_pan = p;
                            } else if let Some(i) = SOURCES.iter().position(|x| *x == t) {
                                v.pans[i] = p;
                            }
                        }
                        me.push_levels();
                        me.call_quiet("set_mix", json!({ "target": t, "pan": p }));
                    });
                    self.say(format!("{} sits {} now. Undo puts it back.", song::cap_first(&name), pan_words(p)), false);
                }
            }
            None => blank(ui, c.pan),
        }
        self.band_fx_cell(ui, c, view, target);
    }

    /// The extras cell of a band part or Everything: its Effects menu where every track row has its own.
    fn band_fx_cell(&mut self, ui: &mut Ui, c: Cols, view: &View, target: &str) {
        if c.extra <= 0.0 {
            return;
        }
        cell(ui, c.extra, |ui| {
            if !c.one {
                // An empty cell still takes a gap after it: skip only when there are sends to line up under.
                let skip = if c.inline { c.extra - button_w(ui, "Effects") - GAP } else { button_w(ui, "Sends") };
                if skip > 0.5 {
                    blank(ui, skip);
                }
            }
            self.band_effects(ui, c.one, view, target);
        });
    }

    /// The Effects menu (More when `one`) of a band part or Everything: the blocks on its chain, each with an
    /// on/off tick like its card's On button, and a way to open Blocks.
    fn band_effects(&mut self, ui: &mut Ui, one: bool, view: &View, target: &str) {
        let Some(ci) = view.chains.iter().position(|ch| ch.target == target) else {
            return;
        };
        let blocks = view.chains[ci].blocks.clone();
        let name = the_lane(view, target);
        let lit = blocks.iter().any(|b| !self.bypassed.contains(&b.id)) && !self.dry;
        let tip = if blocks.is_empty() {
            format!("No blocks on {name} yet.")
        } else {
            blocks.iter().map(|b| format!("{}: {}", b.name, if self.bypassed.contains(&b.id) || self.dry { "off" } else { "on" })).collect::<Vec<_>>().join("\n")
        };
        let mut flip: Option<(usize, bool)> = None;
        let mut open_blocks = false;
        let menu = |ui: &mut Ui, flip: &mut Option<(usize, bool)>, open_blocks: &mut bool, bypassed: &std::collections::BTreeSet<String>, dry: bool| {
            ui.label(RichText::new("Effects").small().weak());
            if blocks.is_empty() {
                ui.label(RichText::new(format!("No blocks on {name} yet.")).weak());
            }
            for (bi, b) in blocks.iter().enumerate() {
                let mut on = !bypassed.contains(&b.id);
                let r = ui.add_enabled(!dry, egui::Checkbox::new(&mut on, &b.name)).on_hover_text(format!("Switches {} off to hear the difference. Not saved.", b.name));
                if r.changed() {
                    *flip = Some((bi, on));
                }
            }
            ui.separator();
            if ui.button(if blocks.is_empty() { "Add one in Blocks" } else { "Open in Blocks" }).clicked() {
                *open_blocks = true;
                ui.close();
            }
        };
        let bypassed = self.bypassed.clone();
        let dry = self.dry;
        menu_lit(ui, if one { "More" } else { "Effects" }, lit, |ui| menu(ui, &mut flip, &mut open_blocks, &bypassed, dry)).on_hover_text(tip);
        if let Some((bi, on)) = flip {
            let b = blocks[bi].clone();
            self.set_block_on(ci, bi, &b, on);
            self.say(format!("{} on {name} is {} (just to listen; not saved).", b.name, if on { "on" } else { "off" }), false);
        }
        if open_blocks {
            self.want_panel = Some(Tab::Blocks);
        }
    }
}

/// The band solo after part `s` goes in (`on`) or out, as the comma list `set_mix` takes, and what can be heard then
/// ("Only Drums and Low end can be heard."), free tracks soloed included.
fn band_solo_after(view: &View, s: &str, on: bool) -> (String, String) {
    let mut list: Vec<String> = render::mix::solo_list(&view.solo).into_iter().map(String::from).filter(|x| x != s).collect();
    if on {
        list.push(s.to_string());
    }
    let mut names: Vec<String> = list.iter().map(|x| the_lane(view, x)).collect();
    names.extend(view.tracks.as_ref().map(|t| t.tracks.iter().filter(|t| t.solo).map(|t| t.name.clone()).collect::<Vec<_>>()).unwrap_or_default());
    let said = match names.as_slice() {
        [] => after_solo_text(view),
        [one] => format!("Only {one} can be heard. Click S again to hear everything."),
        [rest @ .., last] => format!("Only {} and {last} can be heard.", rest.join(", ")),
    };
    (list.join(","), said)
}
