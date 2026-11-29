//! The Song panel: the whole song on one timeline. Play plays on from the playhead; click a part's
//! name to loop it (click again to play on through). Swipe to scroll, pinch or Cmd+scroll to zoom.
//! Each row has its own mute and solo. A part opens in its own tab for finer work (like a subbuild).

use super::{St, Tab};
use crate::builder::{SongView, View};
use crate::engine::Msg;
use crate::widgets::{BRAND, DRAFT, dim, target_colour};
use egui::{Color32, RichText, Stroke, Ui, vec2};
use serde_json::json;

/// The rows of the picture: (label, lanes drawn in it).
const ROWS: [(&str, &[&str]); 6] = [("drums", &["cymbals", "hats", "toms", "snare", "kick"]), ("bass", &["bass"]), ("guitar", &["guitar"]), ("keys", &["keys"]), ("lead", &["lead"]), ("voice", &["voice"])];

/// The mixer's sources behind a row, for its mute.
fn row_sources(label: &str) -> Vec<&'static str> {
    match label {
        "drums" => render::sources::DRUM_BUSES.to_vec(),
        other => render::sources::SOURCES.iter().copied().filter(|s| *s == other).collect(),
    }
}

/// How the timeline is zoomed and scrolled.
#[derive(Clone, Copy, Default)]
pub(crate) struct Timeline {
    /// Points per second; 0 fits the whole song.
    pub px_per_s: f32,
    /// The time at the left edge, in seconds.
    pub left_s: f64,
}

impl St {
    /// Loops this part (a loop range in the song), or plays the song on through with `None`.
    /// Instant: the song is already rendered; the choice is only remembered for later.
    pub(crate) fn select(&mut self, id: Option<String>) {
        let Some(v) = self.view.as_mut() else { return };
        let rate = v.rate.max(1) as f64;
        let found = match (&id, &v.song) {
            (Some(id), Some(song)) => song.sections.iter().find(|s| &s.id == id).cloned(),
            _ => None,
        };
        if id.is_some() && found.is_none() {
            return;
        }
        let range = found.as_ref().map(|s| ((s.start_s * rate) as usize, (((s.start_s + s.dur_s) * rate) as usize).min(v.frames)));
        v.section = id.clone();
        v.range = range;
        if let Some(s) = &found {
            v.bpm = s.tempo;
        }
        let whole = v.whole;
        self.view_range = (range, whole);
        let _ = self.remote.send(Msg::Range { range, stop_at_end: whole });
        if let Some((a, b)) = range {
            let at = self.playhead();
            if at < a || at >= b {
                let _ = self.remote.send(Msg::Seek(a));
            }
        }
        self.sel_want = Some(id.clone());
        let _ = self.builder.jobs.send(crate::builder::Job::Select(id));
    }

    /// Loops one part of the song.
    pub(crate) fn loop_section(&mut self, id: &str) {
        self.select(Some(id.to_string()));
    }

    /// Click on a part's name: loop it, or stop looping it.
    pub(crate) fn toggle_loop(&mut self, id: &str) {
        let on = self.view.as_ref().is_some_and(|v| v.section.as_deref() == Some(id));
        if on {
            self.select(None);
            self.say("Playing the song on through.", false);
        } else {
            let title = self.view.as_ref().map(|v| Self::section_title(v, id)).unwrap_or_else(|| id.to_string());
            self.select(Some(id.to_string()));
            self.say(format!("Looping {title}. Click its name again to play on through."), false);
        }
    }

    /// Opens a part in its own tab, looping it.
    pub(crate) fn open_section(&mut self, id: &str) {
        self.select(Some(id.to_string()));
        self.want_panel = Some(Tab::Section(id.to_string()));
    }

