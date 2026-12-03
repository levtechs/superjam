//! The Agents panel: a waiting song draft pinned on top, and what each agent did, newest first.

use super::*;

impl St {
    /// The song draft, pinned at the top of the Agents panel: what the agent changed, Hear it
    /// with and without the changes, Keep or Undo them, and the list to keep some of them.
    fn draft_card(&mut self, ui: &mut Ui) {
        let Some(d) = self.view.as_ref().and_then(|v| v.song_draft.clone()) else { return };
        let who = if d.by == "agent" || d.by.is_empty() { "Your agent".to_string() } else { d.by.clone() };
        let frame = egui::Frame::new()
            .fill(DRAFT.gamma_multiply(0.12))
            .stroke(Stroke::new(1.0, DRAFT.gamma_multiply(0.6)))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(8));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                widgets::tag(ui, "SONG DRAFT", DRAFT);
                let what = match d.changes.len() {
                    0 => "changed the song".to_string(),
                    1 => "made 1 change".to_string(),
                    n => format!("made {n} changes"),
                };
                ui.label(RichText::new(format!("{who} {what}")).strong());
            });
            let shown: Vec<String> = d.changes.iter().take(6).map(|s| crate::ui::song::cap_first(s)).collect();
            if !shown.is_empty() {
                let more = d.changes.len().saturating_sub(shown.len());
                let mut text = shown.join(" · ");
                if more > 0 {
                    text = format!("{text} · and {more} more");
                }
                ui.add(egui::Label::new(RichText::new(text).small().weak()).wrap()).on_hover_text(d.changes.join("\n"));
            }
            ui.add_space(2.0);
            let before = self.view.as_ref().is_some_and(|v| v.hearing_before);
            // From two bars before the first part that changed, so the comparison comes at once.
            let from = self
                .view
                .as_ref()
                .and_then(|v| {
                    let song = v.song.as_ref()?;
                    let sec = song.sections.iter().find(|s| d.sections.contains(&s.id))?;
                    let prev = song.sections.iter().take_while(|s| s.start_s < sec.start_s).last();
                    let back = prev.map(|b| (b.dur_s / b.bars.max(1) as f64 * 2.0).min(sec.start_s - b.start_s)).unwrap_or(0.0);
                    Some(((sec.start_s - back).max(0.0) * v.rate as f64) as usize)
                })
                .unwrap_or(0);
            let hear = |st: &mut Self, want_before: bool| {
                st.select(None);
                if want_before != before && st.builder.jobs.send(crate::builder::Job::HearBefore(want_before)).is_ok() {
                    st.busy += 1;
                }
                let _ = st.remote.send(Msg::Seek(from));
                if !st.playing {
                    st.toggle_play();
                }
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Hear it:").weak());
                if ui.selectable_label(!before, "With the changes").on_hover_text("Plays the changed song from just before the first change, so you can judge it.").clicked() {
                    hear(self, false);
                }
                if ui.selectable_label(before, "Before").on_hover_text("Plays the song as it was before your agent's changes, from just before the first change, to compare.").clicked() {
                    hear(self, true);
                }
            });
            ui.horizontal_wrapped(|ui| {
                let keep = egui::Button::new(RichText::new("Keep song changes").strong().color(Color32::from_gray(20))).fill(DRAFT);
                if ui.add(keep).on_hover_text("The changed song is what plays now. This says you are happy with it.").clicked() {
                    self.call("accept_song", json!({}));
                }
                if d.can_go_back && ui.button("Undo song changes").on_hover_text("Puts the song back to how it was before these changes. Nothing is lost: your agent can bring them back.").clicked() {
                    self.call_with("reject_song", json!({}), Pending { say: None, undo: Some(("the \"Undo song changes\" (your agent's changes are back)".to_string(), None)) });
                }
                self.review_button(ui);
            });
            // Chords changed under something he played: say what he can do about it, right here.
            let red = |sec: &str| {
                self.view.as_ref().is_some_and(|v| v.song.as_ref().is_some_and(|s| song::take_clashes(v, s).iter().any(|c| c.id == sec)))
            };
            if let Some((sec, take, lane)) = d.clash.clone().filter(|c| !red(&c.0)) {
                let title = crate::builder::part_title(&sec);
                let word = if lane == "voice" { "singing".to_string() } else { lane.clone() };
                ui.add_space(2.0);
                ui.add(egui::Label::new(RichText::new(format!("Your {word} in {title} was played over the old chords.")).color(DRAFT)).wrap());
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!self.busy(), egui::Button::new(format!("Play your {word} again")).small())
                        .on_hover_text("Loops that part with the new chords so you can play it again. Press K when you have it: the new take replaces the old one (Undo brings the old one back).")
                        .clicked()
                    {
                        self.record_again(&sec, &take, &lane);
                    }
                    ui.label(RichText::new("or Undo to keep the old chords.").weak().small());
                });
            }
            self.review_list(ui);
        });
        ui.add_space(6.0);
    }

    pub(super) fn agents_panel(&mut self, ui: &mut Ui) {
        // A song draft stays pinned on top while the history scrolls under it.
        self.draft_card(ui);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if self.activity.is_empty() {
                ui.label(RichText::new("No agent has worked here yet.").strong());
                ui.add_space(4.0);
                ui.label(RichText::new("An agent is the AI you chat with in opencode or Claude Code. Connected to this project, it can make sounds, write drums and bass, and build the song when you ask, and you keep or undo what it did.").weak().small());
                ui.add_space(4.0);
                ui.label(RichText::new("To connect it: in opencode, add the SuperJam plugin (the folder opencode-superjam has the steps). In any other agent app, add this command where it asks for an \"MCP server\":").weak().small());
                let cmd = connect_command_for(&self.project);
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("sj mcp").monospace().small()).on_hover_text(&cmd);
                    ui.label(RichText::new("(Copy gives the whole command, with this project in it)").weak().small());
                });
                if ui.small_button("Copy").clicked() {
                    ui.ctx().copy_text(cmd);
                    self.say("Copied.", false);
                }
                ui.add_space(6.0);
                ui.label(RichText::new("Then ask it in plain words, for example \"make the snare fatter\" or \"turn my idea into a song\".").weak().small());
                return;
            }
            // Tries that did not work are the agent's own business: one line says how many, and shows them when asked.
            let failed = self.activity.iter().filter(|l| l.bad).count();
            let show_id = egui::Id::new("agents-show-failed");
            let mut show = ui.data(|d| d.get_temp::<bool>(show_id)).unwrap_or(false);
            if failed > 0 {
                let label = if show { format!("Hide the {failed} that did not work") } else if failed == 1 { "1 try did not work. Show it".to_string() } else { format!("{failed} tries did not work. Show them") };
                if ui.add(egui::Button::new(RichText::new(label).small().weak()).frame(false).truncate()).on_hover_text("Nothing was changed by them. When your agent makes a sound, SuperJam tests it first. One that fails the test is thrown away and the agent tries again.").clicked() {
                    show = !show;
                    ui.data_mut(|d| d.insert_temp(show_id, show));
                }
            }
            // One line each, newest first: who, what (cut to fit; all of it on hover), when.
            let who_w = (ui.available_width() * 0.18).clamp(40.0, 110.0);
            for l in self.activity.iter().filter(|l| show || !l.bad) {
                let who = if l.by == "human" { "you" } else { l.by.as_str() };
                let ago = widgets::ago(l.t_ms);
                let r = ui.allocate_ui_with_layout(vec2(ui.available_width(), 18.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.set_height(18.0);
                    {
                        ui.label(RichText::new(&ago).small().weak());
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.allocate_ui_with_layout(vec2(who_w, 16.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_width(who_w);
                                let t = RichText::new(who).small().strong();
                                ui.add(egui::Label::new(if l.by == "human" { t } else { t.color(BRAND) }).truncate());
                            });
                            ui.add(egui::Label::new(RichText::new(&l.text).small().color(if l.bad { DRAFT } else { ui.visuals().text_color() })).truncate());
                        });
                    }
                });
                r.response.on_hover_text(format!("{who} {}, {ago}", l.text));
            }
        });
    }
}
