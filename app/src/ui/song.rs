//! The Song panel: every section in play order, and what each player does in it.

use super::St;
use crate::builder::{Job, SongView, View};
use crate::engine::Msg;
use crate::widgets::{BRAND, DRAFT, dim, target_colour};
use egui::{Color32, RichText, Stroke, Ui, vec2};
use serde_json::json;

/// The rows of the picture: (label, lanes drawn in it).
const ROWS: [(&str, &[&str]); 6] = [("drums", &["cymbals", "hats", "toms", "snare", "kick"]), ("bass", &["bass"]), ("guitar", &["guitar"]), ("keys", &["keys"]), ("lead", &["lead"]), ("voice", &["voice"])];

impl St {
    /// Plays the whole song (true) or goes back to the loop.
    pub fn play_whole(&mut self, on: bool) {
        if self.builder.jobs.send(Job::WholeSong(on)).is_ok() {
            self.rewind = true;
            // Said when it is true: the song takes a few seconds to get ready.
            self.want_whole = Some(on);
            if on && !self.playing {
                self.toggle_play();
            }
        }
    }

    /// Loops one section of the song; "" is the practice loop.
    pub(crate) fn loop_section(&mut self, id: &str) {
        let whole = self.want_whole.unwrap_or_else(|| self.view.as_ref().is_some_and(|v| v.whole));
        if whole && self.builder.jobs.send(Job::WholeSong(false)).is_ok() {
            self.want_whole = Some(false);
        }
        let say = match (id, self.view.as_ref()) {
            ("", _) => "Back to the practice loop.".to_string(),
            (id, Some(v)) => format!("Looping {}.", Self::section_title(v, id)),
            (id, None) => format!("Looping {id}."),
        };
        self.call_say("set_song_loop", json!({"section": id}), say);
        self.rewind = true;
    }

