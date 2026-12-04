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
                // Counted from what "Choose what to keep" lists, so the title and the list agree.
                let listed = self.view.as_ref().and_then(|v| v.tracks.as_ref()).and_then(|t| t.review.as_ref()).and_then(|n| super::review::count_title(n));
                let what = match (listed, d.changes.len()) {
                    (Some(l), _) => format!("{who}: {l}"),
                    (None, 0) => format!("{who} changed the song"),
                    (None, 1) => format!("{who} made 1 change"),
                    (None, n) => format!("{who} made {n} changes"),
                };
                ui.label(RichText::new(what).strong());
            });
            let listing = self.tracks_ui.review_open;
            // The counted title already says what changed; the agent's own summary ("Small changes to the song")
            // only shows when there is no list to count.
            let counted = self.view.as_ref().and_then(|v| v.tracks.as_ref()).and_then(|t| t.review.as_ref()).is_some_and(|n| super::review::count_title(n).is_some());
            let shown: Vec<String> = if listing || counted { vec![] } else { d.changes.iter().take(6).map(|s| crate::ui::song::cap_first(s)).collect() };
            if !shown.is_empty() {
                let more = d.changes.len().saturating_sub(shown.len());
                let mut text = shown.join(" · ");
                if more > 0 {
                    text = format!("{text} · and {more} more");
                }
                ui.add(egui::Label::new(RichText::new(text).small().weak()).wrap()).on_hover_text(d.changes.join("\n"));
            }
            // The person's own edits the agent's change did not write over: say so here, where they look.
            if !d.kept_theirs.is_empty() {
                let mut names: Vec<String> = d.kept_theirs.iter().map(|p| kept_words(p)).collect();
                names.dedup();
                let more = names.len().saturating_sub(4);
                names.truncate(4);
                let list = if more > 0 { format!("{} and {more} more", names.join(", ")) } else { names.join(", ") };
                ui.add(egui::Label::new(RichText::new(format!("Your own changes stayed: {list}. {who}'s version of those was not used.")).color(DRAFT)).wrap())
                    .on_hover_text("You changed these yourself, so the agent's new version did not replace them. Ask your agent to redo them if you want its version.");
            }
            // Parts he left out of an earlier draft that the agent sent again: they stayed out; say so.
            if let Some(text) = left_out_line(&who, &d.left_out_again) {
                ui.add(egui::Label::new(RichText::new(text).color(DRAFT)).wrap())
                    .on_hover_text("You left these out when you chose what to keep, so the agent's new version of them was not used. Ask your agent for them if you want them after all.");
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
            // A two-way switch between the agent's song and the one before it. While playing, the
            // playhead stays where it is so the same bars are compared; when stopped, it starts just
            // before the first change. Shown only when there is an earlier song to play.
            let hear = |st: &mut Self, want_before: bool| {
                st.select(None);
                if want_before != before && st.builder.jobs.send(crate::builder::Job::HearBefore(want_before)).is_ok() {
                    st.busy += 1;
                }
                if !st.playing {
                    let _ = st.remote.send(Msg::Seek(from));
                    st.toggle_play();
                }
            };
            if d.can_compare {
                // Short words when the panel is narrow, so the switch stays on one line.
                let narrow = ui.available_width() < 300.0;
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Hearing:").weak());
                    if ui
                        .selectable_label(!before, "Agent's version")
                        .on_hover_text("Plays the song with your agent's changes. Switching keeps your place in the song.")
                        .clicked()
                    {
                        hear(self, false);
                    }
                    if ui
                        .selectable_label(before, if narrow { "Before" } else { "Before the changes" })
                        .on_hover_text("Plays the song as it was before your agent's changes, to compare. Switching keeps your place in the song.")
                        .clicked()
                    {
                        hear(self, true);
                    }
                });
            }
            if !listing {
                ui.horizontal_wrapped(|ui| {
                    let keep = egui::Button::new(RichText::new("Keep song changes").strong().color(Color32::from_gray(20))).fill(DRAFT);
                    if ui.add(keep).on_hover_text("The changed song is what plays now. This says you are happy with it.").clicked() {
                        self.call("accept_song", json!({}));
                    }
                    if d.can_go_back && ui.button("Don't keep").on_hover_text("Puts the song back to what you had before these changes. Cmd+Z brings them back.").clicked() {
                        self.tracks_ui.review_open = false;
                        self.call_with("reject_song", json!({}), Pending { say: None, undo: Some(("\"Don't keep\" (your agent's changes are back)".to_string(), None)) });
                    }
                    self.review_button(ui);
                });
            }
            // Parts in different keys: said here as plain information, not as a one-click retune over a song he
            // has not kept yet (the Song tab offers that once the song is his).
            // Only on a draft that changes notes, chords or keys: a level-only change has nothing to do with keys.
            let review = self.view.as_ref().and_then(|v| v.tracks.as_ref()).and_then(|t| t.review.clone());
            let musical = touches_notes(&d.changes, review.as_deref());
            if let Some(text) = self.view.as_ref().and_then(|v| draft_keys(v)).filter(|_| !listing && musical) {
                ui.add(egui::Label::new(RichText::new(text).color(DRAFT).small()).wrap())
                    .on_hover_text("Your agent may have meant it (a key change between parts) or not. Ask it, or keep the song and the Song tab offers to move a part.");
            }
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
        // Choosing what to keep takes the whole panel; the history comes back when it closes.
        if self.tracks_ui.review_open && self.view.as_ref().is_some_and(|v| v.song_draft.is_some()) {
            return;
        }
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
            let who_w = (ui.available_width() * 0.14).clamp(36.0, 80.0);
            let kinds = fold_kinds(self.activity.iter().filter(|l| show || !l.bad));
            let lines: Vec<&crate::builder::LogLine> = kinds.iter().collect();
            for item in fold_repeats(&lines) {
                let l = match item {
                    Fold::Line(l) => l,
                    Fold::Again(note) => {
                        ui.add(egui::Label::new(RichText::new(note).small().weak().italics()).truncate()).on_hover_text("Your agent did the same steps again (for example, it ran its script more than once). Each is shown once.");
                        continue;
                    }
                };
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

enum Fold<'a> {
    Line(&'a crate::builder::LogLine),
    Again(String),
}

/// The activity list with repeated runs shown once: when the same N lines (same who, same words) come again right
/// after themselves, the copies become one line "The same 17 steps again, 3 more times".
fn fold_repeats<'a>(lines: &[&'a crate::builder::LogLine]) -> Vec<Fold<'a>> {
    let same = |a: &crate::builder::LogLine, b: &crate::builder::LogLine| a.by == b.by && a.text == b.text;
    let mut out = vec![];
    let mut i = 0;
    while i < lines.len() {
        // The shortest run starting here that repeats right after itself.
        let mut found = None;
        for p in 1..=((lines.len() - i) / 2).min(60) {
            let reps = (1..).take_while(|k| i + (k + 1) * p <= lines.len() && (0..p).all(|j| same(lines[i + j], lines[i + k * p + j]))).count();
            if reps > 0 {
                found = Some((p, reps));
                break;
            }
        }
        match found {
            Some((p, reps)) => {
                out.extend(lines[i..i + p].iter().map(|l| Fold::Line(l)));
                let what = if p == 1 { "The same again".to_string() } else { format!("The same {p} steps again") };
                out.push(Fold::Again(if reps == 1 { format!("{what}, once more") } else { format!("{what}, {reps} more times") }));
                i += p * (reps + 1);
            }
            None => {
                out.push(Fold::Line(lines[i]));
                i += 1;
            }
        }
    }
    out
}

