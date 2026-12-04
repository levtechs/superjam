//! The Blocks panel: the blocks on each band part that plays, each track and each group or echo, in the Song tab's
//! order, then the whole mix's; the Add menu and a card per block.

use super::*;
use super::mixer::{lane_title, the_lane};
use super::tracks::TracksView;
use ::song::tracks::{Bus, Fx, Track};

impl St {
    pub(super) fn blocks_panel(&mut self, ui: &mut Ui) {
        let Some(view) = self.view.clone() else {
            let text = self.opening();
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(text).weak());
            });
            return;
        };
        let tv = view.tracks.clone();
        let any_fx = tv.as_ref().is_some_and(|tv| tv.tracks.iter().any(|t| !t.fx.is_empty()) || tv.buses.iter().any(|b| !b.fx.is_empty()));
        ui.horizontal_wrapped(|ui| {
            self.add_menu(ui, &view);
            if view.chains.iter().any(|c| !c.blocks.is_empty()) || self.dry {
                ui.separator();
                let mut changed = false;
                let what = if any_fx { "the band's blocks" } else { "every block" };
                changed |= ui.selectable_value(&mut self.dry, false, "With blocks").on_hover_text(format!("Everything with {what} working")).changed();
                changed |= ui.selectable_value(&mut self.dry, true, "Without").on_hover_text(format!("The same with {what} off, to compare")).changed();
                if changed {
                    self.push_all();
                    self.say(if self.dry { "The band's blocks are off. \"With blocks\" puts them back." } else { "The band's blocks are working again." }, false);
                }
            }
            let drafts = view.blocks().filter(|(_, _, b)| b.draft).count();
            if drafts > 0 {
                ui.add_space(8.0);
                widgets::tag(ui, &format!("{drafts} draft{}", if drafts == 1 { "" } else { "s" }), DRAFT).on_hover_text("Waiting for you: Keep or Discard on each yellow card.");
            }
        });
        ui.add_space(4.0);
        if view.blocks().next().is_none() && !any_fx {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("No blocks yet").heading());
                ui.add_space(6.0);
                ui.label(RichText::new("A block changes one sound in one way, with one slider for how much.").weak());
                ui.label(RichText::new("Ask your agent (\"make the piano warmer\") or pick one with Add block.").weak());
            });
            return;
        }
        // The band parts that play. A part that plays nothing (its notes became a track, or the song never used it)
        // gets no heading: its blocks change nothing, so each says so in one line, with a way to move it.
        let shown: Option<Vec<&str>> = view.song.as_ref().map(|song| self.band_rows(&view, song).iter().map(|(l, _)| *l).collect());
        let plays = |target: &str| match (super::song::row_of_target(target), &shown) {
            (Some(row), Some(rows)) => rows.contains(&row),
            _ => true,
        };
        let mut act: Act = None;
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            let wide = ui.available_width() >= 640.0;
            let mut placed: Vec<usize> = vec![];
            // In the Song tab's order: each band part (with the single drums after the drums), the tracks made from
            // it right after it, then the other tracks, the groups and echoes, and the whole mix last.
            for lane in super::song::band_parts() {
                for (c, chain) in view.chains.iter().enumerate() {
                    if chain.target == "master" || chain.blocks.is_empty() || super::song::row_of_target(chain.target) != Some(lane) {
                        continue;
                    }
                    if plays(chain.target) {
                        self.chain_ui(ui, wide, &view, c);
                    } else {
                        self.unheard(ui, &view, c, tv.as_deref());
                    }
                }
                if let Some(tv) = &tv {
                    for (i, t) in tv.tracks.iter().enumerate().filter(|(_, t)| super::tracks::from_lane(t) == Some(lane)) {
                        placed.push(i);
                        self.owner_ui(ui, wide, tv, Owner::Track(t), &mut act);
                    }
                }
            }
            if let Some(tv) = &tv {
                for (_, t) in tv.tracks.iter().enumerate().filter(|(i, _)| !placed.contains(i)) {
                    self.owner_ui(ui, wide, tv, Owner::Track(t), &mut act);
                }
                for b in &tv.buses {
                    self.owner_ui(ui, wide, tv, Owner::Bus(b), &mut act);
                }
            }
            if let Some(c) = view.chains.iter().position(|ch| ch.target == "master" && !ch.blocks.is_empty()) {
                self.chain_ui(ui, wide, &view, c);
            }
        });
        if let Some((tool, args, say, label)) = act {
            self.track_call(&tool, args, say, label);
        }
    }

    /// One band chain: its heading and its cards, top to bottom in a narrow panel, left to right in a wide one.
    fn chain_ui(&mut self, ui: &mut Ui, wide: bool, view: &View, c: usize) {
        let chain = &view.chains[c];
        let colour = target_colour(chain.target);
        let title = lane_title(view, chain.target);
        let n = chain.blocks.len();
        lay_out(ui, wide, &title, colour, n, |ui, b| self.card(ui, view, c, b, &view.chains[c].blocks[b], colour, n));
    }

    /// A track's or a group's own effects, as cards under its name. Nothing for one with none.
    fn owner_ui(&mut self, ui: &mut Ui, wide: bool, tv: &TracksView, owner: Owner, act: &mut Act) {
        let fx = owner.fx();
        if fx.is_empty() {
            return;
        }
        let colour = owner.colour();
        let n = fx.len();
        lay_out(ui, wide, owner.name(), colour, n, |ui, i| self.fx_card(ui, tv, owner, i, colour, act));
    }

    /// A band block that changes nothing you can hear: one line, with Move to (a track) and Remove on right-click.
    fn unheard(&mut self, ui: &mut Ui, view: &View, c: usize, tv: Option<&TracksView>) {
        let chain = &view.chains[c];
        let lane = the_lane(view, chain.target);
        let row = super::song::row_of_target(chain.target);
        // The tracks that most likely took this part's place first: one made from it, then one playing its role.
        let mut to: Vec<&Track> = vec![];
        if let Some(tv) = tv {
            to.extend(tv.tracks.iter().filter(|t| row.is_some() && super::tracks::from_lane(t) == row));
            let made: Vec<&str> = to.iter().map(|t| t.id.as_str()).collect();
            let by_role: Vec<&Track> = tv.tracks.iter().filter(|t| row.is_some_and(|r| role_lane(&t.role) == Some(r)) && !made.contains(&t.id.as_str())).collect();
            to.extend(by_role);
        }
        let mut remove: Option<usize> = None;
        let mut moved: Option<(usize, String)> = None;
        for (b, block) in chain.blocks.iter().enumerate() {
            let text = format!("{} is on {lane}, which plays nothing in this song.", block.name);
            let r = ui.add(egui::Label::new(RichText::new(text).weak().italics()).truncate().sense(egui::Sense::click()));
            let tip = match to.first() {
                Some(t) => format!("It changes nothing you can hear. Right-click to move it to {}.", t.name),
                None => "It changes nothing you can hear. Right-click to move it to a track or to remove it.".to_string(),
            };
            r.on_hover_text(tip).context_menu(|ui| {
                for t in &to {
                    if ui.button(format!("Move to {}", t.name)).clicked() {
                        moved = Some((b, t.id.clone()));
                        ui.close();
                    }
                }
                if let Some(tv) = tv {
                    let others: Vec<&Track> = tv.tracks.iter().filter(|t| !to.iter().any(|x| x.id == t.id)).collect();
                    if !others.is_empty() {
                        ui.menu_button(if to.is_empty() { "Move to" } else { "Move to another" }, |ui| {
                            for t in others {
                                if ui.button(&t.name).clicked() {
                                    moved = Some((b, t.id.clone()));
                                    ui.close();
                                }
                            }
                        });
                    }
                }
                ui.separator();
                if ui.button("Remove").clicked() {
                    remove = Some(b);
                    ui.close();
                }
            });
        }
        if let Some(b) = remove {
            let block = &chain.blocks[b];
            self.call_undo("remove_block", json!({ "block": block.id }), format!("Removed {}.", block.name), None);
        }
        if let (Some((b, id)), Some(tv)) = (moved, tv) {
            let block = chain.blocks[b].clone();
            let Some(t) = tv.track(&id) else { return };
            let mut fx = t.fx.clone();
            let options = block.options.iter().map(|o| (o.spec.id.clone(), o.value)).collect();
            fx.push(Fx { block: block.id.clone(), name: String::new(), slider: Some(block.slider), options, bypass: false });
            // Onto the track first, then off the band part: two steps, so Undo twice puts it back where it was.
            self.track_call("set_track", json!({ "track": t.id, "fx": fx }), format!("Moved {} to {}: it changes {} now.", block.name, t.name, t.name), format!("moving {} to {}", block.name, t.name));
            // Said again when the second step is done, so the last line is the move, not the tool's own words.
            self.call_say("remove_block", json!({ "block": block.id }), format!("Moved {} to {}: it changes {} now.", block.name, t.name, t.name));
        }
    }

    fn add_menu(&mut self, ui: &mut Ui, view: &View) {
        // Where: a band part that plays, a track, a group or echo, or the whole mix. What: a ready-made block that suits it.
        enum To {
            Band(&'static str),
            Track(String, String),
            Bus(String),
        }
        let mut pick: Option<(&'static str, To)> = None;
        let shown: Option<Vec<&str>> = view.song.as_ref().map(|song| self.band_rows(view, song).iter().map(|(l, _)| *l).collect());
        let tv = view.tracks.clone();
        let recipes = |ui: &mut Ui, kind: &str| -> Option<&'static str> {
            let mut got = None;
            for r in sj::guide::RECIPES.iter().filter(|r| suits(r.id, kind)) {
                let m = r.parsed();
                ui.set_min_width(300.0);
                if ui.button(RichText::new(&m.name).strong()).on_hover_text(&m.description).clicked() {
                    got = Some(r.id);
                    ui.close();
                }
                // What it does, under its name: "Juice" or "Glue" alone tells a newcomer nothing.
                ui.add(egui::Label::new(RichText::new(&m.description).small().weak()).wrap());
                ui.add_space(3.0);
            }
            got
        };
        ui.menu_button(RichText::new("+  Add block").strong(), |ui| {
            ui.label(RichText::new("Which sound should it change?").weak().small());
            for (i, t) in TARGETS.iter().enumerate() {
                let plays = match (super::song::row_of_target(t), &shown) {
                    (Some(row), Some(rows)) => rows.contains(&row),
                    _ => true,
                };
                if (i < SOURCES.len() && view.silent[i]) || !plays || *t == "master" {
                    continue;
                }
                ui.menu_button(RichText::new(lane_title(view, t)).color(target_colour(t)), |ui| {
                    if let Some(r) = recipes(ui, t) {
                        pick = Some((r, To::Band(t)));
                    }
                });
            }
            if let Some(tv) = &tv {
                for t in &tv.tracks {
                    let kind = super::tracks::from_lane(t).or_else(|| role_lane(&t.role)).unwrap_or("keys");
                    ui.menu_button(RichText::new(&t.name).color(super::tracks::track_colour(t)), |ui| {
                        if let Some(r) = recipes(ui, kind) {
                            pick = Some((r, To::Track(t.id.clone(), t.name.clone())));
                        }
                    });
                }
                for b in &tv.buses {
                    ui.menu_button(RichText::new(&b.name).color(BRAND), |ui| {
                        if let Some(r) = recipes(ui, "master") {
                            pick = Some((r, To::Bus(b.name.clone())));
                        }
                    });
                }
            }
            ui.menu_button(RichText::new("Everything").color(target_colour("master")), |ui| {
                if let Some(r) = recipes(ui, "master") {
                    pick = Some((r, To::Band("master")));
                }
            });
        });
        let Some((recipe, to)) = pick else { return };
        let m = sj::guide::recipe(recipe).map(|r| r.parsed());
        let (default_target, name) = m.map(|m| (m.target, m.name)).unwrap_or_default();
        let fx = |list: &[Fx]| -> Vec<Fx> {
            let mut v = list.to_vec();
            // A second one of the same block needs a name of its own (curves tell them apart by it).
            let n = v.iter().filter(|f| f.block == recipe).count();
            v.push(Fx { block: recipe.to_string(), name: if n == 0 { String::new() } else { format!("{recipe}-{}", n + 1) }, slider: None, options: Default::default(), bypass: false });
            v
        };
        match to {
            To::Band(target) => {
                let mut over = json!({ "target": target });
                if default_target != target {
                    over["id"] = json!(format!("{recipe}-{target}"));
                }
                let to = the_lane(view, target);
                self.say(format!("Adding {name} to {to}…"), false);
                self.call_say("create_block", json!({ "recipe": recipe, "manifest": over }), format!("Added {name} to {to}. Its slider says how much; right-click it to remove it."));
            }
            To::Track(id, tname) => {
                let Some(t) = tv.as_ref().and_then(|tv| tv.track(&id)) else { return };
                self.track_call("set_track", json!({ "track": id, "fx": fx(&t.fx) }), format!("Added {name} to {tname}. Its slider says how much; right-click it to remove it."), format!("adding {name} to {tname}"));
            }
            To::Bus(bname) => {
                let Some(b) = tv.as_ref().and_then(|tv| tv.buses.iter().find(|b| b.name == bname)) else { return };
                self.track_call("set_bus", json!({ "name": bname, "fx": fx(&b.fx) }), format!("Added {name} to {bname}. Its slider says how much; right-click it to remove it."), format!("adding {name} to {bname}"));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn card(&mut self, ui: &mut Ui, view: &View, c: usize, b: usize, block: &BlockView, colour: Color32, count: usize) {
        let off = self.bypassed.contains(&block.id);
        let live = !off && !self.dry;
        let slot = view.slot_of(c, b);
        let shared = self.remote.shared.clone();
        let relaxed = std::sync::atomic::Ordering::Relaxed;
        let fault = if slot < engine::MAX_BLOCKS { shared.fault[slot].load(relaxed) } else { 0 };
        let stroke = if fault != 0 {
            Stroke::new(1.5, BAD)
        } else if block.draft {
            Stroke::new(1.5, DRAFT)
        } else {
            Stroke::new(1.0, dim(colour, if live { 0.55 } else { 0.3 }))
        };
        // Another card of the same chain dragged over this one: it goes here when let go.
        let dragged = egui::DragAndDrop::payload::<(usize, usize)>(ui.ctx()).filter(|p| p.0 == c && p.1 != b);
        let frame = egui::Frame::new().fill(ui.visuals().faint_bg_color).stroke(stroke).corner_radius(8).inner_margin(egui::Margin::same(10));
        let mut remove = false;
        let shown = frame.show(ui, |ui| { ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 26.0).clamp(150.0, 232.0));
            ui.horizontal(|ui| {
                // The name is the handle: drag it onto another card to move the block there; right-click for Remove.
                let name = ui.add(egui::Label::new(RichText::new(&block.name).strong().size(14.5).color(if live { ui.visuals().strong_text_color() } else { ui.visuals().weak_text_color() })).truncate().sense(egui::Sense::click_and_drag()));
                let name = if count > 1 { name.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("Drag onto another block to change the order. Right-click to remove it.") } else { name.on_hover_text("Right-click to remove it.") };
                if count > 1 {
                    name.dnd_set_drag_payload((c, b));
                    if name.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    }
                }
                name.context_menu(|ui| {
                    if ui.button("Remove").clicked() {
                        remove = true;
                        ui.close();
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut on = !off;
                    let toggle = if self.dry {
                        ui.add_enabled(false, egui::Button::new("Off")).on_disabled_hover_text("All blocks are off (\"Without\" at the top of this panel).")
                    } else {
                        ui.toggle_value(&mut on, if off { "Off" } else { "On" }).on_hover_text("Switch this block off to hear the difference. This is not saved.")
                    };
                    if toggle.changed() {
                        self.set_block_on(c, b, block, on);
                    }
                });
            });
            // One line; the whole text on hover.
            ui.add(egui::Label::new(RichText::new(&block.description).small().weak()).truncate()).on_hover_text(&block.description);
            ui.add_space(4.0);

            // The slider.
            let mut v = self.slider_value(block);
            let label = format!("{} {}", block.name, block.spec.label);
            let r = widgets::strength(ui, &mut v, block.spec.bipolar, colour, &label, live);
            if r.changed() {
                self.edits.insert(key_slider(&block.id), Edit { value: v, at: Instant::now() });
                let heard = if live { v } else { 0.0 };
                let _ = self.remote.send(Msg::Slider { chain: c as u8, block: b as u8, value: heard });
            }
            if r.drag_stopped() || r.clicked() || r.double_clicked() || (r.changed() && !r.dragged() && r.has_focus()) {
                self.call("set_slider", json!({ "block": block.id, "value": v }));
            }
            ui.horizontal(|ui| {
                let (neg, pos) = (&block.spec.neg_label, &block.spec.pos_label);
                let left = if block.spec.bipolar { if neg.is_empty() { "less" } else { neg.as_str() } } else { "off" };
                let right = if pos.is_empty() { "more" } else { pos.as_str() };
                ui.label(RichText::new(left).small().weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(right).small().weak());
                    ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                        let text = if v == 0.0 { "off".to_string() } else if block.spec.bipolar { pct(v) } else { format!("{}%", (v * 100.0).round() as i32) };
                        ui.label(RichText::new(text).small().strong());
                    });
                });
            });

            // Options.
            for (o, opt) in block.options.iter().enumerate() {
                let key = key_option(&block.id, &opt.spec.id);
                let mut val = self.edits.get(&key).map(|e| e.value).unwrap_or(opt.value);
                let before = val;
                let mut commit = false;
                ui.horizontal(|ui| {
                    let unit = if opt.spec.unit.is_empty() { String::new() } else { format!(" {}", opt.spec.unit) };
                    // A person reads "how far along", not decibels or hertz: the exact figure is in the hint.
                    let span = (opt.max - opt.min).abs().max(1e-9);
                    let along = (((val - opt.min) / span) * 100.0).round().clamp(0.0, 100.0) as i32;
                    let exact = if (val - val.round()).abs() < 0.005 { format!("{}", val.round() as i64) } else { format!("{val:.2}") };
                    let hint = if opt.spec.choices.is_empty() { format!("{}: {along}% of the way up. Exactly {exact}{unit}; it goes from {} to {}{unit}.", opt.spec.label, opt.min, opt.max) } else { format!("{}: {}", opt.spec.label, opt.spec.choices.join(", ")) };
                    ui.label(RichText::new(&opt.spec.label).small()).on_hover_text(hint);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if opt.spec.choices.is_empty() {
                            // Shorter on a narrow card, so the label before it is never covered.
                            ui.spacing_mut().slider_width = (ui.available_width() - 48.0).clamp(40.0, 96.0);
                            ui.add_sized([36.0, ui.spacing().interact_size.y], egui::Label::new(RichText::new(format!("{along}%")).small().weak())).on_hover_text(format!("Exactly {exact}{unit}"));
                            let s = egui::Slider::new(&mut val, opt.min..=opt.max).show_value(false);
                            let r = ui.add(s).on_hover_text(format!("Exactly {exact}{unit}"));
                            commit = r.drag_stopped() || (r.changed() && !r.dragged());
                        } else {
                            let cur = (val.round() as usize).min(opt.spec.choices.len() - 1);
                            egui::ComboBox::from_id_salt(("opt", &block.id, &opt.spec.id)).selected_text(&opt.spec.choices[cur]).width(110.0).show_ui(ui, |ui| {
                                for (i, name) in opt.spec.choices.iter().enumerate() {
                                    if ui.selectable_label(i == cur, name).clicked() {
                                        val = i as f32;
                                        commit = true;
                                    }
                                }
                            });
                        }
                    });
                });
                if val != before {
                    self.edits.insert(key.clone(), Edit { value: val, at: Instant::now() });
                    let _ = self.remote.send(Msg::Opt { chain: c as u8, block: b as u8, option: o as u8, value: val });
                }
                if commit {
                    let value = if opt.spec.choices.is_empty() { json!(val) } else { json!(opt.spec.choices[(val.round() as usize).min(opt.spec.choices.len() - 1)]) };
                    self.call("set_option", json!({ "block": block.id, "option": opt.spec.id, "value": value }));
                }
            }

            // Draft, problems, cost.
            if block.draft {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let who = if block.by.is_empty() { "an agent" } else { block.by.as_str() };
                    let text = match block.accepted {
                        Some(a) => format!("Version {} by {who}; you kept version {a}.", block.version),
                        None => format!("Made by {who}."),
                    };
                    widgets::tag(ui, "DRAFT", DRAFT).on_hover_text(text);
                    if ui.add(egui::Button::new(RichText::new("Keep").strong().color(Color32::from_gray(20))).fill(DRAFT)).clicked() {
                        self.call_say("accept", json!({ "block": block.id }), format!("Kept {}.", block.name));
                    }
                    let no = if block.accepted.is_some() { "Go back" } else { "Discard" };
                    if ui.button(no).clicked() {
                        let say = if block.accepted.is_some() { format!("{} is back to the version you kept.", block.name) } else { format!("Discarded {}.", block.name) };
                        self.call_undo("reject", json!({ "block": block.id }), say, None);
                    }
                });
            }
            if fault != 0 {
                let why = match fault {
                    1 => "Switched off: it produced a broken signal.",
                    2 => "Switched off: its code crashed.",
                    _ => "Switched off: it was too slow to keep up.",
                };
                ui.label(RichText::new(why).small().color(BAD));
            } else if slot < engine::MAX_BLOCKS {
                let load = f32::from_bits(shared.load[slot].load(relaxed));
                if load > 0.1 {
                    ui.label(RichText::new(format!("heavy: {:.0}% of the sound engine's time", load * 100.0)).small().color(DRAFT));
                }
            }
        }); });
        let card = shown.response;
        if dragged.is_some() && card.contains_pointer() {
            ui.painter().rect_stroke(card.rect.expand(2.0), 9, Stroke::new(2.0, BRAND), egui::StrokeKind::Outside);
        }
        if let Some(p) = card.dnd_release_payload::<(usize, usize)>().filter(|p| p.0 == c && p.1 != b) {
            let from = &view.chains[c].blocks[p.1];
            let say = format!("Moved {} {}.", from.name, if p.1 < b { "later" } else { "earlier" });
            self.call_undo("move_block", json!({ "block": from.id, "position": b + 1 }), say, None);
        }
        // Delete over a card removes it (Undo brings it back), as Remove does.
        if card.contains_pointer() && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
            remove = true;
        }
        if remove {
            self.call_undo("remove_block", json!({ "block": block.id }), format!("Removed {}.", block.name), None);
        }
    }
}