    /// Mutes or brings back sources (instant; remembered in the project).
    pub(crate) fn set_mute(&mut self, sources: &[&'static str], on: bool) {
        // Muting the part that is soloed ends the solo: the two together would mean silence.
        let solo = self.view.as_ref().and_then(|v| v.solo.clone()).filter(|x| !x.is_empty());
        if on {
            if let Some(x) = solo {
                let covered = if x == "drums" { render::sources::DRUM_BUSES.iter().all(|d| sources.contains(d)) } else { sources.contains(&x.as_str()) };
                if covered {
                    self.set_solo("");
                }
            }
        }
        if let Some(v) = self.view.as_mut() {
            for s in sources {
                if let Some(i) = render::sources::SOURCES.iter().position(|x| x == s) {
                    v.mute[i] = on;
                }
            }
        }
        self.push_levels();
        for s in sources {
            self.call_quiet("set_mix", json!({ "target": s, "mute": on }));
        }
    }

    /// Hears only this, or everything again with "" (instant; remembered in the project).
    pub(crate) fn set_solo(&mut self, target: &str) {
        // Soloing a muted part brings it back: solo means "hear this".
        if !target.is_empty() {
            let srcs: Vec<&'static str> = if target == "drums" { render::sources::DRUM_BUSES.to_vec() } else { render::sources::SOURCES.iter().copied().filter(|s| *s == target).collect() };
            let muted: Vec<&'static str> = srcs.into_iter().filter(|s| self.view.as_ref().and_then(|v| render::sources::SOURCES.iter().position(|x| x == s).map(|i| v.mute[i])).unwrap_or(false)).collect();
            if !muted.is_empty() {
                if let Some(v) = self.view.as_mut() {
                    for s in &muted {
                        if let Some(i) = render::sources::SOURCES.iter().position(|x| x == s) {
                            v.mute[i] = false;
                        }
                    }
                }
                for s in &muted {
                    self.call_quiet("set_mix", json!({ "target": s, "mute": false }));
                }
            }
        }
        if let Some(v) = self.view.as_mut() {
            v.solo = if target.is_empty() { None } else { Some(target.to_string()) };
        }
        self.push_levels();
        self.call_quiet("set_mix", json!({ "solo": target }));
    }

    pub(super) fn song_panel(&mut self, ui: &mut Ui) {
        let Some(view) = self.view.clone() else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(self.opening()).weak());
            });
            return;
        };
        let Some(song) = view.song.clone().filter(|s| !s.sections.is_empty()) else {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("No song yet.").strong());
                ui.label(RichText::new("Switch on Listen and play; press K to keep an idea and it appears here. Or ask your agent to write a song. Until then the practice drummer plays.").weak());
            });
            self.loop_panel(ui);
            return;
        };
        if let Some(note) = &song.note {
            ui.label(RichText::new(format!("Only the parts are shown, not their notes: {note}")).color(crate::widgets::BAD).small());
        }
        ui.horizontal(|ui| {
            let total = song.total_s.round() as u32;
            let title = if song.title == "Jam" || song.title.trim().is_empty() { sj::session::project_name(&self.project) } else { song.title.clone() };
            ui.label(RichText::new(&title).strong());
            let keys = view.ideas.iter().map(|i| i.idea.take.key_chord()).collect::<std::collections::BTreeSet<_>>().len();
            ui.label(RichText::new(format!("{}{}:{:02} · {}{}", if keys > 1 { String::new() } else { format!("in {} · ", song.key) }, total / 60, total % 60, parts_text(&song), if song.ending == "fade" { " · fades out" } else { "" })).weak());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let busy = self.busy();
                if ui.add_enabled(!busy, egui::Button::new("Export")).on_hover_text("Saves the whole song, with every block, as a sound file in the project's folder.").clicked() {
                    self.export_song();
                }
                if let Some(path) = self.last_export.clone() {
                    if !busy && path.exists() && ui.small_button("Show the file").on_hover_text(path.display().to_string()).clicked() {
                        let _ = std::process::Command::new("open").arg("-R").arg(&path).spawn();
                    }
                }
                ui.separator();
                if self.tl.px_per_s > 0.0 && ui.small_button("Fit").on_hover_text("Shows the whole song.").clicked() {
                    self.tl = Timeline::default();
                }
                ui.label(RichText::new("Pinch to zoom, swipe to scroll. Drag a part's name to move it; right-click it for more.").weak().small());
            });
        });
        ui.add_space(2.0);
        self.timeline(ui, &view, &song, None);
    }

    /// One part on its own, for finer work: its own timeline, its chords, band and takes.
    pub(super) fn section_panel(&mut self, ui: &mut Ui, id: &str) {
        let Some(view) = self.view.clone() else {
            ui.label(RichText::new(self.opening()).weak());
            return;
        };
        let Some(song) = view.song.clone() else { return };
        let Some(sec) = song.sections.iter().find(|s| s.id == id).cloned() else {
            ui.label(RichText::new(format!("There is no part \"{id}\" any more. Close this tab.")).weak());
            return;
        };
        let looped = view.section.as_deref() == Some(id);
        ui.horizontal(|ui| {
            if ui.button("Back to the song").on_hover_text("Closes this part and shows the whole song.").clicked() {
                self.want_close_part = true;
            }
            ui.separator();
            ui.label(RichText::new(section_label(&view, id)).strong());
            ui.label(RichText::new(format!("{} bars · {:.0} bpm", sec.bars, sec.tempo)).weak());
            if ui.add(egui::Button::new("Loop").selected(looped)).on_hover_text("Play goes round this part. Click again to play the song on through.").clicked() {
                self.toggle_loop(id);
            }
            if ui.button("Drums").on_hover_text("This part's drums: the grid, real grooves, fills and feel.").clicked() {
                self.select(Some(id.to_string()));
                self.want_panel = Some(Tab::Drums);
            }
            self.playit_button_for(ui, id);
        });
        let h = (ui.available_height() * 0.5).clamp(160.0, 460.0);
        ui.allocate_ui(vec2(ui.available_width(), h), |ui| self.timeline(ui, &view, &song, Some(id)));
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if let Some(iv) = view.ideas.iter().find(|i| i.idea.section == id).cloned() {
                self.idea_details(ui, &view, &iv);
            } else {
                self.part_details(ui, &sec);
            }
        });
    }

    /// Saves the song as a sound file in the project's folder.
    pub(crate) fn export_song(&mut self) {
        let title = self.view.as_ref().and_then(|v| v.song.as_ref()).map(|s| s.title.clone()).filter(|t| t != "Jam" && !t.trim().is_empty()).unwrap_or_else(|| sj::session::project_name(&self.project));
        let name: String = title.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '-' }).collect();
        let path = self.project.join("exports").join(format!("{}.wav", name.trim()));
        let path = std::path::absolute(&path).unwrap_or(path);
        let _ = std::fs::create_dir_all(self.project.join("exports"));
        self.last_export = Some(path.clone());
        // Parts that play but would not be in the file (muted, or not the soloed one): ask first.
        let out = self.left_out();
        if !out.is_empty() {
            self.export_ask = Some((path, out));
            return;
        }
        self.export_now(path, false);
    }

    fn export_now(&mut self, path: std::path::PathBuf, everything: bool) {
        if self.builder.jobs.send(crate::builder::Job::Export { path, everything }).is_ok() {
            self.busy += 1;
            self.saving = true;
            self.say("Saving the song…", false);
        }
    }

    /// The parts that play in the song but are silenced now (muted, or not the soloed one).
    fn left_out(&self) -> Vec<String> {
        let Some(v) = self.view.as_ref() else { return vec![] };
        let solo = v.solo.clone().filter(|s| !s.is_empty());
        let mut out = Vec::new();
        for (i, s) in render::sources::SOURCES.iter().enumerate() {
            if v.silent.get(i).copied().unwrap_or(true) {
                continue;
            }
            let drum = render::sources::DRUM_BUSES.contains(s);
            let quiet = v.mute.get(i).copied().unwrap_or(false)
                || match solo.as_deref() {
                    None => false,
                    Some("drums") => !drum,
                    Some(x) => x != *s,
                };
            if quiet {
                let name = if drum { "drums".to_string() } else { crate::widgets::target_title(s).to_lowercase() };
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    /// Asks before saving a song with parts left out.
    pub(super) fn export_window(&mut self, ctx: &egui::Context) {
        let Some((path, out)) = self.export_ask.clone() else { return };
        let list = match out.len() {
            1 => format!("Your {} is silenced", out[0]),
            _ => format!("Your {} and {} are silenced", out[..out.len() - 1].join(", "), out[out.len() - 1]),
        };
        let mut choice: Option<Option<bool>> = None;
        egui::Window::new("Save the song").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            ui.label(format!("{list} (muted, or something else is soloed)."));
            ui.label(RichText::new("Should the file have them anyway?").weak());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(RichText::new("Save everything").strong()).clicked() {
                    choice = Some(Some(true));
                }
                if ui.button("Save it as I hear it").clicked() {
                    choice = Some(Some(false));
                }
                if ui.button("Cancel").clicked() {
                    choice = Some(None);
                }
            });
        });
        match choice {
            Some(Some(everything)) => {
                self.export_ask = None;
                self.export_now(path, everything);
            }
            Some(None) => {
                self.export_ask = None;
                self.say("Nothing was saved.", false);
            }
            None => {}
        }
    }

    /// The song (or one part of it, `only`) drawn in time, with a row per player.
    fn timeline(&mut self, ui: &mut Ui, view: &View, song: &SongView, only: Option<&str>) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size().max(vec2(100.0, 60.0)), egui::Sense::click_and_drag());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let v = ui.visuals().clone();
        // In a part's own tab the rows are named for the instrument that plays there (a lane can hold a
        // trumpet in one part and keys in another), which needs a little more room.
        let part_inst: Vec<(String, String)> = only.and_then(|id| song.sections.iter().find(|x| x.id == id)).map(|x| x.parts.clone()).unwrap_or_default();
        let label_w = if part_inst.is_empty() { 92.0 } else { 128.0 };
        let name_h = 20.0;
        let has_chords = song.sections.iter().any(|s| !s.chords.trim().is_empty());
        let head = if has_chords { name_h + 15.0 } else { name_h };
        let lanes = egui::Rect::from_min_max(egui::pos2(rect.left() + label_w, rect.top()), rect.max);
        let w = lanes.width().max(1.0);
        let (span0, span1) = match only.and_then(|id| song.sections.iter().find(|s| s.id == id)) {
            Some(s) => (s.start_s, s.start_s + s.dur_s),
            None => (0.0, song.total_s.max(0.1)),
        };
        let mut tl = if only.is_some() { Timeline { px_per_s: 0.0, left_s: span0 } } else { self.tl };
        let fit = w / (span1 - span0).max(0.1) as f32;
        let mut pps = if tl.px_per_s <= 0.0 { fit } else { tl.px_per_s.max(fit) };
        if only.is_none() && resp.hovered() {
            let (zoom, scroll, cmd, at) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.modifiers.command, i.pointer.hover_pos()));
            let mut factor = zoom;
            if cmd && scroll.y != 0.0 {
                factor *= (scroll.y * 0.01).exp();
            }
            let anchor = at.map(|p| p.x).unwrap_or(lanes.center().x).max(lanes.left());
            if (factor - 1.0).abs() > 1e-4 {
                let t_at = tl.left_s + ((anchor - lanes.left()) / pps) as f64;
                pps = (pps * factor).clamp(fit, 600.0);
                tl.left_s = t_at - ((anchor - lanes.left()) / pps) as f64;
                tl.px_per_s = if (pps - fit).abs() < 0.5 { 0.0 } else { pps };
            } else if !cmd && (scroll.x != 0.0 || scroll.y != 0.0) {
                tl.left_s -= ((scroll.x + scroll.y) / pps) as f64;
            }
        }
        let visible_s = (w / pps) as f64;
        tl.left_s = tl.left_s.clamp(span0, (span1 - visible_s).max(span0));
        let rate = view.rate.max(1) as f64;
        let pos = self.remote.shared.pos.load(std::sync::atomic::Ordering::Relaxed) as f64 / rate;
        // Keep the playhead in view while playing.
        if only.is_none() && self.playing && tl.px_per_s > 0.0 && !resp.hovered() && (pos > tl.left_s + visible_s * 0.95 || pos < tl.left_s) {
            tl.left_s = (pos - visible_s * 0.1).clamp(span0, (span1 - visible_s).max(span0));
        }
        if only.is_none() {
            self.tl = tl;
        }
        let x_of = |t: f64| lanes.left() + ((t - tl.left_s) as f32) * pps;
        let t_of = |x: f32| tl.left_s + ((x - lanes.left()) / pps) as f64;
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 4.0, v.extreme_bg_color);
        let lp = ui.painter_at(lanes);
        let row_h = ((rect.height() - head) / ROWS.len() as f32).max(8.0);
        for (n, s) in song.sections.iter().enumerate() {
            let (x0, x1) = (x_of(s.start_s), x_of(s.start_s + s.dur_s));
            if x1 < lanes.left() || x0 > lanes.right() {
                continue;
            }
            let looped = view.section.as_deref() == Some(s.id.as_str());
            let r = egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x1, rect.bottom()));
            if n % 2 == 1 {
                lp.rect_filled(r, 0.0, Color32::from_white_alpha(5));
            }
            if looped {
                lp.rect_filled(r, 0.0, dim(BRAND, 0.10));
            }
            let h = egui::Rect::from_min_max(egui::pos2(x0 + 1.0, rect.top() + 1.0), egui::pos2(x1 - 1.0, rect.top() + name_h - 2.0));
            lp.rect_filled(h, 3.0, if looped { dim(BRAND, 0.8) } else { v.faint_bg_color });
            let title = section_label(view, &s.id);
            // Orange means one thing only: this part is looping.
            let name = match (looped, x1 - x0 > 150.0, x1 - x0 > 110.0) {
                (true, true, _) => format!("{title}  {} bars · looping", s.bars),
                (true, false, _) => format!("{title} · looping"),
                (false, _, true) => format!("{title}  {} bars", s.bars),
                _ => title,
            };
            lp.with_clip_rect(h).text(h.left_center() + vec2(5.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(11.0), if looped { Color32::from_gray(20) } else { v.text_color() });
            lp.line_segment([egui::pos2(x0, rect.top()), egui::pos2(x0, rect.bottom())], Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color));
            if view.song_draft.as_ref().is_some_and(|d| d.sections.contains(&s.id)) {
                lp.rect_filled(egui::Rect::from_min_max(egui::pos2(x0 + 1.0, rect.top() + name_h - 3.0), egui::pos2(x1 - 1.0, rect.top() + name_h - 1.0)), 0.0, DRAFT);
            }
            let bar_w = if s.bars > 0 { (x1 - x0) / s.bars as f32 } else { 0.0 };
            let written = chord_bars(&s.chords);
            if s.bars > 0 && !written.is_empty() {
                let strip = egui::Rect::from_min_max(egui::pos2(x0 + 1.0, rect.top() + name_h), egui::pos2(x1 - 1.0, rect.top() + head));
                let font = egui::FontId::proportional(10.0);
                let mut free_from = x0;
                let mut last = "";
                for b in 0..s.bars as usize {
                    let text = written[b % written.len()].as_str();
                    let x = x0 + bar_w * b as f32 + 4.0;
                    if text == last || x < free_from {
                        continue;
                    }
                    let wide = text.chars().count() as f32 * 5.6 + 8.0;
                    if x + wide > x1 {
                        break;
                    }
                    lp.with_clip_rect(strip).text(egui::pos2(x, strip.center().y), egui::Align2::LEFT_CENTER, text, font.clone(), v.weak_text_color());
                    free_from = x + wide;
                    last = text;
                }
            }
            if bar_w > 6.0 {
                for b in 1..s.bars {
                    let x = x0 + bar_w * b as f32;
                    lp.line_segment([egui::pos2(x, rect.top() + head), egui::pos2(x, rect.bottom())], Stroke::new(1.0, Color32::from_white_alpha(8)));
                }
            }
        }
        let mut take_rects: Vec<(egui::Rect, usize)> = Vec::new();
        let mut row_hit: Option<(&str, bool)> = None;
        for (i, (label, sub_lanes)) in ROWS.iter().enumerate() {
            let top = rect.top() + head + row_h * i as f32;
            let colour = target_colour(label);
            p.line_segment([egui::pos2(rect.left(), top), egui::pos2(rect.right(), top)], Stroke::new(1.0, v.faint_bg_color));
            let idx: Vec<usize> = row_sources(label).iter().filter_map(|s| render::sources::SOURCES.iter().position(|x| x == s)).collect();
            let muted = !idx.is_empty() && idx.iter().all(|&k| view.mute.get(k).copied().unwrap_or(false));
            let solo_target = *label;
            let soloed = view.solo.as_deref() == Some(solo_target);
            let quiet = muted || view.solo.as_deref().is_some_and(|s| !s.is_empty() && s != solo_target);
            let shown = part_inst.iter().find(|(lane, _)| lane == label).map(|(_, inst)| inst_title(inst).to_lowercase()).unwrap_or_else(|| label.to_string());
            p.text(egui::pos2(rect.left() + 6.0, top + row_h * 0.5), egui::Align2::LEFT_CENTER, shown, egui::FontId::proportional(11.0), if quiet { v.weak_text_color() } else { colour });
            if row_h >= 16.0 {
                let sr = egui::Rect::from_center_size(egui::pos2(rect.left() + label_w - 14.0, top + row_h * 0.5), vec2(18.0, 16.0));
                let mr = sr.translate(vec2(-21.0, 0.0));
                let m = ui.put(mr, egui::Button::selectable(muted, RichText::new("M").small())).on_hover_text(format!("Mute: silence the {label}. Click again to bring it back."));
                let s = ui.put(sr, egui::Button::selectable(soloed, RichText::new("S").small())).on_hover_text(format!("Solo: hear only the {label}. Click again to hear everything."));
                if m.clicked() {
                    row_hit = Some((label, true));
                }
                if s.clicked() {
                    row_hit = Some((label, false));
                }
            }
            for (n, (lane, start, len, _)) in song.takes.iter().enumerate() {
                if lane == label {
                    let r = egui::Rect::from_min_max(egui::pos2(x_of(*start as f64), top + 2.0), egui::pos2(x_of((*start + *len) as f64), top + row_h - 2.0));
                    if r.right() < lanes.left() || r.left() > lanes.right() {
                        continue;
                    }
                    take_rects.push((r, n));
                    lp.rect_filled(r, 2.0, dim(colour, if quiet { 0.12 } else { 0.28 }));
                    lp.rect_stroke(r, 2.0, Stroke::new(1.0, dim(colour, 0.5)), egui::StrokeKind::Inside);
                    lp.with_clip_rect(r).text(r.left_top() + vec2(3.0, 0.0), egui::Align2::LEFT_TOP, if lane == "voice" { "your singing" } else { "your playing" }, egui::FontId::proportional(9.0), colour);
                }
            }
            let sub = row_h / sub_lanes.len() as f32;
            let alpha = if quiet { 0.35 } else { 1.0 };
            for (k, lane) in sub_lanes.iter().enumerate() {
                let Some((_, events)) = song.lanes.iter().find(|l| l.0 == *lane) else { continue };
                let y0 = top + sub * k as f32;
                if sub_lanes.len() > 1 {
                    for e in events {
                        let x = x_of(e[0] as f64);
                        if x < lanes.left() || x > lanes.right() {
                            continue;
                        }
                        let vel = (e[3] / 127.0).clamp(0.15, 1.0);
                        lp.line_segment([egui::pos2(x, y0 + sub * (1.0 - vel)), egui::pos2(x, y0 + sub - 0.5)], Stroke::new(1.0, dim(colour, (0.35 + 0.65 * vel) * alpha)));
                    }
                } else if !events.is_empty() {
                    let (lo, hi) = events.iter().fold((127.0f32, 0.0f32), |m, e| (m.0.min(e[2]), m.1.max(e[2])));
                    let range = (hi - lo).max(5.0);
                    for e in events {
                        let (xa, xb) = (x_of(e[0] as f64), x_of((e[0] + e[1]) as f64));
                        if xb < lanes.left() || xa > lanes.right() {
                            continue;
                        }
                        let y = top + 2.0 + (row_h - 5.0) * (1.0 - (e[2] - lo) / range);
                        lp.line_segment([egui::pos2(xa, y), egui::pos2(xb.max(xa + 1.5), y)], Stroke::new(1.6, dim(colour, (0.5 + 0.5 * (e[3] / 127.0).clamp(0.0, 1.0)) * alpha)));
                    }
                }
            }
        }
        let x = x_of(pos);
        if x >= lanes.left() && x <= lanes.right() {
            lp.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], Stroke::new(2.0, Color32::WHITE));
        }
        if only.is_none() && tl.px_per_s > 0.0 {
            let total = (span1 - span0).max(0.1);
            let a = lanes.left() + w * ((tl.left_s - span0) / total) as f32;
            let b = lanes.left() + w * ((tl.left_s + visible_s - span0) / total) as f32;
            p.rect_filled(egui::Rect::from_min_max(egui::pos2(a, rect.bottom() - 4.0), egui::pos2(b, rect.bottom() - 1.0)), 2.0, Color32::from_white_alpha(60));
        }
        if let Some((label, mute)) = row_hit {
            let srcs = row_sources(label);
            let idx: Vec<usize> = srcs.iter().filter_map(|s| render::sources::SOURCES.iter().position(|x| x == s)).collect();
            if mute {
                let on = !idx.iter().all(|&k| view.mute.get(k).copied().unwrap_or(false));
                self.set_mute(&srcs, on);
                self.say(if on { format!("Muted: {label}.") } else { format!("Back: {label}.") }, false);
            } else {
                let on = view.solo.as_deref() != Some(label);
                self.set_solo(if on { label } else { "" });
                let after = super::after_solo_text(view);
                self.say(if on { format!("Only the {label} can be heard. Click S again to hear everything.") } else { after }, false);
            }
            return;
        }
        let at = resp.interact_pointer_pos();
        let in_lanes = at.is_some_and(|p| lanes.contains(p));
        let sec_at = |t: f64| song.sections.iter().find(|s| t >= s.start_s && t < s.start_s + s.dur_s).map(|s| s.id.clone());
        // Drag a part's name along the top to move it in the song.
        let drag_key = egui::Id::new("song-drag-part");
        if only.is_none() && song.order.len() == song.sections.len() {
            if resp.drag_started() {
                let origin = ui.input(|i| i.pointer.press_origin());
                if let Some(o) = origin.filter(|o| lanes.contains(*o) && o.y < rect.top() + name_h) {
                    let t = t_of(o.x);
                    if let Some(i) = song.sections.iter().position(|s| t >= s.start_s && t < s.start_s + s.dur_s) {
                        ui.data_mut(|d| d.insert_temp(drag_key, i));
                    }
                }
            }
            if let Some(from) = ui.data(|d| d.get_temp::<usize>(drag_key)) {
                // Where it would land: before the part under the pointer, or after it past its middle.
                let px = ui.input(|i| i.pointer.hover_pos()).map(|p| p.x).unwrap_or(lanes.left());
                let t = t_of(px);
                let mut to = song.sections.len();
                for (k, s) in song.sections.iter().enumerate() {
                    if t < s.start_s + s.dur_s * 0.5 {
                        to = k;
                        break;
                    }
                }
                let edge_t = song.sections.get(to).map(|s| s.start_s).unwrap_or(song.total_s);
                let x = lanes.left() + ((edge_t - tl.left_s) as f32) * pps;
                let p = ui.painter_at(rect);
                p.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], Stroke::new(3.0, BRAND));
                let label = section_label(view, &song.sections[from].id);
                p.text(egui::pos2(px + 8.0, rect.top() + 4.0), egui::Align2::LEFT_TOP, format!("move {label} here"), egui::FontId::proportional(12.0), BRAND);
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if resp.drag_stopped() {
                    ui.data_mut(|d| d.remove::<usize>(drag_key));
                    if to != from && to != from + 1 {
                        let mut order = song.order.clone();
                        let moved = order.remove(from);
                        let at = if to > from { to - 1 } else { to };
                        order.insert(at, moved);
                        let where_ = match song.sections.get(to) {
                            Some(s) => format!("before {}", section_label(view, &s.id)),
                            None => "to the end".to_string(),
                        };
                        self.call_undo("set_song", json!({ "order": order }), format!("Moved {label} {where_}."), None);
                    }
                    return;
                }
                if !resp.dragged() {
                    ui.data_mut(|d| d.remove::<usize>(drag_key));
                }
                return;
            }
        }
        if resp.double_clicked() && in_lanes {
            if let Some(id) = at.filter(|p| p.y < rect.top() + head).and_then(|p| sec_at(t_of(p.x))) {
                self.open_section(&id);
                return;
            }
        }
        if resp.clicked() && in_lanes {
            let at = at.unwrap();
            let t = t_of(at.x).clamp(span0, span1);
            if let Some((sec, take)) = take_rects.iter().find(|(r, _)| r.contains(at)).and_then(|(_, n)| song.take_ids.get(*n)).cloned() {
                self.take_open(ui.ctx(), &sec, &take);
            } else if at.y < rect.top() + head {
                if let Some(id) = sec_at(t) {
                    self.toggle_loop(&id);
                }
            } else {
                // A click outside the looped part ends the loop: the song plays on from there.
                let f = (t * rate) as usize;
                if let Some((lo, hi)) = self.view_range.0 {
                    if f < lo || f >= hi {
                        self.select(None);
                        self.say("Playing on through from there (the loop is off).", false);
                    }
                }
                let _ = self.remote.send(Msg::Seek(f));
            }
        }
        // A part's own menu (right-click its name or anywhere in it).
        let menu_key = egui::Id::new(("song-menu-sec", only.unwrap_or("")));
        if resp.secondary_clicked() {
            match resp.interact_pointer_pos().and_then(|p| sec_at(t_of(p.x))) {
                Some(id) => ui.data_mut(|d| {
                    d.insert_temp(menu_key, id);
                }),
                None => ui.data_mut(|d| {
                    d.remove::<String>(menu_key);
                }),
            }
        }
        let ctx_sec = ui.data(|d| d.get_temp::<String>(menu_key));
        let mut act: Option<SecAct> = None;
        resp.context_menu(|ui| {
            let Some(id) = ctx_sec.clone() else {
                ui.label(RichText::new("Right-click a part.").weak());
                return;
            };
            let name = section_label(view, &id);
            ui.label(RichText::new(&name).strong());
            let looped = view.section.as_deref() == Some(id.as_str());
            if ui.button(if looped { "Stop looping" } else { "Loop it" }).clicked() {
                act = Some(SecAct::Loop(id.clone()));
                ui.close();
            }
            if ui.button("Open it").on_hover_text("Its own tab: its timeline, chords, band and takes.").clicked() {
                act = Some(SecAct::Open(id.clone()));
                ui.close();
            }
            ui.separator();
            let n = song.order.len();
            if let Some(i) = song.order.iter().position(|x| *x == id) {
                let mut o = song.order.clone();
                if i > 0 && ui.button("Move earlier").clicked() {
                    o.swap(i, i - 1);
                    act = Some(SecAct::Order(o.clone(), format!("{name} now comes earlier.")));
                    ui.close();
                }
                if i + 1 < n && ui.button("Move later").clicked() {
                    o.swap(i, i + 1);
                    act = Some(SecAct::Order(o.clone(), format!("{name} now comes later.")));
                    ui.close();
                }
                if ui.button("Play it twice here").clicked() {
                    o.insert(i, id.clone());
                    act = Some(SecAct::Order(o.clone(), format!("{name} now plays twice in a row here.")));
                    ui.close();
                }
                if n > 1 && ui.button("Take out of the song").on_hover_text("The part itself stays (in Jam); it just is not played here.").clicked() {
                    o.remove(i);
                    act = Some(SecAct::Order(o.clone(), format!("{name} is taken out of the song here. The part itself is still there.")));
                    ui.close();
                }
            }
            let rest: Vec<String> = song.all.iter().filter(|x| !song.order.contains(x)).cloned().collect();
            if !rest.is_empty() {
                ui.menu_button("Add a part at the end", |ui| {
                    for x in &rest {
                        if ui.button(section_label(view, x)).clicked() {
                            let mut o = song.order.clone();
                            o.push(x.clone());
                            act = Some(SecAct::Order(o, format!("{} is added at the end of the song.", section_label(view, x))));
                            ui.close();
                        }
                    }
                });
            }
        });
        match act {
            Some(SecAct::Loop(id)) => self.toggle_loop(&id),
            Some(SecAct::Open(id)) => self.open_section(&id),
            Some(SecAct::Order(order, say)) => self.call_undo("set_song", json!({ "order": order }), say, None),
            None => {}
        }
    }
}

