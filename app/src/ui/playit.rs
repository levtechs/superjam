//! "Play it yourself": a part the agent wrote (a bass line, a second guitar, a
//! lead, keys), written out as chords and tab so the person can learn it, mute
//! the built-in one, play it, and keep their take in its place.

use super::St;
use super::jam::LANES;
use crate::builder::View;
use egui::{RichText, Ui};
use render::sources::SOURCES;
use serde_json::json;
use song::playtab::{self, PartTab};

/// What the window shows; kept in egui's memory so `St` needs no new fields.
#[derive(Clone, Default)]
struct PlayIt {
    open: bool,
    section: String,
    lane: Option<String>,
    /// Song version, section and lane the text below was worked out for.
    made_for: Option<(u64, String, Option<String>)>,
    /// The parts that have something written or generated, and whether the person has a take for each.
    lanes: Vec<(String, bool)>,
    tab: Option<Result<PartTab, String>>,
    /// Kinds of take of the person's that play in this section with no built-in part beside them.
    mine: Vec<String>,
    /// The part the person has just put their own take in place of: its tab stays up, with a way back.
    replaced: Option<String>,
    /// Built-in parts of this section the person replaced earlier, which can be brought back.
    back: Vec<String>,
}

fn id() -> egui::Id {
    egui::Id::new("play-it-yourself")
}

/// Whether the window is open: while it is, "Keep as" stays on the part being learned.
pub(super) fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<PlayIt>(id())).is_some_and(|p| p.open)
}

/// The part being learned, while the window is open: what is kept then goes on it.
pub(super) fn open_section(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<PlayIt>(id())).filter(|p| p.open && !p.section.is_empty()).map(|p| p.section)
}

/// What the part is called on screen.
fn part_name(lane: &str) -> &'static str {
    match lane {
        "bass" => "bass",
        "guitar" => "guitar",
        "keys" => "keys",
        _ => "lead",
    }
}

/// The "Keep as" choice in Jam for playing this part (keys are played on the guitar).
fn keep_lane(lane: &str) -> &'static str {
    match lane {
        "bass" => "bass",
        "lead" => "lead",
        _ => "guitar",
    }
}

impl St {
    /// The button in the Song tab's header row, shown while a section is looping.
    pub(super) fn playit_button(&mut self, ui: &mut Ui, view: &View) {
        let Some(sec) = view.section.clone() else { return };
        self.playit_button_for(ui, &sec);
    }

    /// The same, for a given part: learning it loops it.
    pub(super) fn playit_button_for(&mut self, ui: &mut Ui, sec: &str) {
        let sec = sec.to_string();
        if ui.button("Play a part myself").on_hover_text("Shows a part of this section as chords and tab, so you can learn it and play it yourself in place of the built-in one.").clicked() {
            let mut p: PlayIt = ui.data(|d| d.get_temp(id())).unwrap_or_default();
            if p.section != sec {
                p = PlayIt::default();
                p.section = sec.clone();
            }
            p.open = true;
            ui.data_mut(|d| d.insert_temp(id(), p));
            if self.view.as_ref().and_then(|v| v.section.as_deref()) != Some(sec.as_str()) {
                self.select(Some(sec.clone()));
            }
        }
    }

