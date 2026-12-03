//! The part editor: one part of the song, lane by lane. Each lane shows its notes on a piano roll that can
//! be edited in place (drag to move, drag the right edge to change the length, double-click to add or
//! delete, Delete removes what is selected, arrows move it). A lane that plays a pattern over the chords
//! is written out note by note the first time one of its notes is changed, so the change stays.

use super::St;
use crate::builder::{LanePlay, SecView, SongView, View};
use crate::widgets::{BRAND, target_colour};
use egui::{Color32, CursorIcon, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;
use song::{TPQ, WNote};

/// A sixteenth note, in ticks: what positions and lengths snap to.
const SNAP: u64 = TPQ / 4;

/// What is being edited in a lane until the song catches up with it.
#[derive(Clone, Default)]
struct Buf {
    /// The song version the notes were taken from.
    rev: u64,
    /// The notes were sent and the song has not caught up yet.
    sent: bool,
    notes: Vec<WNote>,
    sel: Vec<bool>,
    /// The length a new note gets.
    new_len: u64,
    /// Where a typed chord goes in, in ticks (the line in the roll).
    place: Option<u64>,
    /// The selection is a chord just typed in: Up and Down try its other voicings.
    fresh: bool,
}

/// A drag in progress.
#[derive(Clone)]
enum Drag {
    Move { from: Pos2, orig: Vec<WNote>, changed: bool },
    Size { from: Pos2, orig: Vec<WNote>, changed: bool },
    Box { from: Pos2, to: Pos2, add: bool, before: Vec<bool> },
}

fn lane_name(lane: &str) -> &'static str {
    match lane {
        "drums" => "Drums",
        "bass" => "Bass",
        "guitar" => "Guitar",
        "keys" => "Keys",
        "lead" => "Lead",
        "takes" => "Your takes",
        _ => "Other",
    }
}

fn note_name(key: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", N[key as usize % 12], key as i32 / 12 - 1)
}

/// Where a lane's notes usually sit, when it has none to go by.
fn default_range(lane: &str) -> (u8, u8) {
    match lane {
        "bass" => (28, 55),
        "guitar" => (40, 76),
        "keys" => (48, 84),
        _ => (55, 91),
    }
}

impl St {
    /// What a part is called in a sentence: "Idea A" or "\"chorus\"".
    pub(crate) fn part_name(&self, id: &str) -> String {
        match self.view.as_ref() {
            Some(v) => {
                let t = Self::section_title(v, id);
                if let Some(rest) = t.strip_prefix("idea ") { format!("Idea {rest}") } else { t }
            }
            None => crate::builder::part_title(id),
        }
    }

