//! Changing one of the person's recorded takes from the Song timeline: where it
//! starts, how long it plays, how loud, which instrument it counts as, a copy
//! in another part of the song, or taking it off. Every change goes through
//! the same tools an agent uses, and Undo takes it back.

use super::St;
use super::jam::LANES;
use egui::{RichText, Ui};
use serde_json::json;

/// What the window shows; kept in egui's memory so `St` needs no new fields.
#[derive(Clone, Default)]
struct TakeEdit {
    open: bool,
    section: String,
    take: String,
    /// The song version the values below were read from.
    made_for: Option<u64>,
    found: Option<::song::Take>,
    bars: u32,
    /// Every other part of the song, for "Copy to".
    others: Vec<String>,
    // The values being edited.
    at: f64,
    len: f64,
    skip: f64,
    level: f32,
}

fn id() -> egui::Id {
    egui::Id::new("take-edit")
}

/// What a take is called on screen.
fn what(lane: &str) -> &'static str {
    match lane {
        "voice" => "singing",
        "lead" => "lead",
        "bass" => "bass",
        "keys" => "keys",
        _ => "guitar",
    }
}

/// Whether a take is open in its panel.
pub(super) fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<TakeEdit>(id())).is_some_and(|e| e.open)
}

/// The person closed the panel.
pub(super) fn close(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<TakeEdit>(id()));
}

impl St {
    /// The panel's name: "Your guitar in Verse".
    pub(super) fn take_title(&self) -> String {
        // Read without a context: the panel keeps its own copy of the title each frame.
        self.take_name.clone().unwrap_or_else(|| "Your take".into())
    }

    /// Opens the panel for one take.
    pub(super) fn take_open(&mut self, ctx: &egui::Context, section: &str, take: &str) {
        let e = TakeEdit { open: true, section: section.to_string(), take: take.to_string(), ..Default::default() };
        ctx.data_mut(|d| d.insert_temp(id(), e));
    }

