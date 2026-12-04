//! The Blocks panel: each sound's chain of blocks, top to bottom, with the Add menu and a card per block.

use super::*;
use super::mixer::{lane_title, the_lane};

impl St {
    pub(super) fn blocks_panel(&mut self, ui: &mut Ui) {
        let Some(view) = self.view.clone() else {
            let text = self.opening();
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(text).weak());
            });
            return;
        };
        ui.horizontal_wrapped(|ui| {
            self.add_menu(ui, &view);
            if view.chains.iter().any(|c| !c.blocks.is_empty()) || self.dry {
                ui.separator();
                let mut changed = false;
                changed |= ui.selectable_value(&mut self.dry, false, "With blocks").on_hover_text("Everything with every block working").changed();
                changed |= ui.selectable_value(&mut self.dry, true, "Without").on_hover_text("The same with every block off, to compare").changed();
                if changed {
                    self.push_all();
                    self.say(if self.dry { "Every block is off: this is the band without them. \"With blocks\" puts them back." } else { "Every block is working again." }, false);
                }
            }
            let drafts = view.blocks().filter(|(_, _, b)| b.draft).count();
            if drafts > 0 {
                ui.add_space(8.0);
                widgets::tag(ui, &format!("{drafts} draft{}", if drafts == 1 { "" } else { "s" }), DRAFT).on_hover_text("Waiting for you: Keep or Discard on each yellow card.");
            }
        });
        ui.add_space(4.0);
        if view.blocks().next().is_none() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("No blocks yet").heading());
                ui.add_space(6.0);
                ui.label(RichText::new("A block changes one sound in one way, with one slider for how much.").weak());
                ui.label(RichText::new("Ask your agent (\"make the kick punchier\") or pick one with Add block.").weak());
            });
            return;
        }
        // A band part that no longer plays anywhere (its notes became a track) keeps its blocks out of sight,
        // unless one waits for a Keep or Discard.
        let rows: Option<Vec<&str>> = view.song.as_ref().map(|song| self.band_rows(&view, song).iter().map(|(l, _)| *l).collect());
        let gone = |target: &str| match (super::song::row_of_target(target), &rows) {
            (Some(row), Some(rows)) => !rows.contains(&row),
            _ => false,
        };
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            for (c, chain) in view.chains.iter().enumerate() {
                if chain.blocks.is_empty() || (gone(chain.target) && !chain.blocks.iter().any(|b| b.draft)) {
                    continue;
                }
                let colour = target_colour(chain.target);
                // A narrow panel (the column on the right) stacks a chain top to bottom; a wide one
                // lays it out left to right.
                if ui.available_width() < 640.0 {
                    ui.label(RichText::new(lane_title(&view, chain.target)).strong().color(colour));
                    for (b, block) in chain.blocks.iter().enumerate() {
                        if b > 0 {
                            let (r, _) = ui.allocate_exact_size(vec2(60.0, 14.0), egui::Sense::hover());
                            let col = ui.visuals().weak_text_color();
                            ui.painter().arrow(r.center_top() + vec2(0.0, 1.0), vec2(0.0, 12.0), Stroke::new(1.5, col));
                        }
                        self.card(ui, &view, c, b, block, colour, chain.blocks.len());
                    }
                    ui.add_space(12.0);
                    continue;
                }
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(78.0, 60.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(78.0);
                        ui.add_space(10.0);
                        ui.label(RichText::new(lane_title(&view, chain.target)).strong().color(colour));
                    });
                    for (b, block) in chain.blocks.iter().enumerate() {
                        if b > 0 {
                            // The sound goes from each block into the next.
                            let (r, _) = ui.allocate_exact_size(vec2(14.0, 60.0), egui::Sense::hover());
                            let col = ui.visuals().weak_text_color();
                            ui.painter().arrow(r.left_center() + vec2(1.0, 8.0), vec2(12.0, 0.0), Stroke::new(1.5, col));
                        }
                        self.card(ui, &view, c, b, block, colour, chain.blocks.len());
                    }
                });
                ui.add_space(8.0);
            }
        });
    }

    fn add_menu(&mut self, ui: &mut Ui, view: &View) {
        let mut pick: Option<(&'static str, &'static str)> = None;
        ui.menu_button(RichText::new("+  Add block").strong(), |ui| {
            ui.label(RichText::new("Which sound should it change?").weak().small());
            for (i, t) in TARGETS.iter().enumerate() {
                if i < SOURCES.len() && view.silent[i] {
                    continue;
                }
                ui.menu_button(RichText::new(lane_title(view, t)).color(target_colour(t)), |ui| {
                    for r in sj::guide::RECIPES.iter().filter(|r| suits(r.id, t)) {
                        let m = r.parsed();
                        ui.set_min_width(300.0);
                        if ui.button(RichText::new(&m.name).strong()).on_hover_text(&m.description).clicked() {
                            pick = Some((r.id, t));
                            ui.close();
                        }
                        // What it does, under its name: "Juice" or "Glue" alone tells a newcomer nothing.
                        ui.add(egui::Label::new(RichText::new(&m.description).small().weak()).wrap());
                        ui.add_space(3.0);
                    }
                });
            }
        });
        if let Some((recipe, target)) = pick {
            let m = sj::guide::recipe(recipe).map(|r| r.parsed());
            let (default_target, name) = m.map(|m| (m.target, m.name)).unwrap_or_default();
            let mut over = json!({ "target": target });
            if default_target != target {
                over["id"] = json!(format!("{recipe}-{target}"));
            }
            let to = the_lane(view, target);
            self.say(format!("Adding {name} to {to}…"), false);
            self.call_say("create_block", json!({ "recipe": recipe, "manifest": over }), format!("Added {name} to {to}. Its slider says how much; right-click it to remove it."));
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
}