/// Whether a ready-made block makes sense on a sound: the Add menu offers only these.
fn suits(recipe: &str, target: &str) -> bool {
    let drum_hit = matches!(target, "kick" | "snare" | "toms");
    match recipe {
        "transient-shaper" => drum_hit || target == "drums",
        "body-lift" | "tighten" => drum_hit,
        "weight" => matches!(target, "kick" | "toms" | "bass"),
        "crack" => target == "snare",
        "glue-compress" => matches!(target, "drums" | "master" | "keys" | "guitar" | "bass" | "voice"),
        "amp-crunch" => matches!(target, "guitar" | "keys" | "lead" | "bass"),
        "chorus-wide" => matches!(target, "guitar" | "keys" | "lead" | "voice"),
        "slap-echo" => matches!(target, "guitar" | "keys" | "lead" | "snare" | "voice"),
        "bass-octave" => matches!(target, "guitar" | "lead"),
        "room" => !matches!(target, "master" | "bass"),
        "air" => !matches!(target, "kick" | "bass"),
        _ => true,
    }
}

impl St {
    /// Switches block `b` of chain `c` on or off for listening (not saved), as its card's On button does.
    pub(super) fn set_block_on(&mut self, c: usize, b: usize, block: &crate::builder::BlockView, on: bool) {
        if on {
            self.bypassed.remove(&block.id);
        } else {
            self.bypassed.insert(block.id.clone());
        }
        let v = if on && !self.dry { self.slider_value(block) } else { 0.0 };
        let _ = self.remote.send(Msg::Slider { chain: c as u8, block: b as u8, value: v });
    }
    /// One effect on a track or a group: the same card as a band block's (On, its slider, its options, drag the
    /// name to reorder, right-click or Delete to remove), but saved in the song, so every change can be undone.
    #[allow(clippy::too_many_arguments)]
    fn fx_card(&mut self, ui: &mut Ui, tv: &TracksView, owner: Owner, i: usize, colour: Color32, act: &mut Act) {
        let list = owner.fx();
        let f = &list[i];
        let info = fx_info(&tv.dir, tv.rev, f);
        let live = !f.bypass;
        let who = owner.name().to_string();
        let set = |fx: Vec<Fx>, say: String, label: String| -> Act { Some(owner.call(fx, say, label)) };
        let tag = owner.key();
        let dragged = egui::DragAndDrop::payload::<(String, usize)>(ui.ctx()).filter(|p| p.0 == tag && p.1 != i);
        let stroke = Stroke::new(1.0, dim(colour, if live { 0.55 } else { 0.3 }));
        let frame = egui::Frame::new().fill(ui.visuals().faint_bg_color).stroke(stroke).corner_radius(8).inner_margin(egui::Margin::same(10));
        let mut remove = false;
        let shown = frame.show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 26.0).clamp(150.0, 232.0));
                ui.horizontal(|ui| {
                    let text = RichText::new(&info.name).strong().size(14.5).color(if live { ui.visuals().strong_text_color() } else { ui.visuals().weak_text_color() });
                    let name = ui.add(egui::Label::new(text).truncate().sense(egui::Sense::click_and_drag()));
                    let name = if list.len() > 1 { name.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("Drag onto another block to change the order. Right-click to remove it.") } else { name.on_hover_text("Right-click to remove it.") };
                    if list.len() > 1 {
                        name.dnd_set_drag_payload((tag.clone(), i));
                        if name.dragged() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        }
                    }
                    name.context_menu(|ui| {
                        if ui.button("Remove").clicked() {
                            remove = true;
                            ui.close();
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut on = live;
                        if ui.toggle_value(&mut on, if live { "On" } else { "Off" }).on_hover_text(format!("Switch it off to hear {who} without it. Undo puts it back.")).changed() {
                            let mut fx = list.to_vec();
                            fx[i].bypass = !on;
                            let say = if on { format!("{} is on again for {who}.", info.name) } else { format!("{} is off for {who}; click On to bring it back.", info.name) };
                            *act = set(fx, say, format!("{} on {who}", info.name));
                        }
                    });
                });
                if !info.description.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&info.description).small().weak()).truncate()).on_hover_text(&info.description);
                }
                ui.add_space(4.0);
                let key = format!("fx:{tag}:{}", f.label());
                let stored = f.slider.unwrap_or(info.spec.default);
                let mut v = self.edits.get(&key).map(|e| e.value).unwrap_or(stored);
                let r = widgets::strength(ui, &mut v, info.spec.bipolar, colour, &format!("{} {}", info.name, info.spec.label), live);
                if r.changed() {
                    self.edits.insert(key.clone(), Edit { value: v, at: Instant::now() });
                }
                if (r.drag_stopped() || r.clicked() || r.double_clicked() || (r.changed() && !r.dragged() && r.has_focus())) && v != stored {
                    let mut fx = list.to_vec();
                    fx[i].slider = Some(v);
                    *act = set(fx, format!("Set {} on {who}. Undo puts it back.", info.name), format!("the slider of {} on {who}", info.name));
                }
                ui.horizontal(|ui| {
                    let (neg, pos) = (&info.spec.neg_label, &info.spec.pos_label);
                    let left = if info.spec.bipolar { if neg.is_empty() { "less" } else { neg.as_str() } } else { "off" };
                    let right = if pos.is_empty() { "more" } else { pos.as_str() };
                    ui.label(RichText::new(left).small().weak());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(right).small().weak());
                        ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                            let text = if v == 0.0 { "off".to_string() } else if info.spec.bipolar { pct(v) } else { format!("{}%", (v * 100.0).round() as i32) };
                            ui.label(RichText::new(text).small().strong());
                        });
                    });
                });
                for opt in &info.options {
                    let okey = format!("{key}:{}", opt.spec.id);
                    let stored = f.options.get(&opt.spec.id).copied().unwrap_or(opt.value).clamp(opt.min, opt.max);
                    let mut val = self.edits.get(&okey).map(|e| e.value).unwrap_or(stored);
                    let before = val;
                    let mut commit = false;
                    ui.horizontal(|ui| {
                        let unit = if opt.spec.unit.is_empty() { String::new() } else { format!(" {}", opt.spec.unit) };
                        let span = (opt.max - opt.min).abs().max(1e-9);
                        let along = (((val - opt.min) / span) * 100.0).round().clamp(0.0, 100.0) as i32;
                        let exact = if (val - val.round()).abs() < 0.005 { format!("{}", val.round() as i64) } else { format!("{val:.2}") };
                        ui.label(RichText::new(&opt.spec.label).small()).on_hover_text(format!("{}: {along}% of the way up. Exactly {exact}{unit}.", opt.spec.label));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if opt.spec.choices.is_empty() {
                                ui.spacing_mut().slider_width = (ui.available_width() - 48.0).clamp(40.0, 96.0);
                                ui.add_sized([36.0, ui.spacing().interact_size.y], egui::Label::new(RichText::new(format!("{along}%")).small().weak())).on_hover_text(format!("Exactly {exact}{unit}"));
                                let r = ui.add(egui::Slider::new(&mut val, opt.min..=opt.max).show_value(false)).on_hover_text(format!("Exactly {exact}{unit}"));
                                commit = r.drag_stopped() || (r.changed() && !r.dragged());
                            } else {
                                let cur = (val.round() as usize).min(opt.spec.choices.len() - 1);
                                egui::ComboBox::from_id_salt(("fx-opt", &okey)).selected_text(&opt.spec.choices[cur]).width(110.0).show_ui(ui, |ui| {
                                    for (k, name) in opt.spec.choices.iter().enumerate() {
                                        if ui.selectable_label(k == cur, name).clicked() {
                                            val = k as f32;
                                            commit = true;
                                        }
                                    }
                                });
                            }
                        });
                    });
                    if val != before {
                        self.edits.insert(okey, Edit { value: val, at: Instant::now() });
                    }
                    if commit && val != stored {
                        let mut fx = list.to_vec();
                        fx[i].options.insert(opt.spec.id.clone(), val);
                        *act = set(fx, format!("Changed {} of {} on {who}.", opt.spec.label.to_lowercase(), info.name), format!("{} of {} on {who}", opt.spec.label.to_lowercase(), info.name));
                    }
                }
            });
        });
        let card = shown.response;
        if dragged.is_some() && card.contains_pointer() {
            ui.painter().rect_stroke(card.rect.expand(2.0), 9, Stroke::new(2.0, BRAND), egui::StrokeKind::Outside);
        }
        if let Some(p) = card.dnd_release_payload::<(String, usize)>().filter(|p| p.0 == tag && p.1 != i) {
            let mut fx = list.to_vec();
            let moving = fx.remove(p.1);
            let name = fx_info(&tv.dir, tv.rev, &moving).name;
            fx.insert(i, moving);
            *act = set(fx, format!("Moved {name} {} on {who}.", if p.1 < i { "later" } else { "earlier" }), format!("the order of {who}'s blocks"));
        }
        if card.contains_pointer() && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
            remove = true;
        }
        if remove {
            let mut fx = list.to_vec();
            fx.remove(i);
            *act = Some(owner.without(i, fx, format!("Removed {} from {who}.", info.name), format!("removing {} from {who}", info.name)));
        }
    }
}