    /// The panel itself.
    pub(super) fn take_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(mut e) = ctx.data(|d| d.get_temp::<TakeEdit>(id())) else { return };
        if !e.open {
            return;
        }
        let Some(view) = self.view.clone() else { return };
        let rev = view.song.as_ref().map(|s| s.rev).unwrap_or(0);
        if e.made_for != Some(rev) {
            // Read the take again whenever the song changes (also after Undo).
            e.made_for = Some(rev);
            e.found = None;
            if let Ok(Some(song)) = ::song::store::load(&self.project) {
                if let Some(sec) = song.section(&e.section) {
                    e.bars = sec.bars;
                    e.found = sec.takes.iter().find(|t| t.id == e.take).cloned();
                    e.others = song.sections.iter().map(|s| s.id.clone()).filter(|s| *s != e.section).collect();
                }
            }
            if let Some(t) = &e.found {
                e.at = t.at_bar + 1.0;
                e.len = t.len_bars.unwrap_or((e.bars as f64 - t.at_bar).max(0.25));
                e.skip = t.src_start_s;
                e.level = t.gain_db;
            }
        }
        let Some(t) = e.found.clone() else {
            // The take is gone (taken off, or the song was undone past it).
            e.open = false;
            ctx.data_mut(|d| d.insert_temp(id(), e));
            ctx.request_repaint();
            return;
        };
        let title = Self::section_title(&view, &e.section);
        let name = what(&t.lane);
        let (sec, take) = (e.section.clone(), e.take.clone());
        self.take_name = Some(format!("Your {name} in {}", title.trim_matches('"')));
        let busy = self.busy();
        egui::ScrollArea::vertical().id_salt("take-edit").auto_shrink([false, false]).show(ui, |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                egui::Grid::new("take-edit-grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Instrument").on_hover_text("Which instrument this recording counts as: it gets that row in the Mixer and that row's blocks.");
                    let mut lane = LANES.iter().position(|l| l.0 == t.lane).unwrap_or(0);
                    let was = lane;
                    egui::ComboBox::from_id_salt("take-edit-lane").selected_text(LANES[lane].1).show_ui(ui, |ui| {
                        for (i, l) in LANES.iter().enumerate() {
                            ui.selectable_value(&mut lane, i, l.1);
                        }
                    });
                    if lane != was {
                        let to = LANES[lane].0;
                        self.call_undo("set_take", json!({"section": sec, "take": take, "lane": to}), format!("Your {name} now counts as {}: it has that row in the Mixer and its blocks.", what(to)), None);
                    }
                    ui.end_row();

                    ui.label("Starts at");
                    let r = ui
                        .add(egui::DragValue::new(&mut e.at).update_while_editing(false).range(1.0..=(e.bars.max(1) as f64 + 0.75)).speed(0.03).custom_formatter(|v, _| bar_words(v)).custom_parser(bar_parse))
                        .on_hover_text("Where in the part it comes in. Drag, or click it and type a bar, or a bar and a beat (\"2 3\").");
                    if r.drag_stopped() || r.lost_focus() {
                        e.at = (e.at * 4.0).round() / 4.0;
                    }
                    if (r.drag_stopped() || r.lost_focus()) && (e.at - 1.0 - t.at_bar).abs() > 0.004 {
                        self.call_undo("set_take", json!({"section": sec, "take": take, "at_bar": e.at - 1.0}), format!("Your {name} now starts at {} of {title}.", bar_words(e.at)), None);
                    }
                    ui.end_row();

                    ui.label("Plays for");
                    ui.horizontal(|ui| {
                        let r = ui.add(egui::DragValue::new(&mut e.len).update_while_editing(false).range(0.25..=256.0).speed(0.03).custom_formatter(|v, _| bars_words(v))).on_hover_text("How much of it is heard before it stops (or, when it repeats, how long the repeating goes on). It changes a beat at a time.");
                        if r.drag_stopped() || r.lost_focus() {
                            e.len = ((e.len * 4.0).round() / 4.0).max(0.25);
                        }
                        let now = t.len_bars.unwrap_or((e.bars as f64 - t.at_bar).max(0.25));
                        if (r.drag_stopped() || r.lost_focus()) && (e.len - now).abs() > 0.004 {
                            self.call_undo("set_take", json!({"section": sec, "take": take, "len_bars": e.len}), format!("Your {name} now plays for {}.", bars_words(e.len)), None);
                        }
                    });
                    ui.end_row();

                    ui.label("Repeats");
                    let mut looped = t.looped;
                    if ui.checkbox(&mut looped, "again and again, as a loop of whole bars").changed() {
                        let say = if looped { format!("Your {name} now repeats until the part ends (or for as long as \"Plays for\" says).") } else { format!("Your {name} now plays once.") };
                        self.call_undo("set_take", json!({"section": sec, "take": take, "looped": looped}), say, None);
                    }
                    ui.end_row();

                    ui.label("Leaves out");
                    ui.horizontal(|ui| {
                        let r = ui.add(egui::DragValue::new(&mut e.skip).update_while_editing(false).range(0.0..=600.0).speed(0.01).fixed_decimals(2).suffix(" seconds")).on_hover_text("Leaves out the start of the recording, for example a count-in or a fumbled first note.");
                        ui.label(RichText::new("from the start of the recording").weak());
                        if (r.drag_stopped() || r.lost_focus()) && (e.skip - t.src_start_s).abs() > 0.004 {
                            self.call_undo("set_take", json!({"section": sec, "take": take, "src_start_s": e.skip}), if e.skip < 0.005 { format!("Your {name} plays from the very start of the recording again.") } else { format!("Your {name} now leaves out the first {:.2} seconds of the recording.", e.skip) }, None);
                        }
                    });
                    ui.end_row();

                    ui.label("Loudness");
                    let r = ui
                        .add(egui::Slider::new(&mut e.level, -24.0..=12.0).custom_formatter(|v, _| if v.abs() < 0.05 { "as recorded".to_string() } else { format!("{v:+.1} dB") }).custom_parser(|t| t.trim().trim_end_matches("dB").trim().trim_start_matches('+').parse::<f64>().ok().or(Some(0.0))))
                        .on_hover_text("How loud this one take is, against how it was recorded: right is louder, left is quieter (in dB). The Mixer sets the level of the whole row.");
                    if (r.drag_stopped() || r.lost_focus()) && (e.level - t.gain_db).abs() > 0.05 {
                        let say = if e.level.abs() < 0.05 { format!("Your {name} is back at the loudness it was recorded at.") } else if e.level > 0.0 { format!("Your {name} is now louder than it was recorded ({:+.1}).", e.level) } else { format!("Your {name} is now quieter than it was recorded ({:+.1}).", e.level) };
                        self.call_undo("set_take", json!({"section": sec, "take": take, "gain_db": e.level}), say, None);
                    }
                    ui.end_row();
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if !e.others.is_empty() {
                        ui.menu_button("Copy to another part", |ui| {
                            for other in e.others.clone() {
                                let other_title = Self::section_title(&view, &other);
                                if ui.button(other_title.trim_matches('"')).clicked() {
                                    let copy = format!("{take}-in-{other}");
                                    let mut a = json!({"section": other, "take": copy, "file": t.file, "lane": t.lane, "at_bar": 0.0, "src_start_s": t.src_start_s, "looped": t.looped, "gain_db": t.gain_db, "name": t.name});
                                    if let Some(l) = t.len_bars {
                                        a["len_bars"] = json!(l);
                                    }
                                    self.call_undo("set_take", a, format!("Copied your {name} to {other_title}. It starts at that part's first beat."), None);
                                    ui.close();
                                }
                            }
                        })
                        .response
                        .on_hover_text("Puts the same recording into another part of the song as well.");
                    }
                    if ui.button("Record it again").on_hover_text("Loops this part so you can play it again. Press K when you have it: the new take replaces this one (Undo brings this one back).").clicked() {
                        self.record_again(&sec, &take, &t.lane);
                        self.say(format!("Looping {title}. Play your {name} again and press K: it replaces the old take (Undo brings it back)."), false);
                        e.open = false;
                    }
                    if ui.button("Take off").on_hover_text("Takes this recording out of this part. The recording itself stays in the project.").clicked() {
                        self.call_undo("remove_from_song", json!({"section": sec, "take": take}), format!("Took your {name} off {title}."), None);
                        e.open = false;
                    }
                });
            });
        });
        if !e.open {
            ctx.request_repaint();
        }
        ctx.data_mut(|d| d.insert_temp(id(), e));
    }
}