    /// The part editor under a part's timeline: its basics, then one lane at a time.
    pub(super) fn part_editor(&mut self, ui: &mut Ui, view: &View, song: &SongView, sec: &SecView, idea: bool) {
        let id = sec.id.clone();
        self.part_basics(ui, sec, idea);
        // The lanes this part has.
        // One entry per take: the song view lists a take each time its part plays.
        let mut takes: Vec<(String, String)> = Vec::new();
        for t in song.take_ids.iter().filter(|(s, _)| *s == id) {
            if !takes.contains(t) {
                takes.push(t.clone());
            }
        }
        let mut lanes: Vec<&str> = vec![];
        if sec.drums {
            lanes.push("drums");
        }
        for p in &sec.play {
            lanes.push(match p.lane.as_str() {
                "bass" => "bass",
                "guitar" => "guitar",
                "keys" => "keys",
                _ => "lead",
            });
        }
        if !takes.is_empty() {
            lanes.push("takes");
        }
        let lane_key = egui::Id::new(("part-lane", id.as_str()));
        let want_key = egui::Id::new(("part-lane-want", id.as_str()));
        let mut pick: String = ui.data(|d| d.get_temp::<String>(lane_key)).unwrap_or_default();
        // A part just added: show it as soon as it is there.
        if let Some(w) = ui.data(|d| d.get_temp::<String>(want_key)) {
            if lanes.contains(&w.as_str()) {
                pick = w;
                ui.data_mut(|d| d.remove::<String>(want_key));
            }
        }
        if !lanes.contains(&pick.as_str()) {
            pick = lanes.iter().find(|l| **l != "drums").or(lanes.first()).map(|s| s.to_string()).unwrap_or_default();
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Edit").weak());
            for l in &lanes {
                let mut text = lane_name(l).to_string();
                if let Some(p) = sec.play.iter().find(|p| p.lane == *l) {
                    if !p.instrument.is_empty() && super::song::inst_title(&p.instrument).to_lowercase() != *l {
                        text = format!("{text} · {}", super::song::inst_title(&p.instrument));
                    }
                }
                if *l == "takes" {
                    text = format!("Your takes ({})", takes.len());
                }
                let c = if *l == "takes" { BRAND } else { target_colour(if *l == "drums" { "snare" } else { l }) };
                if ui.add(egui::Button::new(RichText::new(text).color(c)).selected(pick == *l)).clicked() {
                    pick = l.to_string();
                }
            }
            // Parts this one does not have yet.
            let missing: Vec<&str> = ["bass", "guitar", "keys", "lead"].into_iter().filter(|l| !lanes.contains(l)).collect();
            if !missing.is_empty() {
                ui.menu_button("+ Add a part", |ui| {
                    for l in missing {
                        if ui.button(lane_name(l)).clicked() {
                            let name = self.part_name(&id);
                            let (tool, args, say) = match l {
                                "bass" => ("set_bass", json!({"section": id, "style": "root8"}), format!("{name}: a bass part plays the root of each chord.")),
                                "guitar" => ("set_part", json!({"section": id, "part": "guitar", "comp": "strum8"}), format!("{name}: a guitar part strums the chords.")),
                                "keys" => ("set_part", json!({"section": id, "part": "keys", "comp": "held"}), format!("{name}: a keys part holds the chords.")),
                                _ => ("set_part", json!({"section": id, "part": "lead", "notes": [{"at": 0, "len": TPQ, "key": 64, "vel": 90}]}), format!("{name}: a lead part with one note to start from. Double-click on its roll to add more.")),
                            };
                            self.call_undo(tool, args, say, Some(id.clone()));
                            ui.data_mut(|d| d.insert_temp(want_key, l.to_string()));
                            ui.close();
                        }
                    }
                });
            }
        });
        ui.data_mut(|d| d.insert_temp(lane_key, pick.clone()));
        match pick.as_str() {
            "" => {
                ui.label(RichText::new("This part has nothing to edit yet. Add a part above, or play over it and press K.").weak());
            }
            "drums" => self.part_drums(ui, view, &id),
            "takes" => self.part_takes(ui, &id, song, &takes),
            lane => {
                if let Some(p) = sec.play.iter().find(|p| p.lane == lane).cloned() {
                    self.lane_header(ui, sec, &p);
                    self.roll(ui, view, song, sec, &p);
                }
            }
        }
    }

    /// Chords, tempo and length.
    fn part_basics(&mut self, ui: &mut Ui, sec: &SecView, idea: bool) {
        let id = sec.id.clone();
        let name = self.part_name(&id);
        let then_loop = Some(id.clone());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Length").weak());
            for n in [2u32, 4, 8, 16] {
                if ui.selectable_label(sec.bars == n, format!("{n}")).on_hover_text(format!("{n} bars")).clicked() && sec.bars != n {
                    self.call_undo("set_section", json!({"section": id, "bars": n}), format!("{name} is now {n} bars long."), then_loop.clone());
                }
            }
            let key = egui::Id::new(("part-bars", id.as_str()));
            let mut bars: u32 = ui.data(|d| d.get_temp(key)).unwrap_or(sec.bars);
            let r = ui.add(egui::DragValue::new(&mut bars).update_while_editing(false).range(1..=64).suffix(" bars")).on_hover_text("Any length: drag or type a number of bars.");
            if r.changed() {
                ui.data_mut(|d| d.insert_temp(key, bars));
            }
            if (r.drag_stopped() || r.lost_focus()) && bars != sec.bars {
                self.call_undo("set_section", json!({"section": id, "bars": bars}), format!("{name} is now {bars} bars long."), then_loop.clone());
            }
            if !r.dragged() && !r.has_focus() {
                ui.data_mut(|d| d.remove::<u32>(key));
            }
            ui.separator();
            ui.label(RichText::new("Tempo").weak());
            let tkey = egui::Id::new(("part-tempo", id.as_str()));
            let mut tempo: f64 = ui.data(|d| d.get_temp(tkey)).unwrap_or(sec.tempo);
            let r = ui.add(egui::DragValue::new(&mut tempo).update_while_editing(false).range(40.0..=260.0).speed(0.5).fixed_decimals(0).suffix(" bpm")).on_hover_text("This part's own tempo. Drag, or click it and type a number.");
            if r.changed() {
                ui.data_mut(|d| d.insert_temp(tkey, tempo));
            }
            if (r.drag_stopped() || r.lost_focus()) && (tempo - sec.tempo).abs() > 0.4 {
                let t = tempo.round();
                self.call_undo("set_section", json!({"section": id, "tempo": t}), format!("{name} now plays at {t:.0} bpm."), then_loop.clone());
            }
            if !r.dragged() && !r.has_focus() {
                ui.data_mut(|d| d.remove::<f64>(tkey));
            }
            // How the bar is counted. The bottom number comes back from quarters per bar (6/8 is 3 quarters).
            let below = if sec.bar_q > 0.0 { (4.0 * sec.beats as f64 / sec.bar_q).round() as u32 } else { 4 };
            let now = format!("{}/{}", sec.beats, below);
            const COUNTS: [(&str, &str); 5] = [("4/4", "4 beats"), ("3/4", "3 beats, a waltz"), ("6/8", "6/8, a rolling 1-2-3 4-5-6"), ("12/8", "12/8, a slow shuffle"), ("5/4", "5 beats")];
            let shown = COUNTS.iter().find(|c| c.0 == now).map(|c| c.1.split(',').next().unwrap_or(c.1).to_string()).unwrap_or(now.clone());
            egui::ComboBox::from_id_salt(("part-meter", id.as_str())).selected_text(shown).show_ui(ui, |ui| {
                for (m, words) in COUNTS {
                    if ui.selectable_label(m == now, words).clicked() && m != now {
                        self.call_undo("set_section", json!({"section": id, "meter": m}), format!("{name} is in {m} now."), then_loop.clone());
                    }
                }
            })
            .response
            .on_hover_text("How many beats make one bar of this part.");
            if let Some(now) = sec.energy {
                ui.separator();
                ui.label(RichText::new("Energy").weak()).on_hover_text("How hard the band plays this part. Make a last chorus Big, or a verse Quiet.");
                let busy = self.busy();
                for (i, word) in crate::builder::ENERGY.iter().enumerate() {
                    let hint = match i {
                        0 => "Softer drums with no crash, a simpler bass.",
                        1 => "The drums and bass as they usually play.",
                        _ => "Harder drums with a crash and a fill, a busier bass. Good for a last chorus.",
                    };
                    if ui.add_enabled(!busy, egui::Button::new(*word).selected(now as usize == i)).on_hover_text(hint).clicked()
                        && now as usize != i
                        && self.builder.jobs.send(crate::builder::Job::Energy { section: id.clone(), level: i as u8 }).is_ok()
                    {
                        self.busy += 1;
                        self.say(format!("Making {name} {}…", word.to_lowercase()), false);
                    }
                }
            }
        {
            let _ = idea;
            ui.separator();
            {
                ui.label(RichText::new("Chords").weak());
let current = sec.chords.clone();
                let width = (ui.available_size_before_wrap().x - 8.0).clamp(180.0, 520.0);
                if let Some(chords) = self.chords_field(ui, format!("part:{id}"), &id, &current, width, false) {
                    let takes = self.view.as_ref().and_then(|v| v.song.as_ref()).map(|s| s.take_ids.iter().any(|(sid, _)| *sid == id)).unwrap_or(false);
                    let say = super::jam::chords_said(&name, &chords, sec.bars, &super::jam::chord_followers(sec), takes);
                    self.call_undo("set_section", json!({"section": id, "chords": chords}), say, then_loop.clone())
                }
                self.chords_note(ui, &format!("part:{id}"), &id, &current, sec.bars as u32);
            }
        }
        });
    }

    /// The sound and the pattern of a lane, and taking it out.
    fn lane_header(&mut self, ui: &mut Ui, sec: &SecView, p: &LanePlay) {
        let id = sec.id.clone();
        let name = self.part_name(&id);
        let then_loop = Some(id.clone());
        let lane = p.lane.clone();
        ui.horizontal_wrapped(|ui| {
            self.everywhere_button(ui, &id, &lane);
            if lane != "bass" {
                ui.label(RichText::new("Sound").weak());
                let list = super::song::lane_instruments(&lane, &self.project);
                let label_of = |n: &str| list.iter().find(|(m, _)| m == n).map(|(m, a)| super::song::sound_label(m, a)).unwrap_or_else(|| super::song::inst_title(n));
                let current = label_of(&p.instrument);
                egui::ComboBox::from_id_salt(("roll-sound", id.as_str(), lane.as_str())).selected_text(current.clone()).height(1000.0).show_ui(ui, |ui| {
                    let mut own_done = false;
                    for (n, about) in &list {
                        if !own_done && !n.starts_with("custom:") {
                            own_done = true;
                            if list.iter().any(|(m, _)| m.starts_with("custom:")) {
                                ui.separator();
                            }
                        }
                        let (n, about) = (n.clone(), about.clone());
                        if ui.selectable_label(n == p.instrument, super::song::sound_label(&n, &about)).on_hover_text(about).clicked() && n != p.instrument {
                            let old = current.clone();
                            let new = label_of(&n);
                            self.call_with("set_part", json!({"section": id, "part": lane, "instrument": n}), super::Pending { say: Some(format!("{name}: the {lane} part is now played on {}.", new.to_lowercase())), undo: Some((format!("the sound of the {lane} in {name} (back to {})", old.to_lowercase()), then_loop.clone())) });
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new(format!("A sound that is not here? Ask your agent, e.g.\n\"make a soft, bell-like {lane} sound for {name}\".\nIt shows up at the top of this list.")).weak().small());
                });
                // A sound made for this project that nobody has kept yet: keep it, or drop it.
                if let Some(cid) = p.instrument.strip_prefix("custom:") {
                    if let Some(e) = inst::faust::entry(&self.project, cid).filter(|e| e.draft()) {
                        let sname = e.manifest.name.clone();
                        if ui.add(egui::Button::new(RichText::new("Keep this sound").color(Color32::from_gray(20))).fill(BRAND)).on_hover_text("It is new. Keep it and it stays in this project's Sound lists.").clicked() {
                            let draft = self.view.as_ref().is_some_and(|v| v.song_draft.is_some());
                            let extra = if draft { " The song change that put it on this part is still a draft: \"Keep song changes\" at the top keeps that too." } else { "" };
                            self.call_say("accept_instrument", json!({"id": cid}), format!("Kept the sound \"{sname}\". It is in every part's Sound list now.{extra}"));
                        }
                        if ui.button("Discard it").on_hover_text("Throws the new sound away; this part goes back to its usual sound.").clicked() {
                            let usual = match lane.as_str() { "guitar" => "guitar", "keys" => "keys", _ => "lead" };
                            self.call_say("set_part", json!({"section": id, "part": lane, "instrument": usual}), format!("{name}: the {lane} is back on {}.", super::song::inst_title(usual).to_lowercase()));
                            self.call_say("reject_instrument", json!({"id": cid}), format!("Discarded the sound \"{sname}\"."));
                        }
                    }
                }
            }
            ui.label(RichText::new("Plays").weak());
            let written = !p.written.is_empty();
            if lane == "bass" {
                let styles: Vec<_> = band::bass::builtin_styles().into_iter().filter(|st| !["3/4", "6/8", "4/4", "5/4", "7/8"].iter().any(|m| st.label.contains(m) && !m.starts_with(&sec.beats.to_string()))).collect();
                let short = |label: &str| super::jam::bass_name(label).to_string();
                let now = if written {
                    "Your written notes".to_string()
                } else if p.follow_kick {
                    "With the kick drum".to_string()
                } else {
                    styles.iter().find(|st| Some(&st.name) == p.pattern.as_ref()).map(|st| short(&st.label)).unwrap_or_else(|| "Steady".into())
                };
                // Energy plays the same style simpler or busier: say so, so the bass is not named two ways.
                let now = match (written, sec.energy) {
                    (false, Some(0)) => format!("{now}, simpler"),
                    (false, Some(2)) => format!("{now}, busier"),
                    _ => now,
                };
                egui::ComboBox::from_id_salt(("roll-bass", id.as_str())).selected_text(now).height(1000.0).show_ui(ui, |ui| {
                    if ui.selectable_label(!written && p.follow_kick, "With the kick drum").on_hover_text("Plays the chord roots in the kick drum's rhythm, so bass and kick hit together.").clicked() {
                        self.call_undo("set_bass", json!({"section": id, "follow_kick": true, "notes": []}), format!("{name}: the bass now plays with the kick drum."), then_loop.clone());
                    }
                    for st in &styles {
                        let on = !written && !p.follow_kick && p.pattern.as_ref() == Some(&st.name);
                        if ui.selectable_label(on, short(&st.label)).on_hover_text(&st.label).clicked() && !on {
                            self.call_undo("set_bass", json!({"section": id, "style": st.name, "follow_kick": false, "notes": []}), format!("{name}: the bass now plays \"{}\".", short(&st.label)), then_loop.clone());
                        }
                    }
                    if written {
                        let _ = ui.selectable_label(true, "Your written notes");
                    }
                });
            } else {
                let now = if written {
                    "Your written notes".to_string()
                } else {
                    p.pattern.as_deref().map(comp_title).unwrap_or_else(|| "Its usual pattern".into())
                };
                egui::ComboBox::from_id_salt(("roll-comp", id.as_str(), lane.as_str())).selected_text(now).height(1000.0).show_ui(ui, |ui| {
                    for (c, about) in song::model::COMPS {
                        let on = !written && p.pattern.as_deref() == Some(c);
                        if ui.selectable_label(on, comp_title(c)).on_hover_text(about).clicked() && !on {
                            self.call_undo("set_part", json!({"section": id, "part": lane, "comp": c, "notes": []}), format!("{name}: the {lane} now {} {}.", plays(&lane), comp_title(c).to_lowercase()), then_loop.clone());
                        }
                    }
                    if written {
                        let _ = ui.selectable_label(true, "Your written notes");
                    }
                });
            }
            if written {
                ui.label(RichText::new("written note by note").weak().small()).on_hover_text("Pick a pattern to go back to playing over the chords.");
            }
            ui.separator();
            if ui.button("Take this part out").on_hover_text(format!("Removes the {lane} from this part. Undo brings it back.")).clicked() {
                self.call_undo("remove_from_song", json!({"section": id, "part": lane}), format!("{name}: the {lane} is out. Undo brings it back."), then_loop.clone());
            }
        });
    }

    /// The notes of one lane, editable.
    fn roll(&mut self, ui: &mut Ui, view: &View, song: &SongView, sec: &SecView, p: &LanePlay) {
        let id = sec.id.clone();
        let lane = p.lane.clone();
        let bar_t = (sec.bar_q * TPQ as f64).round() as u64;
        let total_t = bar_t * sec.bars.max(1) as u64;
        let beat_t = (bar_t / sec.beats.max(1) as u64).max(1);
        let rate_t = sec.tempo / 60.0 * TPQ as f64; // ticks per second
        // The notes as the song holds them: written ones exactly, a pattern as it is played.
        let from_song: Vec<WNote> = if !p.written.is_empty() {
            p.written.clone()
        } else {
            song.lanes
                .iter()
                .find(|(l, _)| *l == lane)
                .map(|(_, ev)| {
                    ev.iter()
                        .filter(|e| (e[0] as f64) >= sec.start_s - 0.005 && (e[0] as f64) < sec.start_s + sec.dur_s - 0.005)
                        .map(|e| WNote { at: (((e[0] as f64 - sec.start_s) * rate_t).round().max(0.0) as u64).min(total_t.saturating_sub(1)), len: ((e[1] as f64 * rate_t).round() as u64).max(30), key: e[2] as u8, vel: (e[3] as u8).clamp(1, 127) })
                        .collect()
                })
                .unwrap_or_default()
        };
        let bkey = egui::Id::new(("roll-buf", id.as_str(), lane.as_str()));
        let dkey = egui::Id::new(("roll-drag", id.as_str(), lane.as_str()));
        let mut buf: Buf = ui.data(|d| d.get_temp::<Buf>(bkey)).unwrap_or_default();
        if buf.rev != song.rev || (buf.notes.is_empty() && !from_song.is_empty() && !buf.sent) {
            // The song moved on (or this is the first look): take its notes, keeping the selection where it still fits.
            let keep = buf.sel.clone();
            let (place, fresh, same) = (buf.place, buf.fresh, buf.sel.len() == from_song.len());
            buf = Buf { place, fresh: fresh && same, rev: song.rev, sent: false, sel: (0..from_song.len()).map(|i| keep.get(i).copied().unwrap_or(false) && keep.len() == from_song.len()).collect(), notes: from_song, new_len: if buf.new_len > 0 { buf.new_len } else if lane == "bass" { TPQ } else { TPQ / 2 } };
        }
        buf.sel.resize(buf.notes.len(), false);

        let hint = if p.written.is_empty() {
            "Drag a note to move it, drag its right edge to change its length, double-click to add or remove a note. Changing a note writes this lane out note by note."
        } else {
            "Drag a note to move it, drag its right edge to change its length, double-click to add or remove one. Delete removes the selected notes; the arrow keys move them (Shift: an octave). Hold Alt for free timing."
        };
        // Typing a chord name puts its notes in, selected.
        let fkey = egui::Id::new(("roll-chord", id.as_str(), lane.as_str()));
        let field_id = egui::Id::new(("roll-chord-field", id.as_str(), lane.as_str()));
        let mut chord_text: String = ui.data(|d| d.get_temp::<String>(fkey)).unwrap_or_default();
        let place = buf.place.unwrap_or(0).min(total_t.saturating_sub(SNAP));
        let mut typed: Option<String> = None;
        let mut field_keys = (false, false, false);
        ui.horizontal(|ui| {
            ui.label("Add a chord");
            let r = ui.add(egui::TextEdit::singleline(&mut chord_text).id(field_id).desired_width(150.0).hint_text("G6, Am7, Cmaj7 ..."));
            // Clicking in selects what is there, so typing replaces it (a refused entry is not added to).
            crate::widgets::select_all_on_focus(ui.ctx(), &r, &chord_text);
            if r.has_focus() {
                field_keys = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown), i.modifiers.shift));
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !chord_text.trim().is_empty() {
                typed = Some(std::mem::take(&mut chord_text));
                r.request_focus(); // ready for the next one
            }
            let (bar, beat) = (place / bar_t + 1, (place % bar_t) / beat_t + 1);
            let at = if beat > 1 { format!("goes in at bar {bar}, beat {beat}") } else { format!("goes in at bar {bar}") };
            ui.label(RichText::new(at).weak().small());
            if buf.fresh {
                ui.label(RichText::new("· Up and Down try other voicings, Shift moves it an octave").weak().small());
            } else {
                ui.label(RichText::new("· how to edit notes").weak().small()).on_hover_text(hint);
            }
        })
        .response
        .on_hover_text("Type a chord name and press Enter: its notes come in at the orange line, selected, so you can drag them or stretch them. Several chords at once go in one per bar (\"G Em C D\"), or as you mark the bars (\"C | G Am | F\": two chords share a bar). Click an empty spot in the roll to move the line. Typing a letter A to G over the roll starts a chord too.");
        let mut chord_commit = false;
        // Typed chords also become the part's chords (the band follows them).
        let mut new_chords: Option<(String, String)> = None;
        if let Some(text) = typed {
            // What was typed, as placements, read the same way as the Chords field: with bar lines
            // ("C | G Am | F") each piece between them is one bar (several chords split it evenly); without,
            // each word is a bar. % repeats the bar before; . lets the chord before ring on.
            let text = crate::widgets::chords_by_bar(&text);
            let has_bars = text.contains('|');
            let mut segs: Vec<(u64, u64, song::theory::Chord)> = Vec::new();
            let mut whole_bars: Vec<(usize, String)> = Vec::new();
            let mut mid: Option<(usize, String)> = None;
            let mut shown: Vec<String> = Vec::new();
            let mut bad: Option<String> = None;
            let mut cut = 0usize;
            let mut pct_bars: Vec<usize> = Vec::new();
            if has_bars {
                let start_bar = place / bar_t;
                let mut prev_bar: Option<String> = None;
                for (k, seg) in text.split('|').map(str::trim).filter(|s| !s.is_empty()).enumerate() {
                    let was_pct = seg == "%";
                    let seg = if seg == "%" {
                        match &prev_bar {
                            Some(p) => p.clone(),
                            None => {
                                bad = Some("%".into());
                                break;
                            }
                        }
                    } else {
                        seg.split_whitespace().collect::<Vec<_>>().join(" ")
                    };
                    let b = start_bar + k as u64;
                    if b * bar_t >= total_t {
                        cut += 1;
                        prev_bar = Some(seg);
                        continue;
                    }
                    let words: Vec<&str> = seg.split_whitespace().collect();
                    let n = words.len().max(1) as u64;
                    let bar_end = ((b + 1) * bar_t).min(total_t);
                    let mut open: Option<(u64, song::theory::Chord)> = None;
                    for (i, w) in words.iter().enumerate() {
                        let at = b * bar_t + bar_t * i as u64 / n;
                        if matches!(*w, "." | "-" | "/") {
                            continue;
                        }
                        match song::theory::parse_chord(w) {
                            Ok(c) => {
                                if let Some((a, pc)) = open.take() {
                                    segs.push((a, at, pc));
                                } else if let Some(last) = segs.last_mut().filter(|l| l.1 == b * bar_t) {
                                    // Dots at the start of the bar: the chord before rings on until here.
                                    last.1 = at;
                                }
                                open = Some((at, c));
                            }
                            Err(_) => {
                                bad = Some(w.to_string());
                                break;
                            }
                        }
                    }
                    if bad.is_some() {
                        break;
                    }
                    if let Some((a, pc)) = open.take() {
                        segs.push((a, bar_end, pc));
                    } else if let Some(last) = segs.last_mut().filter(|l| l.1 == b * bar_t) {
                        // A bar of dots: the chord before rings on through it.
                        last.1 = bar_end;
                    }
                    // A bar that only rings on reads as a repeat of the bar before.
                    whole_bars.push((b as usize, seg.clone()));
                    if was_pct {
                        pct_bars.push(b as usize);
                    }
                    shown.push(if was_pct { "%".to_string() } else { seg.clone() });
                    prev_bar = Some(seg);
                }
            } else {
                let mut at = place;
                for w in text.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()) {
                    let c = match song::theory::parse_chord(w) {
                        Ok(c) => c,
                        Err(_) => {
                            bad = Some(w.to_string());
                            break;
                        }
                    };
                    if at >= total_t {
                        cut += 1;
                        continue;
                    }
                    let end = (((at / bar_t) + 1) * bar_t).min(total_t);
                    segs.push((at, end, c));
                    let bar = (at / bar_t) as usize;
                    if at % bar_t == 0 {
                        whole_bars.push((bar, w.to_string()));
                    } else {
                        mid = Some((bar, w.to_string()));
                    }
                    shown.push(w.to_string());
                    at = end;
                }
            }
            let fits = segs.len();
            if bad.is_none() && cut > 0 && fits == 0 {
                bad = Some(String::new());
            }
            if let Some(w) = bad {
                chord_text = text.clone();
                crate::widgets::select_all(ui.ctx(), field_id, &chord_text);
                if w.is_empty() {
                    let bars = (total_t / bar_t.max(1)).max(1);
                    let (bar, beat) = (place / bar_t + 1, (place % bar_t) / beat_t + 1);
                    let from = if beat > 1 { format!("bar {bar}, beat {beat}") } else { format!("bar {bar}") };
                    self.say(format!("Nothing changed: the orange line is at {from}, the end of the part ({bars} bars). Click earlier in the roll to put chords there, or make the part longer with Length."), true);
                } else {
                    self.say(super::jam::chord_refusal(&w), true);
                }
            } else if !segs.is_empty() {
                let notes_before = buf.notes.clone();
                buf.sel.iter_mut().for_each(|x| *x = false);
                let mut prev: Option<Vec<u8>> = None;
                for (at, end, c) in &segs {
                    // The typed chord takes the place of what was there (the pattern, or older notes),
                    // instead of piling on top of it.
                    let mut i = 0;
                    while i < buf.notes.len() {
                        let n = buf.notes[i];
                        if n.at >= *at && n.at < *end && !buf.sel[i] {
                            buf.notes.remove(i);
                            buf.sel.remove(i);
                        } else {
                            if n.at < *at && n.at + n.len > *at && !buf.sel[i] {
                                buf.notes[i].len = at - n.at; // a note held over from before stops here
                            }
                            i += 1;
                        }
                    }
                    let keys = voicing(&lane, c, prev.as_deref());
                    for k in &keys {
                        buf.notes.push(WNote { at: *at, len: end - at, key: *k, vel: 90 });
                        buf.sel.push(true);
                    }
                    prev = Some(keys);
                }
                let last_end = segs.last().map(|x| x.1).unwrap_or(place);
                buf.place = Some(if segs.len() > 1 { place } else { last_end.min(total_t.saturating_sub(SNAP)) });
                buf.fresh = segs.len() == 1;
                chord_commit = true;
                // The same chords, bar by bar, into the part's chords.
                let nbars = sec.bars.max(1) as usize;
                let mut bars = super::song::chord_bars(&sec.chords);
                bars.truncate(nbars);
                // A shorter chord list repeats over the part: spell it out bar by bar first, so a
                // chord typed in one bar changes only that bar.
                if !bars.is_empty() && bars.len() < nbars {
                    let n = bars.len();
                    for i in n..nbars {
                        let b = bars[i % n].clone();
                        bars.push(b);
                    }
                }
                let mut ok = true;
                for (b, t) in &whole_bars {
                    while bars.len() <= *b {
                        bars.push(String::new());
                    }
                    bars[*b] = t.clone();
                }
                if let Some((b, w)) = &mid {
                    while bars.len() <= *b {
                        bars.push(String::new());
                    }
                    let first = bars[*b].split_whitespace().next().unwrap_or("").to_string();
                    if first.is_empty() {
                        ok = false;
                    } else {
                        bars[*b] = format!("{first} {w}");
                    }
                }
                // Bars with nothing yet repeat the bar before; leading empty ones take the first chord.
                let first_full = bars.iter().find(|b| !b.is_empty()).cloned();
                if ok {
                    if let Some(first) = first_full {
                        let mut last = first;
                        for b in bars.iter_mut() {
                            if b.is_empty() {
                                *b = last.clone();
                            } else {
                                last = b.clone();
                            }
                        }
                        // A bar typed as % stays % (as in the Chords fields).
                        let _ = &pct_bars;
                        let text = bars.join(" | ");
                        let mut what = if has_bars { shown.join(" | ") } else { shown.join(" ") };
                        if cut > 0 {
                            what = format!("{what} (only those up to bar {nbars} fit; Length makes the part longer)");
                        }
                        if text != sec.chords || cut > 0 {
                            new_chords = Some((text, what));
                        }
                    }
                }
                // The same chords again: nothing to put in, and no Undo step for it.
                let key = |v: &Vec<WNote>| {
                    let mut k: Vec<(u64, u64, u8, u8)> = v.iter().map(|n| (n.at, n.len, n.key, n.vel)).collect();
                    k.sort_unstable();
                    k
                };
                if new_chords.is_none() && key(&notes_before) == key(&buf.notes) && !p.written.is_empty() {
                    chord_commit = false;
                    self.say("Those chords are already there, so nothing changed.", false);
                }
            }
        }
        if buf.fresh && (field_keys.0 || field_keys.1) {
            revoice(&mut buf, field_keys.0, field_keys.2);
            chord_commit = true;
        }
        ui.data_mut(|d| d.insert_temp(fkey, chord_text.clone()));

        // Fill what is left of the visible panel (it scrolls when that is too little).
        let h = (ui.clip_rect().bottom() - ui.cursor().top() - 6.0).clamp(150.0, 700.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
        let resp = resp.on_hover_cursor(CursorIcon::Default);
        let keys_w = 38.0;
        let area = Rect::from_min_max(pos2(rect.left() + keys_w, rect.top()), rect.max);
        // Pitch range: around the notes, at least two octaves.
        let (mut lo, mut hi) = if buf.notes.is_empty() { default_range(&lane) } else { (buf.notes.iter().map(|n| n.key).min().unwrap_or(48).saturating_sub(3), buf.notes.iter().map(|n| n.key).max().unwrap_or(72).saturating_add(3).min(127)) };
        while hi - lo < 24 {
            lo = lo.saturating_sub(1);
            hi = (hi + 1).min(127);
            if lo == 0 && hi == 127 {
                break;
            }
        }
        let rows = (hi - lo + 1) as f32;
        let row_h = area.height() / rows;
        let px_t = area.width() / total_t as f32;
        let x_of = |t: u64| area.left() + t as f32 * px_t;
        let y_of = |k: u8| area.bottom() - (k.saturating_sub(lo) as f32 + 1.0) * row_h;
        let note_rect = |n: &WNote| Rect::from_min_max(pos2(x_of(n.at), y_of(n.key) + 0.5), pos2(x_of(n.at + n.len).max(x_of(n.at) + 3.0).min(area.right()), y_of(n.key) + row_h - 0.5));
        let free = ui.input(|i| i.modifiers.alt);
        let snap = |t: f64| -> i64 { if free { t.round() as i64 } else { ((t / SNAP as f64).round() * SNAP as f64) as i64 } };

        // Drawing.
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
        for k in lo..=hi {
            let y = y_of(k);
            let black = matches!(k % 12, 1 | 3 | 6 | 8 | 10);
            if black {
                painter.rect_filled(Rect::from_min_max(pos2(area.left(), y), pos2(area.right(), y + row_h)), 0.0, Color32::from_black_alpha(40));
            }
            painter.rect_filled(Rect::from_min_max(pos2(rect.left(), y), pos2(rect.left() + keys_w - 2.0, y + row_h)), 0.0, if black { Color32::from_gray(40) } else { Color32::from_gray(150) });
            if k % 12 == 0 && row_h >= 5.0 {
                painter.text(pos2(rect.left() + 2.0, y + row_h / 2.0), egui::Align2::LEFT_CENTER, note_name(k), egui::FontId::proportional((row_h * 0.9).clamp(8.0, 11.0)), Color32::from_gray(20));
            }
        }
        let chords = super::song::chord_bars(&sec.chords);
        let mut t = 0;
        while t <= total_t {
            let x = x_of(t);
            let (w, a) = if t % bar_t == 0 { (1.2, 120) } else if t % beat_t == 0 { (0.7, 55) } else { (0.5, 22) };
            if t % bar_t == 0 || t % beat_t == 0 || px_t * SNAP as f32 >= 7.0 {
                painter.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], Stroke::new(w, Color32::from_white_alpha(a)));
            }
            if t % bar_t == 0 && t < total_t {
                let bar = (t / bar_t) as usize;
                let chord = chords.get(bar % chords.len().max(1)).cloned().unwrap_or_default();
                let label = if chord.is_empty() { format!("{}", bar + 1) } else { format!("{}  {chord}", bar + 1) };
                let room = (px_t * bar_t as f32 - 6.0).max(0.0);
                let galley = painter.layout_no_wrap(label.clone(), egui::FontId::proportional(11.0), Color32::from_white_alpha(150));
                let label = if galley.size().x > room { format!("{}", bar + 1) } else { label };
                painter.text(pos2(x + 3.0, area.top() + 2.0), egui::Align2::LEFT_TOP, label, egui::FontId::proportional(11.0), Color32::from_white_alpha(150));
            }
            t += SNAP;
        }
        let colour = target_colour(&lane);
        for (i, n) in buf.notes.iter().enumerate() {
            let r = note_rect(n);
            let a = (90.0 + n.vel as f32 * 1.3).min(255.0) as u8;
            painter.rect_filled(r, 2.0, Color32::from_rgba_unmultiplied(colour.r(), colour.g(), colour.b(), a));
            if buf.sel[i] {
                painter.rect_stroke(r, 2.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
            }
        }
        // Where a typed chord goes in.
        {
            let x = x_of(place);
            painter.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 122, 47, 110)));
            painter.add(egui::Shape::convex_polygon(vec![pos2(x - 4.0, area.top()), pos2(x + 4.0, area.top()), pos2(x, area.top() + 5.0)], Color32::from_rgba_unmultiplied(255, 122, 47, 160), Stroke::NONE));
        }
        // The playhead, while this part plays.
        if let Some(sv) = &view.song {
            let pos = self.playhead() as f64 / view.rate.max(1) as f64;
            if let Some(occ) = sv.sections.iter().find(|s| s.id == id && pos >= s.start_s && pos < s.start_s + s.dur_s) {
                let x = x_of((((pos - occ.start_s) * rate_t) as u64).min(total_t));
                painter.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], Stroke::new(1.5, BRAND));
            }
        }

        // Editing.
        let hit = |pos: Pos2, notes: &[WNote]| -> Option<(usize, bool)> {
            notes.iter().enumerate().rev().find(|(_, n)| note_rect(n).expand(1.0).contains(pos)).map(|(i, n)| {
                let r = note_rect(n);
                (i, pos.x > r.right() - 6.0_f32.min(r.width() * 0.4))
            })
        };
        let mut commit = chord_commit;
        if resp.drag_started() || resp.clicked() {
            buf.fresh = false;
        }
        if let Some(pos) = resp.hover_pos() {
            match hit(pos, &buf.notes) {
                Some((_, true)) => ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal),
                Some(_) => ui.ctx().set_cursor_icon(CursorIcon::Grab),
                None => {}
            }
            if let Some(i) = hit(pos, &buf.notes).map(|h| h.0) {
                let n = buf.notes[i];
                let bar = n.at / bar_t + 1;
                let beat = (n.at % bar_t) / beat_t + 1;
                resp.clone().on_hover_text_at_pointer(format!("{} · bar {bar}, beat {beat}", note_name(n.key)));
            }
        }
        let mut drag: Option<Drag> = ui.data(|d| d.get_temp::<Drag>(dkey));
        if std::env::var_os("SJ_TRACE").is_some() && (resp.drag_started() || resp.double_clicked() || resp.clicked() || resp.is_pointer_button_down_on()) {
            eprintln!("roll: rect {:?} started {} dbl {} click {} down {} at {:?}", rect, resp.drag_started(), resp.double_clicked(), resp.clicked(), resp.is_pointer_button_down_on(), resp.interact_pointer_pos());
        }
        let shift = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        // Every note placed, picked up, moved to another key or lengthened plays, and so does a click on a key.
        let mut hear: Option<WNote> = None;
        let hkey = egui::Id::new(("roll-heard", id.as_str(), lane.as_str()));
        if resp.drag_started() {
            if let Some(press) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()) {
                if let Some((i, _)) = hit(press, &buf.notes) {
                    hear = Some(buf.notes[i]);
                    ui.data_mut(|d| d.insert_temp(hkey, (i, buf.notes[i].key)));
                }
            }
        }
        if resp.drag_started() {
            // Where the button went down, not where the drag was noticed (a few points later).
            if let Some(press) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()) {
                drag = Some(match hit(press, &buf.notes) {
                    Some((i, edge)) => {
                        if !buf.sel[i] {
                            if !shift {
                                buf.sel.iter_mut().for_each(|s| *s = false);
                            }
                            buf.sel[i] = true;
                        }
                        buf.new_len = buf.notes[i].len;
                        if edge { Drag::Size { from: press, orig: buf.notes.clone(), changed: false } } else { Drag::Move { from: press, orig: buf.notes.clone(), changed: false } }
                    }
                    None => Drag::Box { from: press, to: press, add: shift, before: buf.sel.clone() },
                });
            }
        }
        if let (Some(d), Some(now)) = (drag.as_mut(), resp.interact_pointer_pos()) {
            match d {
                Drag::Move { from, orig, changed } => {
                    let dt = snap(((now.x - from.x) / px_t) as f64);
                    let dk = -((now.y - from.y) / row_h).round() as i32;
                    for (i, n) in buf.notes.iter_mut().enumerate() {
                        if buf.sel[i] {
                            let o = orig[i];
                            let at = if free { o.at as i64 + dt } else { ((o.at as f64 + dt as f64) / SNAP as f64).round() as i64 * SNAP as i64 };
                            n.at = at.clamp(0, total_t.saturating_sub(SNAP) as i64) as u64;
                            n.key = (o.key as i32 + dk).clamp(0, 127) as u8;
                        }
                    }
                    *changed |= buf.notes != *orig;
                    if let Some((i, k)) = ui.data(|d| d.get_temp::<(usize, u8)>(hkey)) {
                        if let Some(n) = buf.notes.get(i).filter(|n| n.key != k) {
                            hear = Some(*n);
                            ui.data_mut(|d| d.insert_temp(hkey, (i, n.key)));
                        }
                    }
                }
                Drag::Size { from, orig, changed } => {
                    let dt = snap(((now.x - from.x) / px_t) as f64);
                    for (i, n) in buf.notes.iter_mut().enumerate() {
                        if buf.sel[i] {
                            let o = orig[i];
                            n.len = ((o.len as i64 + dt).max(if free { 30 } else { SNAP as i64 }) as u64).min(total_t - n.at.min(total_t - 1));
                            buf.new_len = n.len;
                        }
                    }
                    *changed |= buf.notes != *orig;
                }
                Drag::Box { from, to, add, before } => {
                    *to = now;
                    let b = Rect::from_two_pos(*from, *to);
                    for (i, n) in buf.notes.iter().enumerate() {
                        buf.sel[i] = (*add && before.get(i).copied().unwrap_or(false)) || b.intersects(note_rect(n));
                    }
                    painter.rect(b, 0.0, Color32::from_white_alpha(14), Stroke::new(1.0, Color32::from_white_alpha(90)), egui::StrokeKind::Inside);
                }
            }
        }
        if resp.drag_stopped() {
            if let Some(Drag::Move { changed: true, .. } | Drag::Size { changed: true, .. }) = &drag {
                commit = true;
            }
            if let (Some(Drag::Size { changed: true, .. }), Some((i, _))) = (&drag, ui.data(|d| d.get_temp::<(usize, u8)>(hkey))) {
                hear = buf.notes.get(i).copied();
            }
            drag = None;
        }
        match &drag {
            Some(d) => {
                ui.data_mut(|m| m.insert_temp(dkey, d.clone()));
            }
            None => ui.data_mut(|m| m.remove::<Drag>(dkey)),
        }
        // A second click soon after the first, in the same place, counts as a double-click too.
        let ckey = egui::Id::new(("roll-click", id.as_str(), lane.as_str()));
        let now_t = ui.input(|i| i.time);
        let mut dbl = resp.double_clicked();
        if resp.clicked() && !dbl {
            if let (Some((t, p)), Some(pos)) = (ui.data(|d| d.get_temp::<(f64, Pos2)>(ckey)), resp.interact_pointer_pos()) {
                dbl = now_t - t < 0.55 && p.distance(pos) < 6.0; // about the Mac's own double-click time
            }
        }
        if resp.clicked() {
            match (dbl, resp.interact_pointer_pos()) {
                (false, Some(pos)) => {
                    ui.data_mut(|d| d.insert_temp(ckey, (now_t, pos)));
                }
                _ => {
                    ui.data_mut(|d| d.remove::<(f64, Pos2)>(ckey));
                }
            }
        }
        // A click on the keys on the left plays that key.
        let on_keys = resp.clicked() && resp.interact_pointer_pos().is_some_and(|p| p.x < area.left());
        if on_keys {
            if let Some(pos) = resp.interact_pointer_pos() {
                let key = (lo as f32 + ((area.bottom() - pos.y) / row_h).floor()).clamp(0.0, 127.0) as u8;
                hear = Some(WNote { at: 0, len: TPQ, key, vel: 90 });
            }
        } else if dbl {
            if let Some(pos) = resp.interact_pointer_pos() {
                match hit(pos, &buf.notes) {
                    Some((i, _)) => {
                        buf.notes.remove(i);
                        buf.sel.remove(i);
                    }
                    None => {
                        let at = (((pos.x - area.left()) / px_t) as f64 / SNAP as f64).floor() as u64 * SNAP;
                        let key = (lo as f32 + ((area.bottom() - pos.y) / row_h).floor()).clamp(0.0, 127.0) as u8;
                        let len = buf.new_len.max(SNAP).min(total_t.saturating_sub(at).max(SNAP));
                        buf.sel.iter_mut().for_each(|s| *s = false);
                        buf.notes.push(WNote { at: at.min(total_t - 1), len, key, vel: 90 });
                        buf.sel.push(true);
                        hear = buf.notes.last().copied();
                    }
                }
                commit = true;
            }
        } else if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                match hit(pos, &buf.notes) {
                    Some((i, _)) if shift => buf.sel[i] = !buf.sel[i],
                    Some((i, _)) => {
                        buf.sel.iter_mut().for_each(|s| *s = false);
                        buf.sel[i] = true;
                        buf.new_len = buf.notes[i].len;
                    }
                    None => {
                        buf.sel.iter_mut().for_each(|s| *s = false);
                        let t = (((pos.x - area.left()) / px_t).max(0.0) as u64 / beat_t) * beat_t;
                        buf.place = Some(t.min(total_t.saturating_sub(SNAP)));
                    }
                }
            }
        }
        if let Some(n) = hear {
            let sound = if p.instrument.trim().is_empty() { lane.clone() } else { p.instrument.clone() };
            let t = song::tracks::Track { sound, ..Default::default() };
            super::editor::audition::hear(ui.ctx(), &t, None, song::tracks::Key::Pitch(n.key), n.vel, n.len as f64 / rate_t.max(1.0), self.remote.rate);
        }
        resp.context_menu(|ui| {
            let any = buf.sel.iter().any(|s| *s);
            if ui.add_enabled(any, egui::Button::new("Delete the selected notes")).clicked() {
                let keep: Vec<(WNote, bool)> = buf.notes.iter().copied().zip(buf.sel.iter().copied()).filter(|(_, s)| !s).collect();
                buf.notes = keep.iter().map(|x| x.0).collect();
                buf.sel = vec![false; buf.notes.len()];
                commit = true;
                ui.close();
            }
            for (label, dv) in [("Louder", 15i32), ("Softer", -15)] {
                if ui.add_enabled(any, egui::Button::new(label)).clicked() {
                    for (i, n) in buf.notes.iter_mut().enumerate() {
                        if buf.sel[i] {
                            n.vel = (n.vel as i32 + dv).clamp(1, 127) as u8;
                        }
                    }
                    commit = true;
                    ui.close();
                }
            }
            if ui.button("Select all").clicked() {
                buf.sel.iter_mut().for_each(|s| *s = true);
                ui.close();
            }
        });
        // A letter A to G typed over the roll starts a chord name.
        if std::env::var_os("SJ_TRACE").is_some() && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_)))) { eprintln!("roll: text {:?} in {} hover {:?} latest {:?} rect {:?} elsewhere {}", ui.input(|i| i.events.clone()), ui.rect_contains_pointer(rect), ui.ctx().pointer_hover_pos(), ui.ctx().pointer_latest_pos(), rect, typing_elsewhere(ui, resp.id)); }
        if ui.rect_contains_pointer(rect) && !typing_elsewhere(ui, resp.id) {
            let letter = ui.input(|i| i.events.iter().find_map(|e| match e { egui::Event::Text(t) if t.len() == 1 && "ABCDEFGabcdefg".contains(t.as_str()) && !i.modifiers.command => Some(t.to_uppercase()), _ => None }));
            if let Some(l) = letter {
                ui.data_mut(|d| d.insert_temp(fkey, l));
                ui.memory_mut(|m| m.request_focus(field_id));
            }
        }
        // Keys, while the pointer is over the roll and no text is being typed.
        if ui.rect_contains_pointer(rect) && !typing_elsewhere(ui, resp.id) && buf.sel.iter().any(|s| *s) {
            let (del, up, down, left, right, oct) = ui.input(|i| (i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace), i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight), i.modifiers.shift));
            if del {
                let keep: Vec<(WNote, bool)> = buf.notes.iter().copied().zip(buf.sel.iter().copied()).filter(|(_, s)| !s).collect();
                buf.notes = keep.iter().map(|x| x.0).collect();
                buf.sel = vec![false; buf.notes.len()];
                commit = true;
            } else if buf.fresh && (up || down) {
                revoice(&mut buf, up, oct);
                commit = true;
            } else if up || down || left || right {
                buf.fresh = false;
                let dk: i32 = if up { if oct { 12 } else { 1 } } else if down { if oct { -12 } else { -1 } } else { 0 };
                let dt: i64 = if right { SNAP as i64 } else if left { -(SNAP as i64) } else { 0 };
                for (i, n) in buf.notes.iter_mut().enumerate() {
                    if buf.sel[i] {
                        n.key = (n.key as i32 + dk).clamp(0, 127) as u8;
                        n.at = (n.at as i64 + dt).clamp(0, total_t.saturating_sub(SNAP) as i64) as u64;
                    }
                }
                commit = true;
            }
        }
        if commit {
            let mut order: Vec<(WNote, bool)> = buf.notes.iter().copied().zip(buf.sel.iter().copied()).collect();
            order.sort_by_key(|(n, _)| (n.at, n.key));
            buf.notes = order.iter().map(|x| x.0).collect();
            buf.sel = order.iter().map(|x| x.1).collect();
            buf.sent = true;
            let notes: Vec<_> = buf.notes.iter().map(|n| json!({"at": n.at, "len": n.len, "key": n.key, "vel": n.vel})).collect();
            let label = super::song::section_label(view, &id);
            let name = label;
            let mut say = if p.written.is_empty() { format!("{name}: the {lane} now {} your notes. Undo goes back to its pattern.", plays(&lane)) } else { format!("{name}: {lane} notes changed.") };
            let (tool, mut args) = if lane == "bass" { ("set_bass", json!({"section": id, "notes": notes})) } else { ("set_part", json!({"section": id, "part": lane, "notes": notes})) };
            if let Some((chords, typed)) = new_chords.take() {
                let switched = if p.written.is_empty() { format!(" The {lane} now {} written notes instead of {} pattern (Undo goes back).", plays(&lane), if lane.ends_with('s') { "their" } else { "its" }) } else { String::new() };
                say = format!("{name}: {typed} put in on the {lane}. The part's chords are now {chords}, and the band follows them.{switched}");
                args["chords"] = json!(chords);
            }
            self.call_with(tool, args, super::Pending { say: Some(say), undo: Some((format!("the {lane} notes in {name}"), Some(id.clone()))) });
        }
        ui.data_mut(|d| d.insert_temp(bkey, buf));
    }

    /// The drums of this part, edited here.
    /// "In every part": this lane, its sound and how it plays, in every other part of the song.
    fn everywhere_button(&mut self, ui: &mut Ui, id: &str, lane: &str) {
        let others = self.view.as_ref().and_then(|v| v.song.as_ref()).map(|s| s.all.iter().filter(|x| x.as_str() != id).count()).unwrap_or(0);
        if others == 0 {
            return;
        }
        let what = if lane == "drums" { "these drums".to_string() } else { format!("this {lane}, its sound and how it plays,") };
        let busy = self.busy();
        if ui
            .add_enabled(!busy, egui::Button::new("In every part"))
            .on_hover_text(format!("Puts {what} in the other {others} part{} of the song. Each part keeps its own chords. One Undo takes it back.", if others == 1 { "" } else { "s" }))
            .clicked()
            && self.builder.jobs.send(crate::builder::Job::Everywhere { section: id.to_string(), lane: lane.to_string() }).is_ok()
        {
            self.busy += 1;
            self.say(format!("Putting the {lane} in every part…"), false);
        }
    }

    fn part_drums(&mut self, ui: &mut Ui, view: &View, id: &str) {
        if view.drums.as_ref().is_some_and(|d| d.section == id) {
            ui.horizontal(|ui| {
                self.everywhere_button(ui, id, "drums");
                ui.label(RichText::new("Same drummer, groove and changes in every other part.").weak().small());
            });
        }
        let here = view.drums.as_ref().is_some_and(|d| d.section == id);
        if !here {
            ui.horizontal(|ui| {
                ui.label(RichText::new("The drum grid shows the part that loops.").weak());
                if ui.button("Loop this part").clicked() {
                    self.select(Some(id.to_string()));
                }
            });
            return;
        }
        if self.tracks_ui.editor.as_ref().is_some_and(|e| e.band_drums && e.section == id) && self.open_tabs.contains(&super::Tab::Editor) {
            ui.label(RichText::new("This part's drums are open in the Editor.").weak());
            return;
        }
        ui.push_id(("part-drums", id), |ui| self.drums_panel(ui));
    }

    /// The recorded takes in this part.
    fn part_takes(&mut self, ui: &mut Ui, id: &str, song: &SongView, takes: &[(String, String)]) {
        ui.label(RichText::new("Your recordings in this part. To record another: turn on Listen, play over the loop, and press K.").weak());
        for (_, take) in takes {
            let i = song.take_ids.iter().position(|(s, t)| s == id && t == take);
            let (lane, len) = i.and_then(|i| song.takes.get(i)).map(|t| (t.0.clone(), t.2)).unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} · {:.1} s", lane_name(&lane), len)).color(target_colour(&lane)));
                if ui.button("Edit…").on_hover_text("Where it starts, how long it plays, repeats, loudness.").clicked() {
                    let ctx = ui.ctx().clone();
                    self.take_open(&ctx, id, take);
                }
                if ui.button("Take off").clicked() {
                    self.call_undo("remove_from_song", json!({"section": id, "take": take}), format!("Took your {lane} take off {}. Undo brings it back.", self.part_name(id)), Some(id.to_string()));
                }
            });
        }
        ui.add_space(6.0);
        self.playit_button_for(ui, id);
    }
}