/// What a block change on a track or group sends: (tool, args, status line, what Undo names).
pub(super) type Act = Option<(String, serde_json::Value, String, String)>;

/// Whose effects a card belongs to.
#[derive(Clone, Copy)]
enum Owner<'a> {
    Track(&'a Track),
    Bus(&'a Bus),
}

impl Owner<'_> {
    fn fx(&self) -> &[Fx] {
        match self {
            Owner::Track(t) => &t.fx,
            Owner::Bus(b) => &b.fx,
        }
    }
    fn name(&self) -> &str {
        match self {
            Owner::Track(t) => &t.name,
            Owner::Bus(b) => &b.name,
        }
    }
    fn colour(&self) -> Color32 {
        match self {
            Owner::Track(t) => super::tracks::track_colour(t),
            Owner::Bus(_) => BRAND,
        }
    }
    /// Tells two owners' cards apart (dragging stays within one).
    fn key(&self) -> String {
        match self {
            Owner::Track(t) => format!("t:{}", t.id),
            Owner::Bus(b) => format!("b:{}", b.name),
        }
    }
    fn curves(&self) -> &std::collections::BTreeMap<String, Vec<::song::tracks::Curve>> {
        match self {
            Owner::Track(t) => &t.curves,
            Owner::Bus(b) => &b.curves,
        }
    }
    /// Takes effect `i` off. Curves that move it go with it, in the same change (one Undo): a curve naming a
    /// block that is gone would stop the song from saving.
    fn without(&self, i: usize, fx: Vec<Fx>, say: String, label: String) -> (String, serde_json::Value, String, String) {
        let name = self.fx()[i].label();
        let (whole, sub) = (format!("fx:{name}"), format!("fx:{name}."));
        let moves = |c: &::song::tracks::Curve| c.param == whole || c.param.starts_with(&sub);
        let touched: serde_json::Map<String, serde_json::Value> = self
            .curves()
            .iter()
            .filter(|(_, cs)| cs.iter().any(moves))
            .map(|(sid, cs)| (sid.clone(), json!(cs.iter().filter(|c| !moves(c)).collect::<Vec<_>>())))
            .collect();
        if touched.is_empty() {
            return self.call(fx, say, label);
        }
        let entry = json!({ "name": self.name(), "fx": fx, "curves": touched });
        let change = match self {
            Owner::Track(_) => json!({ "tracks": [entry] }),
            Owner::Bus(_) => json!({ "buses": [entry] }),
        };
        let say = format!("{say} The ways it changed during the song went with it.");
        ("apply_song_change".into(), json!({ "change": change }), say, label)
    }
    fn call(&self, fx: Vec<Fx>, say: String, label: String) -> (String, serde_json::Value, String, String) {
        match self {
            Owner::Track(t) => ("set_track".into(), json!({ "track": t.id, "fx": fx }), say, label),
            Owner::Bus(b) => ("set_bus".into(), json!({ "name": b.name, "fx": fx }), say, label),
        }
    }
}