/// "bar 2" or "bar 2, beat 3": a place in a part, counted from 1, in quarter bars.
fn bar_words(v: f64) -> String {
    let q = (v * 4.0).round() as i64;
    let (bar, beat) = (q.div_euclid(4), q.rem_euclid(4));
    if beat == 0 { format!("bar {bar}") } else { format!("bar {bar}, beat {}", beat + 1) }
}

/// Reads "2", "2.5", "bar 2" or "2 3" (bar, then beat) back into that place.
fn bar_parse(text: &str) -> Option<f64> {
    let nums: Vec<f64> = text.split(|c: char| !(c.is_ascii_digit() || c == '.')).filter(|w| !w.is_empty()).filter_map(|w| w.parse().ok()).collect();
    match nums.as_slice() {
        [bar] => Some(*bar),
        [bar, beat, ..] => Some(bar.floor() + ((beat - 1.0).clamp(0.0, 3.0)) / 4.0),
        _ => None,
    }
}

/// "4 bars", "1 bar", "2.5 bars".
fn bars_words(v: f64) -> String {
    let q = (v * 4.0).round() / 4.0;
    let n = if (q - q.round()).abs() < 1e-6 { format!("{}", q.round() as i64) } else { format!("{q}") };
    if (q - 1.0).abs() < 1e-6 { format!("{n} bar") } else { format!("{n} bars") }
}

impl St {
    /// Loops a part, turns Listen on and plays, so the next K replaces `take` there with what he plays.
    pub(crate) fn record_again(&mut self, sec: &str, take: &str, lane: &str) {
        self.jam.lane = super::jam::LANES.iter().position(|l| l.0 == lane).unwrap_or(0);
        self.jam.replace_take = Some((sec.to_string(), take.to_string()));
        if self.view.as_ref().and_then(|v| v.section.clone()).as_deref() != Some(sec) {
            self.select(Some(sec.to_string()));
        }
        if !self.listening() {
            self.listen_switch(true);
        }
        if !self.playing {
            self.toggle_play();
        }
        let word = if lane == "voice" { "singing" } else { lane };
        self.say(format!("Looping {}. Play your {word} again and press K: it replaces the old take (Undo brings it back).", crate::builder::part_title(sec)), false);
    }
}