    pub(super) fn song_panel(&mut self, ui: &mut Ui) {
        let Some(view) = self.view.clone() else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(self.opening()).weak());
            });
            return;
        };
        let Some(song) = view.song.clone() else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("No song yet. Keep an idea in Jam, or ask your agent to write one.").weak());
            });
            return;
        };
        if let Some(note) = &song.note {
            ui.label(RichText::new(format!("Only the parts are shown, not their notes: {note}")).color(crate::widgets::BAD).small());
        }
        ui.horizontal(|ui| {
            let total = song.total_s.round() as u32;
            let title = if song.title == "Jam" || song.title.trim().is_empty() { sj::session::project_name(&self.project) } else { song.title.clone() };
            ui.label(RichText::new(&title).strong());
            ui.label(RichText::new(format!("{}{}:{:02} · {}", if view.ideas.iter().map(|i| i.idea.take.key_chord()).collect::<std::collections::BTreeSet<_>>().len() > 1 { String::new() } else { format!("in {} · ", song.key) }, total / 60, total % 60, parts_text(&song))).weak());
            if song.ending == "fade" {
                ui.label(RichText::new("· fades out").weak()).on_hover_text("The last part fades out at the end. Ask your agent to change the ending, e.g. \"let the last chord ring\".");
            }
            ui.separator();
            // Shows what was asked for at once; the song itself follows in a few seconds.
            let whole = self.want_whole.unwrap_or(view.whole);
            if ui.add(egui::Button::new("Play the whole song").selected(whole)).on_hover_text("Plays the song from start to end through the blocks, instead of a loop. Click again to go back to the loop.").clicked() {
                self.play_whole(!whole);
            }
            if view.section.is_some() && ui.button("Practice loop").on_hover_text("Goes back to the standard loop for building sounds.").clicked() {
                self.loop_section("");
            }
            self.playit_button(ui, &view);
            let busy = self.busy();
            if ui.add_enabled(!busy, egui::Button::new("Export")).on_hover_text("Saves the whole song, with every block, as a sound file in the project's folder.").clicked() {
                let name: String = title.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '-' }).collect();
                let path = self.project.join("exports").join(format!("{}.wav", name.trim()));
                let path = std::path::absolute(&path).unwrap_or(path);
                let _ = std::fs::create_dir_all(self.project.join("exports"));
                ui.data_mut(|d| d.insert_temp(egui::Id::new("song-export"), path.clone()));
                self.call_say("export_song_wav", json!({ "path": path.display().to_string() }), format!("The song is saved as \"{}\". \"Show the file\" opens its folder.", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
            }
            if let Some(path) = ui.data(|d| d.get_temp::<std::path::PathBuf>(egui::Id::new("song-export"))) {
                if !busy && path.exists() && ui.small_button("Show the file").on_hover_text(path.display().to_string()).clicked() {
                    let _ = std::process::Command::new("open").arg("-R").arg(&path).spawn();
                }
            }
            let hint = match self.want_whole {
                Some(true) => "Getting the song ready…",
                Some(false) => "Going back to the loop…",
                None if view.whole => "On the timeline: click a part's name to loop it, or below the name to jump there.",
                None => "Click a part on the timeline to loop it.",
            };
            ui.label(RichText::new(hint).weak().small());
        });
        self.order_row(ui, &view, &song);
        ui.add_space(2.0);
        self.timeline(ui, &view, &song);
    }

    /// The play order as a row of names; each can be moved, repeated or taken out.
    fn order_row(&mut self, ui: &mut Ui, view: &View, song: &SongView) {
        if song.all.len() < 2 && song.order.len() < 2 {
            return;
        }
        let title = |id: &str| if view.ideas.iter().any(|i| i.idea.section == id) { format!("Idea {}", id.to_uppercase()) } else { id.to_string() };
        let mut new: Option<(Vec<String>, String)> = None;
        let mut loop_it: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Order").weak()).on_hover_text("The parts of the song in the order they play. Click one to move it, play it again or take it out.");
            let n = song.order.len();
            for (i, id) in song.order.iter().enumerate() {
                let name = title(id);
                ui.menu_button(format!("{}. {name}", i + 1), |ui| {
                    if ui.button("Loop this part").clicked() {
                        loop_it = Some(id.clone());
                        ui.close();
                    }
                    let mut o = song.order.clone();
                    if i > 0 && ui.button("Move earlier").clicked() {
                        o.swap(i, i - 1);
                        new = Some((o.clone(), format!("{name} now comes earlier.")));
                        ui.close();
                    }
                    if i + 1 < n && ui.button("Move later").clicked() {
                        o.swap(i, i + 1);
                        new = Some((o.clone(), format!("{name} now comes later.")));
                        ui.close();
                    }
                    if ui.button("Play it twice here").clicked() {
                        o.insert(i, id.clone());
                        new = Some((o.clone(), format!("{name} now plays twice in a row here.")));
                        ui.close();
                    }
                    if n > 1 && ui.button("Take out of the order").on_hover_text("The part itself stays; it just is not played here.").clicked() {
                        o.remove(i);
                        new = Some((o.clone(), format!("{name} is taken out of the order here. The part itself is still there.")));
                        ui.close();
                    }
                });
            }
            ui.menu_button("+", |ui| {
                ui.label(RichText::new("Add to the end:").weak().small());
                for id in &song.all {
                    let name = title(id);
                    if ui.button(&name).clicked() {
                        let mut o = song.order.clone();
                        o.push(id.clone());
                        new = Some((o, format!("{name} is added at the end of the song.")));
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("Adds a part to the end of the song.");
        });
        if let Some((order, say)) = new {
            self.call_undo("set_song", json!({ "order": order }), say, None);
        }
        if let Some(id) = loop_it {
            self.loop_section(&id);
        }
    }

    fn timeline(&mut self, ui: &mut Ui, view: &View, song: &SongView) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size().max(vec2(100.0, 60.0)), egui::Sense::click());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let p = ui.painter_at(rect);
        let v = ui.visuals().clone();
        p.rect_filled(rect, 4.0, v.extreme_bg_color);
        let label_w = 46.0;
        // The name strip, and under it a strip with each bar's chord when any part has chords.
        let name_h = 20.0;
        let head = if song.sections.iter().any(|s| !s.chords.trim().is_empty()) { name_h + 15.0 } else { name_h };
        let total = song.total_s.max(0.1);
        let w = (rect.width() - label_w).max(1.0);
        let x_of = |t: f64| rect.left() + label_w + w * (t / total) as f32;
        let row_h = ((rect.height() - head) / ROWS.len() as f32).max(8.0);
        // Sections.
        for (n, s) in song.sections.iter().enumerate() {
            let (x0, x1) = (x_of(s.start_s), x_of(s.start_s + s.dur_s));
            let looped = view.section.as_deref() == Some(s.id.as_str());
            let r = egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x1, rect.bottom()));
            if n % 2 == 1 {
                p.rect_filled(r, 0.0, Color32::from_white_alpha(5));
            }
            let h = egui::Rect::from_min_max(egui::pos2(x0 + 1.0, rect.top() + 1.0), egui::pos2(x1 - 1.0, rect.top() + name_h - 2.0));
            p.rect_filled(h, 3.0, if looped { dim(BRAND, 0.75) } else { v.faint_bg_color });
            let title = if view.ideas.iter().any(|i| i.idea.section == s.id) { format!("Idea {}", s.id.to_uppercase()) } else { s.id.clone() };
            let name = if x1 - x0 > 90.0 { format!("{title}  {} bars", s.bars) } else { title };
            p.with_clip_rect(h).text(h.left_center() + vec2(5.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(11.0), if looped { Color32::from_gray(20) } else { v.text_color() });
            p.line_segment([egui::pos2(x0, rect.top()), egui::pos2(x0, rect.bottom())], Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color));
            // A section the agent changed and the person has not decided on.
            if view.song_draft.as_ref().is_some_and(|d| d.sections.contains(&s.id)) {
                p.rect_filled(egui::Rect::from_min_max(egui::pos2(x0 + 1.0, rect.top() + name_h - 3.0), egui::pos2(x1 - 1.0, rect.top() + name_h - 1.0)), 0.0, DRAFT);
            }
            // The chord of each bar, where there is room to read it (the written bars repeat, as they do when played).
            let written = chord_bars(&s.chords);
            if s.bars > 0 && !written.is_empty() {
                let bar_w = (x1 - x0) / s.bars as f32;
                let strip = egui::Rect::from_min_max(egui::pos2(x0 + 1.0, rect.top() + name_h), egui::pos2(x1 - 1.0, rect.top() + head));
                let font = egui::FontId::proportional(10.0);
                let mut free_from = x0;
                let mut last = "";
                for b in 0..s.bars as usize {
                    let text = written[b % written.len()].as_str();
                    let x = x0 + bar_w * b as f32 + 4.0;
                    // A chord that only repeats the bar before is not written again, and nothing is drawn over its neighbour.
                    if text == last || x < free_from {
                        continue;
                    }
                    let wide = text.chars().count() as f32 * 5.6 + 8.0;
                    if x + wide > x1 {
                        break;
                    }
                    p.with_clip_rect(strip).text(egui::pos2(x, strip.center().y), egui::Align2::LEFT_CENTER, text, font.clone(), v.weak_text_color());
                    free_from = x + wide;
                    last = text;
                }
            }
            // Bar lines inside the section.
            if s.bars > 0 && (x1 - x0) / s.bars as f32 > 6.0 {
                for b in 1..s.bars {
                    let x = x0 + (x1 - x0) * b as f32 / s.bars as f32;
                    p.line_segment([egui::pos2(x, rect.top() + head), egui::pos2(x, rect.bottom())], Stroke::new(1.0, Color32::from_white_alpha(8)));
                }
            }
        }
        // Where the person's takes are drawn, to tell a click on one from a click on the part.
        let mut take_rects: Vec<(egui::Rect, usize)> = Vec::new();
        // What each player does.
        for (i, (label, lanes)) in ROWS.iter().enumerate() {
            let top = rect.top() + head + row_h * i as f32;
            let colour = target_colour(if *label == "drums" { "drums" } else { label });
            p.text(egui::pos2(rect.left() + 5.0, top + row_h * 0.5), egui::Align2::LEFT_CENTER, *label, egui::FontId::proportional(10.0), v.weak_text_color());
            p.line_segment([egui::pos2(rect.left(), top), egui::pos2(rect.right(), top)], Stroke::new(1.0, v.faint_bg_color));
            for (n, (lane, start, len, _)) in song.takes.iter().enumerate() {
                if lane == label {
                    let r = egui::Rect::from_min_max(egui::pos2(x_of(*start as f64), top + 2.0), egui::pos2(x_of((*start + *len) as f64), top + row_h - 2.0));
                    take_rects.push((r, n));
                    p.rect_filled(r, 2.0, dim(colour, 0.28));
                    p.with_clip_rect(r).text(r.left_top() + vec2(3.0, 0.0), egui::Align2::LEFT_TOP, match (lane == "voice", song.take_loops.get(n).copied().unwrap_or(false)) {
                        (true, false) => "your singing",
                        (true, true) => "your singing, repeating",
                        (false, false) => "your playing",
                        (false, true) => "your playing, repeating",
                    }, egui::FontId::proportional(9.0), colour);
                }
            }
            let sub = row_h / lanes.len() as f32;
            for (k, lane) in lanes.iter().enumerate() {
                let Some((_, events)) = song.lanes.iter().find(|l| l.0 == *lane) else { continue };
                if events.is_empty() {
                    continue;
                }
                let y0 = top + sub * k as f32;
                if lanes.len() > 1 {
                    // Drum hits: a tick, taller and brighter when hit harder.
                    for e in events {
                        let x = x_of(e[0] as f64);
                        let vel = (e[3] / 127.0).clamp(0.15, 1.0);
                        p.line_segment([egui::pos2(x, y0 + sub * (1.0 - vel)), egui::pos2(x, y0 + sub - 0.5)], Stroke::new(1.0, dim(colour, 0.35 + 0.65 * vel)));
                    }
                } else {
                    let (lo, hi) = events.iter().fold((127.0f32, 0.0f32), |m, e| (m.0.min(e[2]), m.1.max(e[2])));
                    let range = (hi - lo).max(5.0);
                    for e in events {
                        let y = top + 2.0 + (row_h - 5.0) * (1.0 - (e[2] - lo) / range);
                        let (xa, xb) = (x_of(e[0] as f64), x_of((e[0] + e[1]) as f64));
                        p.line_segment([egui::pos2(xa, y), egui::pos2(xb.max(xa + 1.5), y)], Stroke::new(1.6, dim(colour, 0.5 + 0.5 * (e[3] / 127.0).clamp(0.0, 1.0))));
                    }
                }
            }
        }
        // Where the music is.
        let rate = view.rate.max(1) as f64;
        let pos = self.remote.shared.pos.load(std::sync::atomic::Ordering::Relaxed) as f64 / rate;
        let mut heads = Vec::new();
        if view.whole {
            heads.push(pos);
        } else if let Some(id) = &view.section {
            for s in song.sections.iter().filter(|s| &s.id == id) {
                heads.push(s.start_s + pos % s.dur_s.max(0.01));
            }
        }
        for t in heads {
            let x = x_of(t);
            p.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], Stroke::new(2.0, Color32::WHITE));
        }
        if let Some(at) = resp.interact_pointer_pos().filter(|_| resp.clicked()) {
            let t = ((at.x - rect.left() - label_w) / w).clamp(0.0, 1.0) as f64 * total;
            // One of the person's takes: change it (while the whole song plays, a click there jumps as anywhere else).
            let on_take = take_rects.iter().find(|(r, _)| r.contains(at)).and_then(|(_, n)| song.take_ids.get(*n)).filter(|_| !view.whole && self.want_whole.is_none());
            if let Some((sec, take)) = on_take {
                let (sec, take) = (sec.clone(), take.clone());
                if view.section.as_deref() != Some(sec.as_str()) {
                    self.loop_section(&sec);
                }
                self.take_open(ui.ctx(), &sec, &take);
            } else if self.want_whole.is_some() {
                // The song or the loop is on its way; a click now would land on what is leaving.
            } else if view.whole && at.y < rect.top() + head {
                // A name: loop that part.
                if let Some(s) = song.sections.iter().find(|s| t >= s.start_s && t < s.start_s + s.dur_s) {
                    let id = s.id.clone();
                    self.loop_section(&id);
                }
            } else if view.whole {
                let _ = self.remote.send(Msg::Seek((t * rate) as usize));
            } else if let Some(s) = song.sections.iter().find(|s| t >= s.start_s && t < s.start_s + s.dur_s) {
                let id = s.id.clone();
                self.loop_section(&id);
            }
        }
        if let Some(at) = resp.hover_pos().filter(|at| !view.whole && take_rects.iter().any(|(r, _)| r.contains(*at))) {
            let _ = at;
            resp.on_hover_text("Your recording. Click to change where it starts, how long it plays, its level, or to copy or remove it.");
        } else if let Some(at) = resp.hover_pos() {
            let t = ((at.x - rect.left() - label_w) / w).clamp(0.0, 1.0) as f64 * total;
            if let Some(s) = song.sections.iter().find(|s| t >= s.start_s && t < s.start_s + s.dur_s) {
                let title = if view.ideas.iter().any(|i| i.idea.section == s.id) { format!("Idea {}", s.id.to_uppercase()) } else { format!("Section {}", s.id) };
                resp.on_hover_text(format!("{title}: {} bars at {:.0} bpm\n{}", s.bars, s.tempo, s.chords));
            }
        }
    }
}

/// "7 parts", or "7 parts, 11 in the order" when some are played more than once.
pub(super) fn parts_text(song: &crate::builder::SongView) -> String {
    let distinct = song.all.len().max(1);
    let placed = song.sections.len();
    let word = if distinct == 1 { "part" } else { "parts" };
    if placed > distinct { format!("{distinct} {word}, {placed} in the order") } else { format!("{distinct} {word}") }
}


/// A part's chords as one text per written bar ("%" repeats the bar before).
fn chord_bars(chords: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for bar in chords.split('|') {
        let bar = bar.split_whitespace().collect::<Vec<_>>().join(" ");
        if bar.is_empty() {
            continue;
        }
        if bar == "%" {
            if let Some(b) = out.last().cloned() {
                out.push(b);
            }
            continue;
        }
        out.push(bar);
    }
    out
}