/// A heading and `n` cards with arrows between them: top to bottom when narrow, left to right when wide.
fn lay_out(ui: &mut Ui, wide: bool, title: &str, colour: Color32, n: usize, mut card: impl FnMut(&mut Ui, usize)) {
    let col = ui.visuals().weak_text_color();
    if !wide {
        ui.label(RichText::new(title).strong().color(colour));
        for b in 0..n {
            if b > 0 {
                let (r, _) = ui.allocate_exact_size(vec2(60.0, 14.0), egui::Sense::hover());
                ui.painter().arrow(r.center_top() + vec2(0.0, 1.0), vec2(0.0, 12.0), Stroke::new(1.5, col));
            }
            card(ui, b);
        }
        ui.add_space(12.0);
        return;
    }
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(78.0, 60.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(78.0);
            ui.add_space(10.0);
            ui.add(egui::Label::new(RichText::new(title).strong().color(colour)).wrap());
        });
        for b in 0..n {
            if b > 0 {
                // The sound goes from each block into the next.
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 60.0), egui::Sense::hover());
                ui.painter().arrow(r.left_center() + vec2(1.0, 8.0), vec2(12.0, 0.0), Stroke::new(1.5, col));
            }
            card(ui, b);
        }
    });
    ui.add_space(8.0);
}