enum SecAct {
    Loop(String),
    Open(String),
    Order(Vec<String>, String),
}

/// What a part is called on the timeline.
pub(crate) fn section_label(view: &View, id: &str) -> String {
    if view.ideas.iter().any(|i| i.idea.section == id) { format!("Idea {}", id.to_uppercase()) } else { id.to_string() }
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

impl St {
    /// The fine controls of a written part (one your agent wrote, or one copied from an idea):
    /// its chords, tempo, length and bass. Every change can be undone.
    fn part_details(&mut self, ui: &mut Ui, sec: &crate::builder::SecView) {
        let id = sec.id.clone();
        let name = format!("\"{id}\"");
        let then_loop = Some(id.clone());
        egui::Grid::new(("part-details", id.as_str())).num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
            ui.label(RichText::new("Chords").weak());
            ui.vertical(|ui| {
                let focused_key = egui::Id::new(("part-chords-focus", id.as_str()));
                let editing = ui.data(|d| d.get_temp::<bool>(focused_key)).unwrap_or(false);
                let text = self.jam.chords.entry(format!("part:{id}")).or_insert_with(|| sec.chords.clone());
                if !editing && *text != sec.chords && self.busy == 0 {
                    *text = sec.chords.clone();
                }
                let r = ui.add(egui::TextEdit::multiline(text).hint_text("none: type chords, one bar between each |").desired_rows(1).desired_width(360.0).return_key(None)).on_hover_text("One bar between each |, e.g. \"C | G | Am F | %\" (% repeats the bar before). The bass and keys follow them.");
                let focused = r.has_focus();
                ui.data_mut(|d| d.insert_temp(focused_key, focused));
                let bad_key = egui::Id::new(("part-chords-unreadable", id.as_str()));
                if r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                r.surrender_focus();
            }
            if r.lost_focus() && text.trim() != sec.chords.trim() {
                    let chords = text.clone();
                    match super::jam::unreadable_chord(&chords) {
                        Some(word) => {
                            ui.data_mut(|d| d.insert_temp(bad_key, word));
                        }
                        None => {
                            ui.data_mut(|d| d.remove::<String>(bad_key));
                            self.call_undo("set_section", json!({"section": id, "chords": chords}), format!("{name}: chords changed. The bass and keys follow them."), then_loop.clone());
                        }
                    }
                }
                if let Some(word) = ui.data(|d| d.get_temp::<String>(bad_key)) {
                    ui.horizontal(|ui| {
                        ui.colored_label(crate::widgets::BAD, format!("\"{word}\" is not a chord I can read, so nothing changed."));
                        if ui.small_button("Put the old chords back").clicked() {
                            self.jam.chords.insert(format!("part:{id}"), sec.chords.clone());
                            ui.data_mut(|d| d.remove::<String>(bad_key));
                        }
                    });
                }
            });
            ui.end_row();

            ui.label(RichText::new("Tempo").weak());
            ui.horizontal(|ui| {
                let key = egui::Id::new(("part-tempo", id.as_str()));
                let mut bpm = ui.data(|d| d.get_temp::<f64>(key)).unwrap_or(sec.tempo);
                let r = ui.add(egui::DragValue::new(&mut bpm).range(40.0..=240.0).speed(0.5).fixed_decimals(0).suffix(" bpm")).on_hover_text("Drag, or click and type. The band plays this part at this tempo; your recorded takes are not stretched.");
                if r.dragged() || r.has_focus() {
                    ui.data_mut(|d| d.insert_temp(key, bpm));
                } else {
                    ui.data_mut(|d| d.remove::<f64>(key));
                }
                if (r.drag_stopped() || r.lost_focus()) && (bpm - sec.tempo).abs() >= 0.5 {
                    ui.data_mut(|d| d.remove::<f64>(key));
                    self.call_undo("set_section", json!({"section": id, "tempo": bpm.round()}), format!("{name} now plays at {} bpm.", bpm.round()), then_loop.clone());
                }
            });
            ui.end_row();

            ui.label(RichText::new("Length").weak());
            ui.horizontal(|ui| {
                for bars in [2u32, 4, 8, 16] {
                    if ui.selectable_label(sec.bars == bars, format!("{bars} bars")).clicked() && sec.bars != bars {
                        self.call_undo("set_section", json!({"section": id, "bars": bars}), format!("{name} is now {bars} bars long."), then_loop.clone());
                    }
                }
                if ![2u32, 4, 8, 16].contains(&sec.bars) {
                    ui.label(RichText::new(format!("now {} bars", sec.bars)).weak());
                }
            });
            ui.end_row();

            ui.label(RichText::new("Bass").weak());
            ui.horizontal_wrapped(|ui| {
                let now = sec.bass.clone();
                if now.as_deref() == Some("") {
                    let _ = ui.selectable_label(true, "written out").on_hover_text("Your agent wrote this bass line note by note. Pick a style to replace it.");
                }
                // Only the styles that fit the part's beats in a bar (a waltz bass in a 4/4 part is no help).
                let other_meter = |label: &str| ["3/4", "6/8", "4/4", "5/4", "7/8"].iter().any(|m| label.contains(m) && !m.starts_with(&sec.beats.to_string()));
                for st in band::bass::builtin_styles().into_iter().filter(|st| !other_meter(&st.label)) {
                    let on = now.as_deref() == Some(st.name.as_str());
                    // A short name on the chip; the full description on hover.
                    let short = st.label.split(':').next().unwrap_or(&st.label).trim().to_string();
                    if ui.selectable_label(on, &short).on_hover_text(&st.label).clicked() && !on {
                        self.call_undo("set_bass", json!({"section": id, "style": st.name}), format!("{name}: the bass now plays {}.", short.to_lowercase()), then_loop.clone());
                    }
                }
                if ui.selectable_label(now.is_none(), "none").clicked() && now.is_some() {
                    self.call_undo("remove_from_song", json!({"section": id, "part": "bass"}), format!("{name} has no bass now."), then_loop.clone());
                }
            });
            ui.end_row();

            // Each note part plays an instrument of its own: pick another and only the sound changes.
            for lane in ["guitar", "keys", "lead"] {
                let Some((_, current)) = sec.parts.iter().find(|(l, _)| l == lane) else { continue };
                ui.label(RichText::new(format!("{} part", lane_title(lane))).weak());
                let mut pick = None;
                egui::ComboBox::from_id_salt(("part-inst", id.as_str(), lane)).selected_text(inst_title(current)).width(200.0).show_ui(ui, |ui| {
                    for (n, about) in inst::list() {
                        if ui.selectable_label(&n == current, inst_title(&n)).on_hover_text(about).clicked() && &n != current {
                            pick = Some(n);
                        }
                    }
                });
                if let Some(n) = pick {
                    self.call_undo("set_part", json!({"section": id, "part": lane, "instrument": n}), format!("{name}: the {lane} part now plays on {}.", inst_title(&n).to_lowercase()), then_loop.clone());
                }
                ui.end_row();
            }

            ui.label(RichText::new("Drums").weak());
            ui.horizontal(|ui| {
                if ui.button(if sec.drums { "Change the drums" } else { "Add drums" }).on_hover_text("Opens the Drums panel for this part: grooves, one-click changes, feel, tapping in.").clicked() {
                    self.want_panel = Some(super::Tab::Drums);
                }
            });
            ui.end_row();
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Play over this part and press K to keep a take on it. Your agent can change anything here too: ask it in plain words, e.g. \"make the chorus drums busier\".").weak().small());
    }
}

fn lane_title(lane: &str) -> &'static str {
    match lane {
        "guitar" => "Guitar",
        "keys" => "Keys",
        "lead" => "Lead",
        _ => "Other",
    }
}

/// An instrument's name as a person says it.
pub(crate) fn inst_title(name: &str) -> String {
    match name {
        "keys" => "Electric piano".into(),
        "lead" => "Synth lead".into(),
        "sax" => "Tenor sax".into(),
        "synth-bass" => "Synth bass".into(),
        n => {
            let n = n.replace('-', " ");
            let mut c = n.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}