    /// The window itself; drawn every frame from the Song tab.
    pub(super) fn playit_window(&mut self, ctx: &egui::Context) {
        let Some(mut p) = ctx.data(|d| d.get_temp::<PlayIt>(id())) else { return };
        if !p.open {
            return;
        }
        let Some(view) = self.view.clone() else { return };
        let rev = view.song.as_ref().map(|s| s.rev).unwrap_or(0);
        // Work out the parts (and the tab) again whenever the song changes.
        let key = (rev, p.section.clone(), p.lane.clone());
        if p.made_for.as_ref() != Some(&key) {
            self.playit_refresh(&mut p);
            p.made_for = Some(key);
        }
        let title = Self::section_title(&view, &p.section).trim_matches('"').to_string();
        let mut open = true;
        let mut pick: Option<String> = None;
        egui::Window::new(format!("Play it yourself: {title}")).id(egui::Id::new("play-it-window")).open(&mut open).default_size([(ctx.content_rect().width() - 80.0).clamp(400.0, 1240.0), (ctx.content_rect().height() - 190.0).clamp(300.0, 560.0)]).default_pos([40.0, 64.0]).constrain_to(egui::Rect::from_min_max(egui::pos2(0.0, 56.0), ctx.content_rect().max - egui::vec2(0.0, 30.0))).resizable(true).collapsible(false).show(ctx, |ui| {
            let replaced = p.replaced.clone();
            if let Some(l) = &replaced {
                // The person has just put their own take in place of this part: the tab stays, with a way back.
                let name = part_name(l);
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Your own playing is now the {name} in {title}."));
                    let can = self.undo.as_ref().is_some_and(|u| u.0.starts_with("Your take plays in place of the built-in"));
                    if can {
                        if ui.button(format!("Use the built-in {name} again")).on_hover_text("The same as Undo: the built-in part comes back, and your take stays on top of it.").clicked() {
                            self.undo_now();
                        }
                    } else if p.back.contains(l) {
                        if ui.button(format!("Use the built-in {name} again")).on_hover_text("The built-in part comes back, and your take stays on top of it.").clicked() {
                            self.put_part(&p.section, l);
                        }
                    } else {
                        ui.label(RichText::new("The built-in one is no longer in this part; your agent can write it again.").weak());
                    }
                });
            } else if !p.back.is_empty() {
                // After a restart: the parts the person replaced earlier can still be brought back.
                for l in p.back.clone() {
                    let name = part_name(&l);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("Your own playing is the {name} in {title}."));
                        if ui.button(format!("Use the built-in {name} again")).on_hover_text("The built-in part comes back, and your take stays on top of it.").clicked() {
                            self.put_part(&p.section, &l);
                        }
                    });
                }
            } else if !p.mine.is_empty() {
                ui.label(RichText::new(format!("Your own playing is used for the {} here.", p.mine.join(" and "))).weak());
            }
            if p.lanes.is_empty() && replaced.is_none() && !p.back.is_empty() {
                ui.label(RichText::new("Nothing else in this part is played by the built-in band.").weak());
                return;
            }
            if p.lanes.is_empty() && replaced.is_none() {
                ui.label(format!("Nothing in {title} is played by the built-in band yet (only the drummer, or only your own takes), so there is no part to learn here."));
                return;
            }
            if !p.lanes.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(if replaced.is_some() { "Learn another part:" } else { "Which part do you want to play?" });
                    for (lane, _) in &p.lanes {
                        let on = p.lane.as_deref() == Some(lane.as_str());
                        if ui.selectable_label(on, playtab::lane_title(lane)).clicked() && !on {
                            pick = Some(lane.clone());
                        }
                    }
                });
            }
            let Some(lane) = p.lane.clone() else {
                ui.label(RichText::new("Pick a part to see its chords and tab.").weak());
                return;
            };
            ui.separator();
            if replaced.is_none() {
                self.playit_steps(ui, &view, &p, &lane);
                ui.separator();
            } else {
                ui.label(RichText::new("What the built-in one played, for reference:").weak());
            }
            match &p.tab {
                Some(Ok(t)) => {
                    ui.label(&t.header);
                    ui.label(RichText::new(&t.summary).strong());
                    egui::ScrollArea::both().id_salt("play-it-tab").auto_shrink([false, false]).show(ui, |ui| {
                        let mono = |s: &str| RichText::new(s).monospace();
                        ui.label(RichText::new("Chords").weak());
                        ui.add(egui::Label::new(mono(&t.chart)).extend());
                        ui.add_space(6.0);
                        ui.label(RichText::new("Tab").weak());
                        ui.add(egui::Label::new(mono(&t.tab)).extend());
                    });
                }
                Some(Err(e)) => {
                    ui.label(format!("This part cannot be written out: {e}"));
                }
                None => {}
            }
        });
        if let Some(l) = pick {
            p.lane = Some(l);
            p.replaced = None;
            p.made_for = None;
        }
        // Closing the window with the built-in part still silenced would leave a silent part and no sign why.
        if !open && p.replaced.is_none() {
            if let Some(l) = p.lane.as_deref() {
                let muted = SOURCES.iter().position(|s| *s == l).and_then(|i| view.mute.get(i).copied()).unwrap_or(false);
                if muted {
                    self.say(format!("The built-in {} is still silent. The M on its row in the Mixer brings it back.", part_name(l)), false);
                }
            }
        }
        p.open = open;
        ctx.data_mut(|d| d.insert_temp(id(), p));
    }

    /// The three steps: silence the built-in part, listen, use the take.
    fn playit_steps(&mut self, ui: &mut Ui, view: &View, p: &PlayIt, lane: &str) {
        let name = part_name(lane);
        let src = SOURCES.iter().position(|s| *s == lane);
        let muted = src.and_then(|i| view.mute.get(i).copied()).unwrap_or(false);
        let has_take = p.lanes.iter().any(|(l, t)| l == lane && *t);
        let keep = keep_lane(lane);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("1").strong());
            let label = if muted { format!("Bring back the built-in {name}") } else { format!("Silence the built-in {name} while I play") };
            if ui.add(egui::Button::new(label).selected(muted)).on_hover_text("Only its sound: the part stays in the song.").clicked() {
                let say = if muted { format!("The built-in {name} plays again.") } else { format!("The built-in {name} is silent. Play it yourself.") };
                self.call_say("set_mix", json!({"target": lane, "mute": !muted}), say);
            }
            ui.separator();
            ui.label(RichText::new("2").strong());
            let live = self.listening();
            if ui.add(egui::Button::new("Listen").selected(live)).on_hover_text("The same as Listen at the top: hears your instrument and remembers what you play.").clicked() {
                if let Some(i) = LANES.iter().position(|l| l.0 == keep) {
                    self.jam.lane = i;
                }
                if !live {
                    self.set_live(true);
                    if !self.playing {
                        self.toggle_play();
                    }
                    let how = if keep == "bass" { "Kept as \"Bass, from my guitar\": play it on the guitar, it is moved an octave down." } else if lane == "keys" { "Kept as a guitar part." } else { "" };
                    self.say(format!("Listening. Play the {name} along with the loop, then press K to keep your take on this part. {how}").trim_end().to_string(), false);
                } else {
                    self.set_live(false);
                }
            }
            ui.separator();
            ui.label(RichText::new("3").strong());
            let b = ui.add_enabled(has_take, egui::Button::new("Use my take instead of the built-in one"));
            let b = if has_take { b.on_hover_text(format!("Takes the built-in {name} out of this part of the song and lets your take play. Undo brings it back.")) } else { b.on_disabled_hover_text(format!("Play the {name} and press K first: then your take is here to use.")) };
            if b.clicked() {
                let sec = p.section.clone();
                // Remembered in the project, so the built-in part can come back even after a restart.
                let _ = crate::builder::remember_part(&self.project, &sec, lane);
                self.call_undo("remove_from_song", json!({"section": sec, "part": lane}), format!("Your take plays in place of the built-in {name}."), Some(sec.clone()));
                if muted {
                    self.call_say("set_mix", json!({"target": lane, "mute": false}), format!("Your take plays in place of the built-in {name}."));
                }
            }
        });
    }

    /// Brings back a built-in part that was remembered when the person's take replaced it.
    fn put_part(&mut self, section: &str, lane: &str) {
        if self.builder.jobs.send(crate::builder::Job::PutPart { section: section.to_string(), lane: lane.to_string() }).is_ok() {
            self.busy += 1;
            self.say(format!("Bringing the built-in {} back…", part_name(lane)), false);
        }
    }

    /// Reads the song and works out the parts and the chosen part's tab.
    fn playit_refresh(&self, p: &mut PlayIt) {
        let song = match song::store::load(&self.project) {
            Ok(Some(s)) => s,
            _ => {
                p.lanes.clear();
                p.tab = None;
                return;
            }
        };
        let Some(sec) = song.section(&p.section) else {
            p.lanes.clear();
            p.tab = None;
            return;
        };
        p.mine = sec.takes.iter().map(|t| t.lane.clone()).filter(|l| l != "voice" && !(if l == "bass" { sec.bass.is_some() } else { sec.parts.contains_key(l.as_str()) })).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        p.lanes = playtab::LANES
            .iter()
            .filter(|l| if **l == "bass" { sec.bass.is_some() } else { sec.parts.contains_key(**l) })
            .map(|l| (l.to_string(), sec.takes.iter().any(|t| t.lane == keep_lane(l))))
            .collect();
        // Parts the person replaced with a take of their own, which are still gone and still remembered.
        let remembered = crate::builder::replaced_parts(&self.project);
        p.back = playtab::LANES
            .iter()
            .filter(|l| remembered.contains_key(&format!("{}/{}", p.section, l)))
            .filter(|l| !(if **l == "bass" { sec.bass.is_some() } else { sec.parts.contains_key(**l) }))
            .filter(|l| sec.takes.iter().any(|t| t.lane == keep_lane(l)))
            .map(|l| l.to_string())
            .collect();
        // The part being learned has gone and a take of the person's stands in its place: keep its tab up.
        let gone = p.lane.clone().filter(|l| !p.lanes.iter().any(|x| &x.0 == l));
        let same_part = p.made_for.as_ref().is_some_and(|m| m.1 == p.section);
        if let Some(l) = gone {
            if same_part && matches!(p.tab, Some(Ok(_))) && sec.takes.iter().any(|t| t.lane == keep_lane(&l)) {
                p.replaced = Some(l);
                return;
            }
        }
        p.replaced = None;
        if p.lane.as_ref().is_some_and(|l| !p.lanes.iter().any(|x| &x.0 == l)) {
            p.lane = None;
        }
        if p.lane.is_none() && p.lanes.len() == 1 {
            p.lane = Some(p.lanes[0].0.clone());
        }
        p.tab = p.lane.as_ref().map(|l| match playtab::part_for_playing(&song, &p.section, l) {
            Ok(t) if t.notes == 0 => Err(format!("the built-in {} plays nothing in this part yet (it may need chords).", part_name(l))),
            Ok(t) => Ok(t),
            Err(e) => Err(format!("{e:#}")),
        });
    }
}