/// A log line with what names one thing taken out ("moved the slider of \"Mix Glue\"" is `moved the slider of ""`)
/// and the names it held: lines with the same shape are the same kind of action.
fn shape_of(text: &str) -> (String, Vec<String>) {
    let mut shape = String::new();
    let mut names = vec![];
    let mut parts = text.split('"');
    shape.push_str(parts.next().unwrap_or(""));
    while let (Some(name), rest) = (parts.next(), parts.next()) {
        names.push(name.to_string());
        shape.push_str("\"\"");
        shape.push_str(rest.unwrap_or(""));
    }
    let shape = shape.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).collect();
    (shape, names)
}

/// Runs of the same kind of action by the same one, differing only in the block or the value, as one line:
/// "moved the slider of Mix Glue, Keys Spread and Drum Smash, 12 times".
fn fold_kinds<'a>(lines: impl Iterator<Item = &'a crate::builder::LogLine>) -> Vec<crate::builder::LogLine> {
    let lines: Vec<&crate::builder::LogLine> = lines.collect();
    let mut out = vec![];
    let mut i = 0;
    while i < lines.len() {
        let (shape, _) = shape_of(&lines[i].text);
        let run = lines[i..].iter().take_while(|l| l.by == lines[i].by && l.bad == lines[i].bad && shape_of(&l.text).0 == shape).count();
        let first = lines[i];
        let mut names: Vec<String> = vec![];
        for l in &lines[i..i + run] {
            for n in shape_of(&l.text).1 {
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        }
        // Two lines alike stay as they are; from three on (or the same thing twice) they become one.
        let text = if run >= 3 || (run == 2 && lines[i].text == lines[i + 1].text) {
            let quoted = first.text.split('"').count() == 3;
            if quoted {
                let mut bits = first.text.splitn(3, '"');
                let (before, after) = (bits.next().unwrap_or("").trim_end(), bits.nth(1).unwrap_or(""));
                let more = names.len().saturating_sub(4);
                let shown: Vec<String> = names.iter().take(4).cloned().collect();
                let list = match shown.as_slice() {
                    [one] => one.clone(),
                    [rest @ .., last] if more == 0 => format!("{} and {last}", rest.join(", ")),
                    all => format!("{} and {more} more", all.join(", ")),
                };
                format!("{before} {list}{after}, {run} times")
            } else {
                format!("{}, {run} times", first.text)
            }
        } else {
            out.extend(lines[i..i + run].iter().map(|l| (*l).clone()));
            i += run;
            continue;
        };
        out.push(crate::builder::LogLine { t_ms: first.t_ms, by: first.by.clone(), text, bad: first.bad });
        i += run;
    }
    out
}

/// A path from the edit ledger in plain words: "track:Kick/drop-1" is "Kick's notes in Drop 1",
/// "track:Kick.level_db" is "Kick's loudness".
fn kept_words(path: &str) -> String {
    let Some((kind, rest)) = path.split_once(':') else { return path.to_string() };
    let mut it = rest.split('/');
    let head = it.next().unwrap_or("");
    let (name, field) = head.split_once('.').map(|(a, b)| (a, Some(b))).unwrap_or((head, None));
    match kind {
        "track" => match it.next() {
            Some(sec) => format!("{name}'s notes in {}", crate::builder::part_title(sec)),
            None => field.map(|f| format!("{name}'s {}", field_word(f))).unwrap_or_else(|| name.to_string()),
        },
        "section" => field.map(|f| format!("{}'s {}", crate::builder::part_title(name), field_word(f))).unwrap_or_else(|| crate::builder::part_title(name)),
        "bus" => field.map(|f| format!("the {name} echo's {}", field_word(f))).unwrap_or_else(|| format!("the {name} echo")),
        _ => path.to_string(),
    }
}

/// A field of a track, part or echo in the words the window uses.
fn field_word(f: &str) -> String {
    match f {
        "fx" | "effects" => "effects",
        "level_db" | "level" | "gain_db" => "loudness",
        "pan" => "pan",
        "sends" => "sends",
        "mute" => "mute",
        "solo" => "solo",
        "duck" => "dipping",
        "sound" | "instrument" | "patch" => "sound",
        "notes" | "parts" | "clips" => "notes",
        "chords" => "chords",
        "key" => "key",
        "bars" | "length" => "length",
        "bpm" | "tempo" => "tempo",
        other => return other.replace('_', " "),
    }
    .to_string()
}

/// "Your agent sent Violins again; you left it out before, so it stays as you had it." for the paths of the
/// agent's latest change that stayed out because the person had left them out (grouped by track, no field words).
fn left_out_line(who: &str, paths: &[String]) -> Option<String> {
    let mut names: Vec<String> = vec![];
    for p in paths {
        let name = match p.split_once(':') {
            Some(("track", rest)) => rest.split(['/', '.']).next().unwrap_or(rest).to_string(),
            Some(("bus", rest)) => format!("the {} echo", rest.split(['/', '.']).next().unwrap_or(rest)),
            Some(("section", rest)) => crate::builder::part_title(rest.split(['/', '.']).next().unwrap_or(rest)),
            _ => kept_words(p),
        };
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    let more = names.len().saturating_sub(4);
    names.truncate(4);
    let list = match names.as_slice() {
        [] => return None,
        [one] => one.clone(),
        [rest @ .., last] if more == 0 => format!("{} and {last}", rest.join(", ")),
        all => format!("{} and {more} more", all.join(", ")),
    };
    let many = names.len() > 1 || more > 0;
    let (it, stays) = if many { ("them", "they stay as you had them") } else { ("it", "it stays as you had it") };
    Some(format!("{who} sent {list} again; you left {it} out before, so {stays}."))
}

/// Whether a draft changes notes, chords or keys (not only levels, pan, sends or effects): the review list's lines
/// inside a part, new tracks and parts; without a list, the draft's own change lines.
fn touches_notes(changes: &[String], review: Option<&[super::review::ReviewNode]>) -> bool {
    match review {
        Some(nodes) if !nodes.is_empty() => nodes.iter().any(|n| {
            n.path.starts_with("section:") || (n.path.starts_with("track:") && (n.path.contains('/') || n.adds || n.text.contains("sound") || n.text.contains("note")))
        }),
        _ => changes.iter().any(|c| {
            let c = c.to_lowercase();
            ["note", "chord", "key", "added", "new", "melody", "bass line", "part", "order"].iter().any(|w| c.contains(w))
        }),
    }
}

/// "Its parts are in different keys: most are in E minor; Intro is in F minor." for a song draft whose parts do not
/// share a key, or None.
fn draft_keys(view: &View) -> Option<String> {
    let song = view.song.as_ref()?;
    let (keyed, main_key, _) = song::song_key_parts(view, song);
    let (sig, main) = main_key?;
    let odd: Vec<String> = keyed.iter().filter(|k| k.2 != sig).map(|k| format!("{} is in {}", crate::builder::part_title(&k.0), k.1)).collect();
    if odd.is_empty() {
        return None;
    }
    let more = odd.len().saturating_sub(3);
    let mut list = odd.into_iter().take(3).collect::<Vec<_>>().join(", ");
    if more > 0 {
        list.push_str(&format!(" and {more} more"));
    }
    Some(format!("Its parts are in different keys: most are in {main}; {list}."))
}

#[cfg(test)]
mod fold_tests {
    use super::*;

    #[test]
    fn a_script_run_four_times_shows_once() {
        let line = |t: &str| crate::builder::LogLine { t_ms: 0, by: "remixer".into(), text: t.into(), bad: false };
        let mut all = vec![line("kept")];
        for _ in 0..4 {
            all.extend(["made Kick", "made Bass", "set the order"].map(line));
        }
        all.push(line("first"));
        let refs: Vec<&crate::builder::LogLine> = all.iter().collect();
        let shown: Vec<String> = fold_repeats(&refs)
            .into_iter()
            .map(|f| match f {
                Fold::Line(l) => l.text.clone(),
                Fold::Again(s) => s,
            })
            .collect();
        assert_eq!(shown, ["kept", "made Kick", "made Bass", "set the order", "The same 3 steps again, 3 more times", "first"]);
    }

    #[test]
    fn slider_moves_on_different_blocks_fold_into_one_line() {
        let line = |t: &str| crate::builder::LogLine { t_ms: 0, by: "agent".into(), text: t.into(), bad: false };
        let mut all = vec![line("kept the draft \"Mix Glue\"")];
        for _ in 0..4 {
            all.extend(["moved the slider of \"Mix Glue\"", "moved the slider of \"Keys Spread\"", "moved the slider of \"Drum Smash\""].map(line));
        }
        all.push(line("exported a sound file"));
        let shown: Vec<String> = fold_kinds(all.iter()).into_iter().map(|l| l.text).collect();
        assert_eq!(shown, ["kept the draft \"Mix Glue\"", "moved the slider of Mix Glue, Keys Spread and Drum Smash, 12 times", "exported a sound file"]);
        let two: Vec<String> = fold_kinds([line("made \"Kick\""), line("made \"Bass\"")].iter()).into_iter().map(|l| l.text).collect();
        assert_eq!(two, ["made \"Kick\"", "made \"Bass\""]);
    }

    #[test]
    fn left_out_parts_are_named_once_in_plain_words() {
        let p = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            left_out_line("Your agent", &p(&["track:Violins", "track:Violins.level_db", "track:Violins/drop-1"])).unwrap(),
            "Your agent sent Violins again; you left it out before, so it stays as you had it."
        );
        assert_eq!(
            left_out_line("helper", &p(&["track:Violins.fx", "track:Cellos/verse-1"])).unwrap(),
            "helper sent Violins and Cellos again; you left them out before, so they stay as you had them."
        );
        assert!(left_out_line("x", &[]).is_none());
        assert_eq!(kept_words("track:Cellos.fx"), "Cellos's effects");
        assert_eq!(kept_words("track:Cellos.level_db"), "Cellos's loudness");
    }
}