/// A comping pattern's name as a person says it.
fn comp_title(c: &str) -> String {
    match c {
        "strum8" => "Strummed eighths".into(),
        "ballad" => "Light strumming".into(),
        "power8" => "Power chords".into(),
        "held" => "Held chords".into(),
        "halves" => "Two chords a bar".into(),
        "stabs" => "Stabs on 2 and 4".into(),
        "offbeat" => "Off-beat chords".into(),
        other => {
            let mut s = other.replace(['-', '_'], " ");
            if let Some(f) = s.get_mut(0..1) {
                f.make_ascii_uppercase();
            }
            s
        }
    }
}

/// The notes of a typed chord on this lane: one root note for the bass, a guitar shape for the guitar, close
/// keyboard voicings (near the last one) for keys and lead.
fn voicing(lane: &str, c: &song::theory::Chord, prev: Option<&[u8]>) -> Vec<u8> {
    match lane {
        "bass" => vec![(33 + (c.bass as i32 - 9).rem_euclid(12)) as u8],
        "guitar" => song::theory::guitar_voicing(c),
        "lead" => song::theory::keys_voicing(c, prev, 72),
        _ => song::theory::keys_voicing(c, prev, 60),
    }
}

/// The next voicing of the selected chord: Up lifts its lowest note an octave, Down drops its highest one;
/// with Shift the whole chord moves an octave.
fn revoice(buf: &mut Buf, up: bool, octave: bool) {
    let mut idx: Vec<usize> = (0..buf.notes.len()).filter(|i| buf.sel[*i]).collect();
    if idx.is_empty() {
        return;
    }
    idx.sort_by_key(|i| buf.notes[*i].key);
    if octave || idx.len() == 1 {
        for i in &idx {
            let k = buf.notes[*i].key as i32 + if up { 12 } else { -12 };
            buf.notes[*i].key = k.clamp(0, 127) as u8;
        }
    } else if up {
        let i = idx[0];
        buf.notes[i].key = (buf.notes[i].key as i32 + 12).min(127) as u8;
    } else {
        let i = *idx.last().unwrap();
        buf.notes[i].key = (buf.notes[i].key as i32 - 12).max(0) as u8;
    }
}

/// A text field other than the roll has the keyboard (a clicked button or the roll itself does not count).
fn typing_elsewhere(ui: &Ui, roll: egui::Id) -> bool {
    ui.memory(|m| m.focused()).is_some_and(|f| f != roll && egui::text_edit::TextEditState::load(ui.ctx(), f).is_some())
}

/// "plays" or "play": the keys play, the guitar plays.
fn plays(lane: &str) -> &'static str {
    if lane == "keys" { "play" } else { "plays" }
}