/// The band part a track's role stands for ("chords" plays the keys' part, "vocal" the voice's).
fn role_lane(role: &str) -> Option<&'static str> {
    Some(match role {
        "drums" | "percussion" => "drums",
        "bass" => "bass",
        "guitar" => "guitar",
        "keys" | "chords" | "piano" | "pad" => "keys",
        "lead" => "lead",
        "voice" | "vocal" | "vocals" => "voice",
        _ => return None,
    })
}

/// What the window shows of one effect: its name, what it does, its slider and its options.
#[derive(Clone)]
pub(super) struct FxInfo {
    pub name: String,
    pub description: String,
    pub spec: pedal::manifest::SliderSpec,
    pub options: Vec<crate::builder::OptView>,
}

/// The effect a track or group names (a project block, newest version, or a ready-made one), read once per song
/// version. One that cannot be read shows its name and a plain slider.
pub(super) fn fx_info(dir: &std::path::Path, rev: u64, f: &Fx) -> FxInfo {
    use std::sync::{Mutex, OnceLock};
    type Memo = std::collections::HashMap<(std::path::PathBuf, u64, String), Option<pedal::manifest::Manifest>>;
    static MEMO: OnceLock<Mutex<Memo>> = OnceLock::new();
    let memo = MEMO.get_or_init(Default::default);
    let key = (dir.to_path_buf(), rev, f.block.clone());
    let m = {
        let mut m = memo.lock().unwrap();
        if m.len() > 512 {
            m.clear();
        }
        m.entry(key).or_insert_with(|| manifest_of(dir, &f.block)).clone()
    };
    let fallback = f.label().replace(['-', '_'], " ");
    let Some(m) = m else {
        return FxInfo { name: fallback, description: String::new(), spec: Default::default(), options: vec![] };
    };
    // Two of the same block on one track are told apart by the name the song gives each.
    let name = if m.name.is_empty() { fallback } else if !f.name.is_empty() && f.name != f.block { format!("{} ({})", m.name, f.name.replace(['-', '_'], " ")) } else { m.name.clone() };
    let options = m
        .options
        .iter()
        .map(|o| {
            let (min, max) = if o.choices.is_empty() { (o.min.unwrap_or(0.0), o.max.unwrap_or(1.0)) } else { (0.0, o.choices.len().saturating_sub(1) as f32) };
            let value = o.default.unwrap_or(min).clamp(min, max);
            crate::builder::OptView { spec: o.clone(), value, min, max }
        })
        .collect();
    FxInfo { name, description: m.description.clone(), spec: m.slider.clone(), options }
}

fn manifest_of(dir: &std::path::Path, id: &str) -> Option<pedal::manifest::Manifest> {
    let base = dir.join("blocks").join(id);
    if base.is_dir() {
        let v = std::fs::read_dir(&base).ok()?.filter_map(|e| e.ok()?.file_name().to_str()?.strip_prefix('v')?.parse::<u32>().ok()).max()?;
        return serde_json::from_str(&std::fs::read_to_string(base.join(format!("v{v}")).join("manifest.json")).ok()?).ok();
    }
    sj::guide::recipe(id).map(|r| r.parsed())
}
