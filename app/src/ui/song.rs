//! The Song panel: the whole song on one timeline. Play plays on from the playhead; click a part's
//! name to loop it (click again to play on through). Swipe to scroll, pinch or Cmd+scroll to zoom.
//! Each row has its own mute and solo. A part opens in its own tab for finer work (like a subbuild).

use super::{St, Tab};
use crate::builder::{SongView, View};
use crate::engine::Msg;
use crate::widgets::{BRAND, DRAFT, dim, target_colour};
use egui::{Color32, RichText, Stroke, Ui, vec2};
use serde_json::{Value, json};
use std::sync::Arc;
use song::tracks::Clip;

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
    /// One row's height in points; 0 is the default.
    pub row_h: f32,
}

impl Timeline {
    pub fn row_h(&self) -> f32 {
        if self.row_h <= 0.0 { ROW_DEFAULT } else { self.row_h.clamp(ROW_MIN, ROW_MAX) }
    }
}

/// The row names' column on the Song tab.
pub(super) const LABEL_W: f32 = 160.0;
/// Room at the right of the section tabs for the "+" tab.
pub(super) const PLUS_W: f32 = 30.0;
/// The section tabs' height.
pub(super) const NAME_H: f32 = 22.0;
/// The chords strip under the tabs.
pub(super) const CHORD_H: f32 = 15.0;
/// The bar numbers under the chords.
pub(super) const RULER_H: f32 = 14.0;
/// Where a playhead move waits until it has arrived (see `seek_again`).
const SEEK_WANT: &str = "song-seek-want";
/// A row's height to start with, and how small and tall Option+swipe makes it.
/// Which row the Song view last scrolled to for the Editor.
const SIGHT_KEY: &str = "song-rows-sight";
pub(super) const ROW_DEFAULT: f32 = 36.0;
pub(super) const ROW_MIN: f32 = 20.0;
pub(super) const ROW_MAX: f32 = 120.0;

impl St {
    /// Loops this part (a loop range in the song), or plays the song on through with `None`.
    /// Instant: the song is already rendered; the choice is only remembered for later.
    pub(crate) fn select(&mut self, id: Option<String>) {
        self.select_copy(id, 0);
    }

    /// Loops one particular time a part plays in the song (0 is its first).
    pub(crate) fn select_copy(&mut self, id: Option<String>, nth: usize) {
        self.sel_copy = nth;
        let Some(v) = self.view.as_mut() else { return };
        let rate = v.rate.max(1) as f64;
        let found = match (&id, &v.song) {
            (Some(id), Some(song)) => copy_of(song, id, nth).cloned(),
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


    /// Click on a part's name: loop it, or stop looping it.
    pub(crate) fn toggle_loop(&mut self, id: &str) {
        self.toggle_loop_copy(id, 0);
    }

    pub(crate) fn toggle_loop_copy(&mut self, id: &str, nth: usize) {
        let on = self.view.as_ref().is_some_and(|v| v.section.as_deref() == Some(id)) && self.sel_copy == nth;
        if on {
            self.select(None);
            self.say("Playing the song on through.", false);
        } else {
            let mut title = self.view.as_ref().map(|v| Self::section_title(v, id)).unwrap_or_else(|| id.to_string());
            let copies = self.view.as_ref().and_then(|v| v.song.as_ref()).map(|s| s.sections.iter().filter(|x| x.id == id).count()).unwrap_or(1);
            if copies > 1 {
                title = format!("{title} (its {} time)", ordinal(nth + 1));
            }
            self.select_copy(Some(id.to_string()), nth);
            let hint = if self.playing { "Click its name again to play on through." } else { "Press Space to hear it." };
            self.say(format!("Looping {title}. {hint}"), false);
        }
    }

    /// Opens a part in its own tab, looping it.
    pub(crate) fn open_section(&mut self, id: &str) {
        self.select(Some(id.to_string()));
        self.want_panel = Some(Tab::Section(id.to_string()));
        let name = self.part_name(id);
        self.say(format!("Opened {name} in its own panel below, looping. Edit its notes, chords and sounds there; \"Back to the song\" closes it."), false);
    }

    /// Mutes or brings back sources (instant; remembered in the project).
    pub(crate) fn set_mute(&mut self, sources: &[&'static str], on: bool) {
        let name = if sources.len() > 1 { "drums".to_string() } else { sources.first().map(|x| crate::widgets::target_title(x).to_lowercase()).unwrap_or_default() };
        let label = if on { format!("muting the {name}") } else { format!("bringing back the {name}") };
        let srcs = sources.to_vec();
        self.mix_change(label, move |me| me.set_mute_now(&srcs, on));
    }

    fn set_mute_now(&mut self, sources: &[&'static str], on: bool) {
        // Muting the part that is soloed ends the solo: the two together would mean silence.
        // (With several soloed, only the muted ones leave the solo.)
        if on {
            let solo: Vec<String> = self.view.as_ref().map(|v| render::mix::solo_list(&v.solo).into_iter().map(String::from).collect()).unwrap_or_default();
            let covered = |x: &str| if x == "drums" { render::sources::DRUM_BUSES.iter().all(|d| sources.contains(d)) } else { sources.contains(&x) };
            if solo.iter().any(|x| covered(x)) {
                let left: Vec<String> = solo.into_iter().filter(|x| !covered(x)).collect();
                self.set_solo(&left.join(","));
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

    /// Hears only these (a comma list: "bass,drums"), or everything again with "" (instant; remembered in
    /// the project).
    pub(crate) fn set_solo(&mut self, target: &str) {
        let names: Vec<String> = render::mix::solo_list(&Some(target.to_string())).into_iter().map(|t| crate::widgets::target_title(t).to_lowercase()).collect();
        let label = match names.as_slice() {
            [] => "hearing everything again".to_string(),
            [one] => format!("the solo on the {one}"),
            [rest @ .., last] => format!("the solo on the {} and {last}", rest.join(", ")),
        };
        let t = target.to_string();
        self.mix_change(label, move |me| me.set_solo_now(&t));
    }

    fn set_solo_now(&mut self, target: &str) {
        // Soloing a muted part brings it back: solo means "hear this".
        let given = Some(target.to_string());
        let list = render::mix::solo_list(&given);
        if !list.is_empty() {
            let srcs: Vec<&'static str> = render::sources::SOURCES.iter().copied().filter(|s| list.iter().any(|t| t == s || (*t == "drums" && render::sources::DRUM_BUSES.contains(s)))).collect();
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

    /// One line under the song's header when a part is at another tempo, or in another key, than most
    /// of the song. Ideas kept on different evenings often are; nothing else would say so.
    fn mismatch_line(&mut self, ui: &mut Ui, view: &View, song: &SongView) {
        let mut seen = std::collections::BTreeSet::new();
        let parts: Vec<(String, f64, u32)> = song.sections.iter().filter(|s| seen.insert(s.id.clone())).map(|s| (s.id.clone(), s.tempo, s.bars)).collect();
        // Recorded playing under chords in another key matters even in a one-part song.
        let clashes = take_clashes(view, song);
        if let Some(c) = clashes.first() {
            self.clash_line(ui, c, clashes.len());
        }
        if parts.len() < 2 {
            return;
        }
        // The tempo most of the song is at, weighed by bars.
        let mut w: Vec<(f64, u32)> = Vec::new();
        for (_, t, b) in &parts {
            match w.iter_mut().find(|(x, _)| (x / t - 1.0).abs() < 0.02) {
                Some(e) => e.1 += b,
                None => w.push((*t, *b)),
            }
        }
        // (A tie goes to the part the song starts with.)
        let Some(main) = w.iter().fold(None::<(f64, u32)>, |best, e| if best.is_none_or(|b| e.1 > b.1) { Some(*e) } else { best }).map(|e| e.0) else { return };
        let odd: Vec<(String, f64)> = parts.iter().filter(|(_, t, _)| (t / main - 1.0).abs() > 0.04).map(|(id, t, _)| (id.clone(), *t)).collect();
        let (keyed, main_key, judge) = song_key_parts(view, song);
        // A chosen key judges by the notes (D major is not E minor, though they are close); a guessed one more kindly.
        // A key he chose: a part is in it when its chords read as that key (D major is not E minor, though
        // close). A guessed key judges more kindly.
        let sits = |k: &(String, String, u8, String), mk: &str| {
            if song.key_set { crate::builder::key_sig(mk) == Some(k.2) } else { crate::builder::sits_with(&k.3, &k.1, mk) }
        };
        let odd_key: Vec<(String, String)> = match &main_key {
            Some((_, mk)) if judge => keyed.iter().filter(|k| !sits(k, mk) && !clashes.iter().any(|c| c.id == k.0)).map(|k| (k.0.clone(), k.1.clone())).collect(),
            _ => Vec::new(),
        };
        // Moving parts to another key is offered only right after he picked a key himself. Otherwise (an
        // agent's song, a guessed key) he never asked about keys: the difference is a note on the Key button.
        let chosen = ui.ctx().data(|d| d.get_temp::<String>(egui::Id::new(KEY_CHOSEN)));
        let odd_key = if song.key_set && chosen.as_deref() == Some(song.key.as_str()) {
            ui.ctx().data_mut(|d| d.remove::<String>(egui::Id::new(KEY_NOTE)));
            odd_key
        } else {
            let note = match (&main_key, odd_key.first()) {
                (Some((_, m)), Some((id, k))) => {
                    let more = if odd_key.len() > 1 { format!(" ({} more parts too)", odd_key.len() - 1) } else { String::new() };
                    Some(format!("{} sounds in {k}, the rest of the song in {m}{more}.", self.part_name(id)))
                }
                _ => None,
            };
            ui.ctx().data_mut(|d| match note {
                Some(n) => {
                    d.insert_temp(egui::Id::new(KEY_NOTE), n);
                }
                None => {
                    d.remove::<String>(egui::Id::new(KEY_NOTE));
                }
            });
            Vec::new()
        };
        if odd.is_empty() && odd_key.is_empty() {
            return;
        }
        let busy = self.busy();
        ui.horizontal_wrapped(|ui| {
            let Some((id, t)) = odd.first() else { return };
            {
                let name = self.part_name(id);
                let more = match odd.len() {
                    1 => String::new(),
                    2 => format!(" ({} too)", self.part_name(&odd[1].0)),
                    n => format!(" (and {} more parts)", n - 1),
                };
                ui.label(RichText::new(format!("{name} plays at {t:.0} bpm; the rest of the song is at {main:.0}{more}.")).color(DRAFT).small());
                let to = main.round();
                if ui
                    .add_enabled(!busy, egui::Button::new(format!("Play {name} at {to:.0}")).small())
                    .on_hover_text("Speeds it up or slows it down without changing its pitch. Recorded playing is stretched; Undo puts it back exactly.")
                    .clicked()
                {
                    self.call_undo("set_tempo", json!({ "bpm": to, "section": id }), format!("{name} now plays at {to:.0} bpm, like the rest of the song."), None);
                }
            }
        });
        // Not over a song draft he has not kept: the draft card says it as information instead.
        if let (Some((_, m)), Some((id, k))) = (&main_key, odd_key.first().filter(|_| view.song_draft.is_none())) {
            let name = self.part_name(id);
            let others: Vec<String> = odd_key.iter().skip(1).map(|o| self.part_name(&o.0)).collect();
            let more = match others.len() {
                0 => String::new(),
                1 => format!(" ({} too)", others[0]),
                2 => format!(" ({} and {} too)", others[0], others[1]),
                n => format!(" ({}, {} and {} more)", others[0], others[1], n - 2),
            };
            // He chose a key that none of the parts is in, and they all share one: one fix for all of them.
            let all_one = song.key_set
                && odd_key.len() == keyed.len()
                && odd_key.iter().all(|o| crate::builder::key_sig(&o.1) == crate::builder::key_sig(k));
            if all_one {
                let (m, k) = (m.clone(), k.clone());
                // The parts keep their mood: an E-minor song moved onto D major's notes is in B minor, and says so.
                let to = match (song::theory::key_tonic(&m), song::theory::key_tonic(&k)) {
                    (Some((mpc, mmin)), Some((_, kmin))) if mmin != kmin => {
                        let sig = (mpc + if mmin { 3 } else { 0 }) % 12;
                        let pc = if kmin { (sig + 9) % 12 } else { sig };
                        format!("{} {}", song::theory::note_name(pc, song::theory::sig_flats(sig)), if kmin { "minor" } else { "major" })
                    }
                    _ => m.clone(),
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("None of the parts is in {m}, the key you chose: they are in {k}.")).color(DRAFT).small());
                    let (label, hover, said) = if to == m {
                        (format!("Move the whole song to {m}"), "Moves every part's chords, written notes and recorded playing by the same step (the timing stays). Undo puts it back.".to_string(), format!("The whole song moved to {m}, your recorded playing with it; its timing is unchanged."))
                    } else {
                        let mood = if to.ends_with("minor") { "minor" } else { "major" };
                        (
                            format!("Move the whole song to {to} (the notes of {m})"),
                            format!("Your parts are in a {mood} key, so they move to {to}, the {mood} key that uses the notes of {m}; they keep their mood. Every part's chords, written notes and recorded playing move by the same step (the timing stays). Undo puts it back."),
                            format!("The whole song moved to {to}, which uses the notes of {m}, your recorded playing with it; its timing is unchanged."),
                        )
                    };
                    if ui.add_enabled(!busy, egui::Button::new(label).small()).on_hover_text(hover).clicked() {
                        self.call_undo("set_key", json!({ "key": to }), said, None);
                    }
                    if ui.add_enabled(!busy, egui::Button::new(format!("Make {k} the song's key")).small()).on_hover_text("Keeps the song as it is and calls its key what it really is.").clicked() {
                        self.choose_key(ui.ctx(), &k, song);
                    }
                });
                return;
            }
            let text = if song.key_set {
                format!("{name} is in {k}, not the song's {m}{more}.")
            } else {
                format!("{name} is in {k}, the rest in {m}{more}: the key changes where they meet.")
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(text).color(DRAFT).small());
                let id = id.clone();
                if !song.key_set && ui.small_button("Hear the change").on_hover_text("Plays the song from just before that part.").clicked() {
                    self.hear_from(&id);
                }
                let chords = song.sections.iter().find(|s| s.id == id).map(|s| s.chords.clone()).unwrap_or_default();
                let has_takes = song.take_ids.iter().any(|(s, _)| s == &id);
                if let Some(f) = crate::builder::key_fit(&chords, m).filter(|f| f.shift != 0 && (f.outside.len() <= 1 || !has_takes)) {
                    let label = format!("Move {name} to {m}");
                    let out = if f.outside.is_empty() { String::new() } else { crate::builder::outside_words(&f.outside) };
                    let hint = format!(
                        "Moves its chords, written notes and your recorded playing {} (the timing stays), so it sits in {m}.{out} Undo puts it back.",
                        crate::builder::shift_words(f.shift).trim_start_matches("moved ")
                    );
                    if ui.add_enabled(!busy, egui::Button::new(label).small()).on_hover_text(hint).clicked() {
                        self.call_undo(
                            "set_key",
                            json!({ "section": id, "semitones": f.shift }),
                            format!(
                                "{name} {} {} {m}{}.{out}",
                                crate::builder::shift_words(f.shift),
                                if f.outside.is_empty() { "to sit in" } else { "closer to" },
                                if song.take_ids.iter().any(|(s, _)| s == &id) { ", your recorded playing with it; its timing is unchanged" } else { "" }
                            ),
                            None,
                        );
                    }
                }
                if !song.key_set {
                    ui.label(RichText::new("Or leave it, if you like the change.").weak().small());
                }
            });
        }
    }

    /// "Your guitar in Idea B was played in E minor; its chords are now in Bb major, so they clash." with the two
    /// ways out: back to the chords he played, or play it again over the new ones.
    pub(super) fn clash_line(&mut self, ui: &mut Ui, c: &Clash, n: usize) {
        let name = self.part_name(&c.id);
        let what = match c.lane.as_str() { "voice" => "Your singing", "lead" => "Your lead", "bass" => "Your bass", _ => "Your guitar" };
        let more = match n {
            1 => String::new(),
            2 => " (and in one more part)".to_string(),
            n => format!(" (and in {} more parts)", n - 1),
        };
        let busy = self.busy();
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("{what} in {name} was played in {}; its chords are now in {}, so they clash{more}.", c.played_key, c.now_key))
                    .color(crate::widgets::BAD)
                    .small(),
            );
            if ui
                .add_enabled(!busy, egui::Button::new("Go back to the chords you played").small())
                .on_hover_text(format!("Puts {name}'s chords back to {}. Undo brings the new ones back.", c.played))
                .clicked()
            {
                self.call_undo(
                    "set_section",
                    json!({ "section": c.id, "chords": c.played }),
                    format!("{name}'s chords are back to the ones you played: {}.", c.played),
                    Some(c.id.clone()),
                );
            }
            if ui
                .add_enabled(!busy, egui::Button::new("Play it again over these chords").small())
                .on_hover_text("Loops the part with the new chords; your next K replaces the old take. Undo brings it back.")
                .clicked()
            {
                let (id, take, lane) = (c.id.clone(), c.take.clone(), c.lane.clone());
                self.record_again(&id, &take, &lane);
            }
        });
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
            // The shortest way to play over just a drummer while there is no song.
            let style = view.practice_style.as_deref().map(crate::ui::style_word).unwrap_or_else(|| "rock".to_string());
            let word = if self.playing { "Stop the drummer".to_string() } else { format!("Play over just the drums ({style}, {:.0} bpm)", view.bpm) };
            if ui.add(egui::Button::new(word).selected(self.playing)).on_hover_text("The practice drummer, nothing else. Change the tempo in the top bar and the style with Band plays on the Jam tab.").clicked() {
                self.toggle_play();
                if !self.preparing() {
                    self.say(if self.playing { format!("The drummer plays {style} at {:.0} bpm. Play along; press K to keep what you play.", view.bpm) } else { "The drummer stopped.".to_string() }, false);
                }
            }
            self.loop_panel(ui);
            return;
        };
        if let Some(note) = &song.note {
            ui.label(RichText::new(format!("Only the parts are shown, not their notes: {note}")).color(crate::widgets::BAD).small());
        }
        ui.horizontal(|ui| {
            let total = song.total_s.round() as u32;
            let title = if song.title == "Jam" || song.title.trim().is_empty() { sj::session::project_name(&self.project) } else { song.title.clone() };
            let how = "Swipe sideways to scroll, pinch to zoom, Option+swipe up or down for taller rows. Click to move the playhead; double-click a part's tab to open it, drag it to move it, right-click it for more.";
            ui.label(RichText::new(&title).strong()).on_hover_text(how);
            let (_, main_key, judge) = song_key_parts(&view, &song);
            let _ = judge;
            let (keyed, _, _) = song_key_parts(&view, &song);
            let heard = {
                let mut n: Vec<(String, usize)> = Vec::new();
                for k in &keyed {
                    match n.iter_mut().find(|x| x.0 == k.1) {
                        Some(e) => e.1 += 1,
                        None => n.push((k.1.clone(), 1)),
                    }
                }
                n.into_iter().max_by_key(|x| x.1).map(|x| x.0)
            };
            // The key is on the Key button; only a key heard apart from the one picked is said here.
            let key_text = match (main_key, heard) {
                (Some((_, k)), Some(h)) if song.key_set && crate::builder::key_sig(&k) != crate::builder::key_sig(&h) => format!("sounds in {h} · "),
                _ => String::new(),
            };
            ui.label(RichText::new(format!("{key_text}{}:{:02} · {}", total / 60, total % 60, parts_text(&song))).weak());
            let busy = self.busy();
            let body = |x: &&String| !matches!(x.as_str(), "intro" | "outro");
            // A song shape from the parts there are: verse, chorus, verse, chorus (then bridge, chorus).
            let core: Vec<String> = song.order.iter().filter(body).cloned().collect();
            let distinct = {
                let mut u = core.clone();
                u.sort();
                u.dedup();
                u.len() == core.len()
            };
            if distinct && (2..=3).contains(&core.len()) {
                let mut shape: Vec<String> = vec![];
                if song.order.first().is_some_and(|x| x == "intro") {
                    shape.push("intro".into());
                }
                let (v, c) = (core[0].clone(), core[1].clone());
                shape.extend([v.clone(), c.clone(), v, c.clone()]);
                if let Some(b) = core.get(2) {
                    shape.push(b.clone());
                    shape.push(c);
                }
                if song.order.last().is_some_and(|x| x == "outro") {
                    shape.push("outro".into());
                }
                let names: Vec<String> = shape.iter().map(|x| section_label(&view, x)).collect();
                let secs: f64 = shape.iter().map(|id| song.sections.iter().find(|x| &x.id == id).map(|x| x.dur_s).unwrap_or(0.0)).sum();
                let len = format!("{}:{:02}", secs as u32 / 60, secs.round() as u32 % 60);
                let hint = format!("Plays {} ({len}): the first part as a verse, the second as a chorus{}. Your parts stay as they are; Undo puts the old order back.", names.join(", "), if core.len() == 3 { ", the third as a bridge" } else { "" });
                if ui.add_enabled(!busy, egui::Button::new("Give it a song shape")).on_hover_text(&hint).clicked() {
                    let say = format!("The song now goes {} ({len}). Try Energy: Big on {} in its panel. Undo puts the old order back.", names.join(", "), section_label(&view, &core[1]));
                    self.call_with("set_song", json!({ "order": shape }), super::Pending { say: Some(say), undo: Some(("giving the song a shape".into(), None)) });
                }
            }
            ui.add_enabled_ui(!busy, |ui| {
                self.key_menu(ui, &song);
                let now = match song.ending.as_str() { "fade" => "fades out", "stop" => "stops", _ => "rings out" };
                ui.menu_button(format!("Ending: {now}  \u{23f7}"), |ui| {
                    for (e, label, say) in [
                        ("ring", "The last chord rings out", "The song now ends with its last chord ringing out."),
                        ("fade", "It fades out", "The song now fades out over its last part."),
                        ("stop", "It stops dead", "The song now stops dead after its last bar."),
                    ] {
                        if ui.add(egui::Button::new(label).selected(song.ending == e || (e == "ring" && !matches!(song.ending.as_str(), "fade" | "stop")))).clicked() {
                            if song.ending != e {
                                self.call_with("set_song", json!({ "ending": e }), super::Pending { say: Some(say.to_string()), undo: Some(("the ending change".to_string(), None)) });
                            }
                            ui.close();
                        }
                    }
                });
            });
        });
        // A song saved with parts silenced: asked here, in a line, not in a window.
        self.export_line(ui);
        // A part that does not match the rest (tempo or key): said once, with a one-click fix for the tempo.
        self.mismatch_line(ui, &view, &song);
        ui.add_space(2.0);
        let h = ui.available_height();
        self.song_rows(ui, &view, &song, None, h);
    }

    /// One part on its own, for finer work: its own timeline, its chords, band and takes.
    pub(super) fn section_panel(&mut self, ui: &mut Ui, id: &str) {
        let Some(view) = self.view.clone() else {
            ui.label(RichText::new(self.opening()).weak());
            return;
        };
        let Some(sec) = view.song.as_ref().and_then(|song| song.sections.iter().find(|s| s.id == id).cloned()) else {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} is not in this project (any more).", section_label(&view, id))).weak());
                if ui.button("Close").clicked() {
                    self.want_close_part = true;
                }
            });
            return;
        };
        let song = view.song.clone().expect("checked above");
        let looped = view.section.as_deref() == Some(id);
        let busy = self.busy();
        ui.horizontal(|ui| {
            if ui.button("Back to the song").on_hover_text("Closes this part and shows the whole song.").clicked() {
                self.want_close_part = true;
            }
            ui.separator();
            ui.label(RichText::new(section_label(&view, id)).strong());
            let mut rename: Option<String> = None;
            ui.add_enabled_ui(!busy, |ui| {
                ui.menu_button("Name it", |ui| {
                    if let Some(n) = self.name_choices(ui, &view, &song, id) {
                        rename = Some(n);
                        ui.close();
                    }
                });
            });
            if let Some(n) = rename.filter(|n| n != id && !song.all.iter().any(|x| x == n)) {
                self.rename_part(&view, &song, id, &n);
                // This panel follows the part to its new name.
                self.want_close_part = true;
                self.want_panel = Some(Tab::Section(n));
            }
            ui.label(RichText::new(format!("{} bars · {:.0} bpm", sec.bars, sec.tempo)).weak());
            if ui.add(egui::Button::new("Loop").selected(looped)).on_hover_text("Play goes round this part. Click again to play the song on through.").clicked() {
                self.toggle_loop(id);
            }
            let i = song.order.iter().position(|x| x == id);
            let name = section_label(&view, id);
            let label = |x: &str| section_label(&view, x);
            let rep = i.and_then(|i| arrange(&song.order, i, Arrange::Repeat, &name, &label));
            if ui.add_enabled(!busy && rep.is_some(), egui::Button::new("Repeat it")).on_hover_text("Plays this part once more, right after itself.").clicked() {
                if let Some((o, say, undo, _)) = rep {
                    self.call_with("set_song", json!({ "order": o }), super::Pending { say: Some(say), undo: Some((undo, None)) });
                }
            }
            self.playit_button_for(ui, id);
        });
        // This part's rows, as on the song but wider: double-click a track to write its notes.
        let rows = self.band_rows(&view, &song).len() + view.tracks.as_ref().map(|t| t.tracks.len()).unwrap_or(0);
        let row_h = ui.data(|d| d.get_temp::<Timeline>(egui::Id::new(("song-tl", id)))).map(|t| t.row_h()).unwrap_or(ROW_DEFAULT + 8.0);
        let want = NAME_H + CHORD_H + RULER_H + rows as f32 * row_h + 44.0;
        let h = want.min(ui.available_height() * 0.55).max(120.0);
        self.song_rows(ui, &view, &song, Some(id), h);
        ui.separator();
        egui::ScrollArea::vertical().id_salt(("part-below", id)).auto_shrink([false, false]).show(ui, |ui| {
            let idea = view.ideas.iter().find(|i| i.idea.section == id).cloned();
            if let Some(iv) = &idea {
                egui::CollapsingHeader::new("From your playing: chords, drummer, bass and tempo").id_salt(("idea-details", id)).default_open(false).show(ui, |ui| self.idea_details(ui, &view, iv));
            }
            self.part_editor(ui, &view, &song, &sec, idea.is_some());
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
            // The question is a line on the song panel: show it.
            self.want_panel = Some(Tab::Song);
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
            let quiet = v.mute.get(i).copied().unwrap_or(false) || !render::mix::solo_lets(&solo, s);
            if quiet {
                let name = if drum { "drums".to_string() } else { crate::widgets::target_title(s).to_lowercase() };
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        // The song's own tracks: muted, not the soloed ones, or in a muted group.
        if let Some(tv) = v.tracks.as_ref() {
            for name in silenced_tracks(&tv.tracks, &tv.buses) {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    /// Kept for the window's frame loop: the question about silenced parts is now a line in the song panel
    /// (`export_line`), not a window over everything.
    pub(super) fn export_window(&mut self, _ctx: &egui::Context) {}

    /// Asks, in a line at the top of the song, before saving a song with parts left out.
    fn export_line(&mut self, ui: &mut Ui) {
        let Some((path, out)) = self.export_ask.clone() else { return };
        let mut choice: Option<Option<bool>> = None;
        egui::Frame::new().fill(ui.visuals().faint_bg_color).inner_margin(egui::Margin::symmetric(8, 4)).corner_radius(4.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("Saving the song: {}", export_question(&out))).strong());
                if ui.button(RichText::new("Yes, everything").strong()).clicked() {
                    choice = Some(Some(true));
                }
                if ui.button("No, as I hear it").clicked() {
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

    /// The note editor, while its panel is open (a closed one leaves nothing outlined and does not hold
    /// on to Delete).
    /// The row the open Editor is writing in ("t3", or "band:drums" for the band's drum grid).
    fn editor_row(&self) -> Option<String> {
        self.editor_open().map(|e| if e.band_drums { "band:drums".to_string() } else { e.track.clone() })
    }

    /// Scrolls the Song's rows once, when the Editor opens on a row (or moves to another one), so the row
    /// being written in is in sight; after that the person scrolls as they like.
    pub(super) fn keep_in_sight(&self, ui: &mut Ui, rect: egui::Rect, row: &str) {
        let Some(e) = self.editor_open() else { return };
        if self.editor_row().as_deref() != Some(row) {
            return;
        }
        // Again when the list's visible height changes: the editor opening below makes it shorter after the
        // first scroll, which left the row half hidden.
        let want = format!("{row}@{}@{:.0}", e.section, ui.clip_rect().height());
        let key = egui::Id::new(SIGHT_KEY);
        if ui.data(|d| d.get_temp::<String>(key)).as_deref() != Some(want.as_str()) {
            ui.scroll_to_rect(rect, None);
            ui.data_mut(|d| d.insert_temp(key, want));
        }
    }

    pub(super) fn editor_open(&self) -> Option<&super::editor::Editor> {
        self.tracks_ui.editor.as_ref().filter(|_| self.open_tabs.contains(&super::Tab::Editor))
    }

    /// Moves the playhead to `t` seconds, playing or not. Outside the looped part the loop ends, so the
    /// song plays on from there.
    pub(super) fn seek_song(&mut self, ctx: &egui::Context, t: f64) {
        let rate = self.view.as_ref().map(|v| v.rate.max(1) as f64).unwrap_or(48000.0);
        let f = (t.max(0.0) * rate) as usize;
        // Just after a project opens the sound may not be ready yet, and a playhead moved before it is
        // would be lost: `song_rows` sends it again until the playhead is there (for up to half a minute).
        let until = ctx.input(|i| i.time) + 30.0;
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(SEEK_WANT), (f, until)));
        if let Some((lo, hi)) = self.view_range.0 {
            if f < lo || f >= hi {
                self.select(None);
                self.say("Playing on through from there (the loop is off).", false);
            }
        }
        let _ = self.remote.send(Msg::Seek(f));
    }

    /// A click in a cell puts the playhead there; where it was (and the loop) is remembered, so the
    /// double-click that opens the cell can put it back (`cell_seek_back`).
    pub(super) fn cell_seek(&mut self, ctx: &egui::Context, t: f64) {
        let pos = self.remote.shared.pos.load(std::sync::atomic::Ordering::Relaxed);
        let was = (pos, self.view.as_ref().and_then(|v| v.section.clone()), self.sel_copy);
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("cell-seek-before"), was));
        self.seek_song(ctx, t);
    }

    /// A double-click opened a cell: its first click does not move the playhead after all.
    pub(super) fn cell_seek_back(&mut self, ctx: &egui::Context) {
        let Some((pos, sec, nth)) = ctx.data_mut(|d| d.remove_temp::<(usize, Option<String>, usize)>(egui::Id::new("cell-seek-before"))) else { return };
        if sec.is_some() && self.view.as_ref().and_then(|v| v.section.clone()) != sec {
            self.select_copy(sec, nth);
        }
        ctx.data_mut(|d| d.remove_temp::<(usize, f64)>(egui::Id::new(SEEK_WANT)));
        let _ = self.remote.send(Msg::Seek(pos));
    }

    /// A playhead move that has not arrived yet (the sound was still being prepared) is sent again.
    fn seek_again(&mut self, ctx: &egui::Context) {
        let Some((f, until)) = ctx.data(|d| d.get_temp::<(usize, f64)>(egui::Id::new(SEEK_WANT))) else { return };
        let now = self.remote.shared.pos.load(std::sync::atomic::Ordering::Relaxed);
        let rate = self.view.as_ref().map(|v| v.rate.max(1) as usize).unwrap_or(48000);
        // Arrived (or the song has moved on from it while playing), or given up on.
        if self.playing || now.abs_diff(f) < rate / 4 || ctx.input(|i| i.time) > until {
            ctx.data_mut(|d| d.remove_temp::<(usize, f64)>(egui::Id::new(SEEK_WANT)));
            return;
        }
        let _ = self.remote.send(Msg::Seek(f));
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    /// The song (or one part of it, `only`) in time: part tabs, chords and a ruler on top, then one list of
    /// rows (the band's parts, then the free tracks, then "+ Track") that scrolls up and down under them.
    /// Swipe sideways (or Shift+wheel) to scroll in time, pinch (or Cmd+wheel) to zoom in time,
    /// Option+swipe up and down (or Option+pinch) to make the rows taller or shorter.
    pub(super) fn song_rows(&mut self, ui: &mut Ui, view: &View, song: &SongView, only: Option<&str>, max_h: f32) {
        self.seek_again(ui.ctx());
        if only.is_none() {
            self.say_silent_track(ui.ctx(), view);
        }
        let max_h = if only.is_none() { max_h - self.band_track_offer(ui, view, song) } else { max_h };
        // No taller than what is in sight: a short panel cuts the list off, and a row "scrolled into sight"
        // and "+ Track" would then sit below the panel's edge.
        let max_h = max_h.min(ui.clip_rect().bottom() - ui.cursor().min.y - 2.0);
        let area = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), max_h.max(60.0)));
        let label_w = LABEL_W;
        let (lanes_l, lanes_r) = (area.left() + label_w, area.right() - 2.0);
        let (span0, span1) = match only.and_then(|id| song.sections.iter().find(|s| s.id == id)) {
            Some(s) => (s.start_s, s.start_s + s.dur_s),
            None => (0.0, song.total_s.max(0.1)),
        };
        let tkey = egui::Id::new(("song-tl", only.unwrap_or("")));
        let mut tl = match only {
            None => self.tl,
            Some(_) => ui.data(|d| d.get_temp::<Timeline>(tkey)).unwrap_or(Timeline { px_per_s: 0.0, left_s: span0, row_h: ROW_DEFAULT + 8.0 }),
        };
        let plus = if only.is_none() { PLUS_W } else { 0.0 };
        let w = (lanes_r - lanes_l).max(1.0);
        let fit = (w - plus).max(1.0) / (span1 - span0).max(0.1) as f32;
        let mut pps = if tl.px_per_s <= 0.0 { fit } else { tl.px_per_s.max(fit) };
        if ui.rect_contains_pointer(area) {
            let (zoom, scroll, alt, at) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.modifiers.alt, i.pointer.hover_pos()));
            if alt {
                // Option + swipe up and down, or Option + pinch: taller or shorter rows.
                let f = zoom * (scroll.y * 0.01).exp();
                if (f - 1.0).abs() > 1e-4 {
                    tl.row_h = (tl.row_h() * f).clamp(ROW_MIN, ROW_MAX);
                }
                ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
            } else {
                let anchor = at.map(|p| p.x).unwrap_or((lanes_l + lanes_r) * 0.5).max(lanes_l);
                if (zoom - 1.0).abs() > 1e-4 {
                    let t_at = tl.left_s + ((anchor - lanes_l) / pps) as f64;
                    pps = (pps * zoom).clamp(fit, 600.0);
                    tl.left_s = t_at - ((anchor - lanes_l) / pps) as f64;
                    // Back to "fit" only when zoomed all the way out: a small first pinch step must stick.
                    tl.px_per_s = if pps <= fit * 1.0005 { 0.0 } else { pps };
                }
                if scroll.x != 0.0 {
                    tl.left_s -= (scroll.x / pps) as f64;
                    ui.input_mut(|i| i.smooth_scroll_delta.x = 0.0);
                }
            }
        }
        let visible_s = ((w - plus).max(1.0) / pps) as f64;
        tl.left_s = tl.left_s.clamp(span0, (span1 - visible_s).max(span0));
        let rate = view.rate.max(1) as f64;
        let pos = self.remote.shared.pos.load(std::sync::atomic::Ordering::Relaxed) as f64 / rate;
        // Keep the playhead in view while playing (not while the person is looking around in there).
        if self.playing && tl.px_per_s > 0.0 && !ui.rect_contains_pointer(area) && (pos > tl.left_s + visible_s * 0.95 || pos < tl.left_s) && pos >= span0 && pos < span1 {
            tl.left_s = (pos - visible_s * 0.1).clamp(span0, (span1 - visible_s).max(span0));
        }
        match only {
            None => self.tl = tl,
            Some(_) => {
                ui.data_mut(|d| d.insert_temp(tkey, tl));
            },
        }
        let g = super::tracks::Geom { left: lanes_l, right: lanes_r, left_s: tl.left_s, pps, play_s: pos, row_h: tl.row_h() };
        if only.is_none() {
            ui.data_mut(|d| d.insert_temp(egui::Id::new(super::tracks::GEOM_ID), g));
        }
        let has_chords = song.sections.iter().filter(|s| only.is_none_or(|id| s.id == id)).any(|s| !s.chords.trim().is_empty());
        let head_h = NAME_H + if has_chords { CHORD_H } else { 0.0 } + RULER_H;
        let (head, head_resp) = ui.allocate_exact_size(vec2(area.width(), head_h), egui::Sense::click_and_drag());
        self.song_head(ui, view, song, only, &g, head, &head_resp, has_chords, (span0, span1), tl.px_per_s > 0.0);
        let rows = self.band_rows(view, song);
        let tv = view.tracks.clone();
        let hidden: Vec<&str> = band_parts().into_iter().filter(|p| !rows.iter().any(|(l, _)| l == p)).collect();
        let busy = self.busy();
        // "+ Track" stays in sight under the track names, outside the list that scrolls; the list ends at
        // its last track.
        // When the panel is so short that a whole row would not fit above it (the Editor open in a small
        // window), the rows get that room and "+ Track" waits until there is space.
        let foot_fits = max_h - head_h - 30.0 >= g.row_h;
        let foot = if foot_fits { 30.0 } else { 0.0 };
        let left = (max_h - head_h - foot).max(20.0);
        if self.editor_open().is_none() {
            ui.data_mut(|d| d.remove::<String>(egui::Id::new(SIGHT_KEY)));
        }
        // A bar that stays drawn (not one that shows only under the pointer), so rows out of sight are
        // never a surprise.
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::vertical().id_salt(("song-rows", only.unwrap_or(""))).auto_shrink([false, true]).max_height(left).min_scrolled_height(left.min(64.0)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // The band's rows in their usual order; a track made from one of them sits right where it was.
            let tv_now = view.tracks.clone();
            let n_tracks = tv_now.as_ref().map_or(0, |t| t.tracks.len());
            let lane_of = |i: usize| tv_now.as_ref().and_then(|t| t.tracks.get(i)).and_then(super::tracks::from_lane);
            let (mut placed, mut stripe) = (vec![], 0);
            for (label, subs) in ROWS.iter() {
                if rows.iter().any(|(l, _)| l == label) {
                    self.band_row(ui, view, song, stripe, label, subs, &g, only);
                    stripe += 1;
                }
                if let Some(tv) = &tv_now {
                    for i in (0..n_tracks).filter(|i| lane_of(*i) == Some(*label)) {
                        self.track_row(ui, view, song, tv, i, stripe, Some(g));
                        stripe += 1;
                        placed.push(i);
                    }
                }
            }
            self.track_rows(ui, view, song, stripe, &g, &placed);
        });
        self.row_keys(ui, view);
        ui.add_space(4.0);
        if foot_fits {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.add_enabled_ui(!busy, |ui| self.add_track_menu(ui, tv.as_deref(), &hidden));
            });
        }
    }

    /// The top of the song's rows: a tab per part (click to put the playhead there, double-click to open it,
    /// drag to move it, right-click for more), the chords, and a ruler (click to put the playhead there).
    #[allow(clippy::too_many_arguments)]
    fn song_head(&mut self, ui: &mut Ui, view: &View, song: &SongView, only: Option<&str>, g: &super::tracks::Geom, rect: egui::Rect, resp: &egui::Response, has_chords: bool, span: (f64, f64), zoomed: bool) {
        let v = ui.visuals().clone();
        let lanes = egui::Rect::from_min_max(egui::pos2(g.left, rect.top()), egui::pos2(g.right, rect.bottom()));
        let x_of = |t: f64| g.left + ((t - g.left_s) as f32) * g.pps;
        let t_of = |x: f32| g.left_s + ((x - g.left) / g.pps) as f64;
        let name_bot = rect.top() + NAME_H;
        let chord_bot = name_bot + if has_chords { CHORD_H } else { 0.0 };
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, v.extreme_bg_color);
        let lp = ui.painter_at(lanes);
        // The selected tab (Delete or Backspace takes it out of the song): which part and which time it plays.
        let sel_key = egui::Id::new("song-sel-tab");
        let mut sel: Option<(String, usize)> = if only.is_none() { ui.data(|d| d.get_temp(sel_key)) } else { None };
        let mut loop_hits: Vec<(egui::Rect, String, usize)> = vec![];
        let mut seen: Vec<String> = vec![];
        // Bars are counted through the whole song; a number every `step` bars, as many as fit.
        let mut bar_no = 0u32;
        for s in song.sections.iter() {
            let nth = seen.iter().filter(|x| **x == s.id).count();
            seen.push(s.id.clone());
            let first_bar = bar_no;
            bar_no += s.bars;
            if only.is_some_and(|id| id != s.id) {
                continue;
            }
            let (x0, x1) = (x_of(s.start_s), x_of(s.start_s + s.dur_s));
            if x1 < lanes.left() || x0 > lanes.right() {
                continue;
            }
            // Only the copy the loop really covers (a part that plays twice loops its first time).
            let looped = view.section.as_deref() == Some(s.id.as_str())
                && match view.range {
                    Some((lo, _)) => ((s.start_s * view.rate as f64) as i64 - lo as i64).abs() < (view.rate as i64 / 10).max(1),
                    None => true,
                };
            let selected = sel.as_ref().is_some_and(|(id, k)| *id == s.id && *k == nth);
            let h = egui::Rect::from_min_max(egui::pos2(x0 + 1.0, rect.top() + 2.0), egui::pos2(x1 - 1.0, name_bot - 2.0));
            lp.rect_filled(h, 4.0, if looped { dim(BRAND, 0.8) } else if selected { v.selection.bg_fill } else { v.faint_bg_color });
            if selected {
                lp.rect_stroke(h, 4.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
            }
            // The loop switch at the tab's right end.
            let lw = 34.0;
            // Shown on a wide tab, and on any tab that loops, is picked or is under the pointer.
            let room = h.width() > lw + 30.0 && (looped || selected || h.width() > 150.0 || ui.rect_contains_pointer(h));
            let lr = egui::Rect::from_min_max(egui::pos2(h.right() - lw - 2.0, h.top() + 3.0), egui::pos2(h.right() - 3.0, h.bottom() - 3.0));
            if room {
                let hov = ui.rect_contains_pointer(lr);
                lp.rect_filled(lr, 3.0, if looped { Color32::from_gray(30) } else if hov { v.widgets.hovered.bg_fill } else { v.widgets.inactive.bg_fill });
                lp.text(lr.center(), egui::Align2::CENTER_CENTER, "loop", egui::FontId::proportional(10.0), if looped { BRAND } else { v.text_color() });
                loop_hits.push((lr, s.id.clone(), nth));
            }
            let title = section_label(view, &s.id);
            let text_r = egui::Rect::from_min_max(h.min, egui::pos2(if room { lr.left() - 2.0 } else { h.right() }, h.bottom()));
            // The longest name that fits, never a cut word: "Chorus 2  16 bars", "Chorus 2", "Cho 2", "Ch 2", "C2".
            let font = egui::FontId::proportional(12.0);
            let room_w = text_r.width() - 8.0;
            let fits = |t: &str| ui.painter().layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x <= room_w;
            let mut names = if looped { vec![format!("{title}  {} bars · looping", s.bars), format!("{title} · looping")] } else { vec![format!("{title}  {} bars", s.bars)] };
            names.extend(short_names(&title));
            let name = names.into_iter().find(|t| fits(t)).unwrap_or_default();
            let shown = lp.with_clip_rect(text_r).text(h.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(12.0), if looped { Color32::from_gray(20) } else { v.text_color() });
            // Not over an open menu (the tab's own right-click menu opens right there).
            if ui.rect_contains_pointer(h) && !ui.rect_contains_pointer(lr) && !egui::Popup::is_any_open(ui.ctx()) {
                let ch = if s.chords.trim().is_empty() { String::new() } else { format!("\nChords: {}", s.chords.trim()) };
                let _ = shown;
                let tip = format!(
                    "{}{}{ch}\nClick to play from here, double-click to open it, drag it to move it, right-click for more. Delete takes it out of the song.",
                    section_label(view, &s.id),
                    format!(": {} bars at {:.0} bpm", s.bars, s.tempo)
                );
                egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), ui.id().with(("part-tab-tip", s.start_s.to_bits())), egui::PopupAnchor::Pointer).show(|ui| {
                    ui.label(tip);
                });
            }
            lp.line_segment([egui::pos2(x0, name_bot), egui::pos2(x0, rect.bottom())], Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color));
            if view.song_draft.as_ref().is_some_and(|d| d.sections.contains(&s.id)) {
                lp.rect_filled(egui::Rect::from_min_max(egui::pos2(x0 + 2.0, name_bot - 3.0), egui::pos2(x1 - 2.0, name_bot - 1.0)), 0.0, DRAFT);
            }
            let bar_w = if s.bars > 0 { (x1 - x0) / s.bars as f32 } else { 0.0 };
            let written = chord_bars(&s.chords);
            if has_chords && s.bars > 0 && !written.is_empty() {
                let strip = egui::Rect::from_min_max(egui::pos2(x0 + 1.0, name_bot), egui::pos2(x1 - 1.0, chord_bot));
                let font = egui::FontId::proportional(10.5);
                let mut free_from = x0;
                let mut last = "";
                // Some chords did not fit: say so with "..." (zooming in shows them).
                let mut cut = false;
                for b in 0..s.bars as usize {
                    let text = written[b % written.len()].as_str();
                    let x = x0 + bar_w * b as f32 + 4.0;
                    if text == last {
                        continue;
                    }
                    if x < free_from {
                        cut = true;
                        continue;
                    }
                    let wide = text.chars().count() as f32 * 6.0 + 8.0;
                    if x + wide > x1 - 12.0 {
                        cut = true;
                        break;
                    }
                    lp.with_clip_rect(strip).text(egui::pos2(x, strip.center().y), egui::Align2::LEFT_CENTER, text, font.clone(), v.weak_text_color());
                    free_from = x + wide;
                    last = text;
                }
                if cut && x1 - x0 > 14.0 {
                    let at = (x1 - 12.0).max(x0 + 2.0);
                    lp.with_clip_rect(strip).text(egui::pos2(at, strip.center().y), egui::Align2::LEFT_CENTER, "...", font.clone(), v.weak_text_color());
                }
            }
            // Bar marks on the ruler, with the bar's number when there is room.
            if bar_w > 0.2 {
                let step = [1u32, 2, 4, 8, 16, 32, 64].into_iter().find(|k| bar_w * *k as f32 >= 24.0).unwrap_or(128);
                for b in 0..s.bars {
                    let x = x0 + bar_w * b as f32;
                    let tall = b == 0;
                    if tall || bar_w > 4.0 {
                        lp.line_segment([egui::pos2(x, rect.bottom() - if tall { RULER_H } else { 5.0 }), egui::pos2(x, rect.bottom())], Stroke::new(1.0, Color32::from_white_alpha(if tall { 60 } else { 30 })));
                    }
                    let n = first_bar + b;
                    if n % step == 0 {
                        lp.text(egui::pos2(x + 3.0, rect.bottom() - RULER_H * 0.5), egui::Align2::LEFT_CENTER, format!("{}", n + 1), egui::FontId::proportional(9.0), Color32::from_white_alpha(110));
                    }
                }
            }
        }
        p.line_segment([egui::pos2(rect.left(), rect.bottom() - RULER_H), egui::pos2(rect.right(), rect.bottom() - RULER_H)], Stroke::new(1.0, v.faint_bg_color));
        p.text(egui::pos2(rect.left() + 10.0, rect.bottom() - RULER_H * 0.5), egui::Align2::LEFT_CENTER, "bars", egui::FontId::proportional(9.0), v.weak_text_color());
        // How much of the song is shown, when zoomed in.
        if zoomed {
            let total = (span.1 - span.0).max(0.1);
            let w = (g.right - g.left).max(1.0);
            let vis = ((w - if only.is_none() { PLUS_W } else { 0.0 }) / g.pps) as f64;
            let a = g.left + w * ((g.left_s - span.0) / total) as f32;
            let b = g.left + w * ((g.left_s + vis - span.0) / total).min(1.0) as f32;
            p.rect_filled(egui::Rect::from_min_max(egui::pos2(a, rect.top()), egui::pos2(b, rect.top() + 2.0)), 1.0, Color32::from_white_alpha(70));
        }
        let x = x_of(g.play_s);
        if x >= lanes.left() && x <= lanes.right() {
            lp.line_segment([egui::pos2(x, name_bot), egui::pos2(x, rect.bottom())], Stroke::new(2.0, Color32::WHITE));
            let y = rect.bottom() - RULER_H;
            lp.add(egui::Shape::convex_polygon(vec![egui::pos2(x - 5.0, y), egui::pos2(x + 5.0, y), egui::pos2(x, y + 6.0)], Color32::WHITE, Stroke::NONE));
        }
        // The "+" tab after the last part: an intro or outro, a part from Jam, or a new empty part.
        let mut plus_resp = None;
        if only.is_none() {
            let x = x_of(song.total_s) + 3.0;
            let r = egui::Rect::from_min_size(egui::pos2(x, rect.top() + 2.0), vec2(PLUS_W - 6.0, NAME_H - 4.0));
            if r.right() <= lanes.right() + 1.0 && r.left() >= lanes.left() {
                let pr = ui.interact(r, ui.id().with("song-plus-tab"), egui::Sense::click()).on_hover_text("Add a part: an intro, an outro, a part from Jam, or a new empty one.");
                let fill = if pr.hovered() { v.widgets.hovered.bg_fill } else { v.widgets.inactive.bg_fill };
                lp.rect_filled(r, 4.0, fill);
                // A painted plus (the font has no good one at this size).
                let c = r.center();
                lp.line_segment([c - vec2(5.0, 0.0), c + vec2(5.0, 0.0)], Stroke::new(1.6, v.text_color()));
                lp.line_segment([c - vec2(0.0, 5.0), c + vec2(0.0, 5.0)], Stroke::new(1.6, v.text_color()));
                plus_resp = Some(pr);
            }
        }
        if let Some(pr) = &plus_resp {
            egui::Popup::menu(pr).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_min_width(280.0);
                self.plus_menu(ui, view, song);
            });
        }
        let mut loop_clicked = false;
        for (r, id, nth) in &loop_hits {
            let lr = ui.interact(*r, ui.id().with(("song-loop-tab", id, *nth)), egui::Sense::click());
            let on = view.section.as_deref() == Some(id.as_str()) && self.sel_copy == *nth;
            let lr = lr.on_hover_text(if on { "Looping this part. Click to play the song on through." } else { "Loop this part: play goes round it." });
            if lr.clicked() {
                self.toggle_loop_copy(id, *nth);
                loop_clicked = true;
            }
        }
        let copy_at = |t: f64| {
            let k = song.sections.iter().position(|s| t >= s.start_s && t < s.start_s + s.dur_s)?;
            let id = song.sections[k].id.clone();
            let nth = song.sections[..k].iter().filter(|s| s.id == id).count();
            Some((k, id, nth))
        };
        // Drag a part's tab along the top to move it in the song.
        let drag_key = egui::Id::new("song-drag-part");
        if only.is_none() && song.order.len() == song.sections.len() {
            if resp.drag_started() {
                let origin = ui.input(|i| i.pointer.press_origin());
                if let Some(o) = origin.filter(|o| lanes.contains(*o) && o.y < name_bot) {
                    if let Some((k, ..)) = copy_at(t_of(o.x)) {
                        ui.data_mut(|d| d.insert_temp(drag_key, k));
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
                let x = x_of(edge_t);
                let fp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("song-drag-line")));
                fp.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom() + 2000.0)], Stroke::new(3.0, BRAND));
                let label = section_label(view, &song.sections[from].id);
                fp.text(egui::pos2(px + 10.0, rect.top() + 4.0), egui::Align2::LEFT_TOP, format!("move {label} here"), egui::FontId::proportional(12.0), BRAND);
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if resp.drag_stopped() {
                    ui.data_mut(|d| d.remove::<usize>(drag_key));
                    if to != from && to != from + 1 {
                        let mut order = song.order.clone();
                        let moved = order.remove(from);
                        let at = if to > from { to - 1 } else { to };
                        order.insert(at, moved.clone());
                        let where_ = match song.sections.get(to) {
                            Some(s) => format!("before {}", section_label(view, &s.id)),
                            None => "to the end".to_string(),
                        };
                        let nth = order[..at].iter().filter(|x| **x == moved).count();
                        ui.data_mut(|d| d.insert_temp(sel_key, (moved, nth)));
                        self.call_with("set_song", json!({ "order": order }), super::Pending { say: Some(format!("Moved {label} {where_}.")), undo: Some((format!("moving {label}"), None)) });
                    }
                    return;
                }
                if !resp.dragged() {
                    ui.data_mut(|d| d.remove::<usize>(drag_key));
                }
                return;
            }
        }
        let at = resp.interact_pointer_pos();
        if resp.clicked() && !loop_clicked {
            if let Some(at) = at.filter(|p| lanes.contains(*p)) {
                let t = t_of(at.x).clamp(span.0, span.1);
                if at.y < name_bot {
                    if let Some((k, id, nth)) = copy_at(t) {
                        let key = format!("tab/{k}");
                        if super::tracks::second_click(ui, resp, &key) {
                            if only.is_none() {
                                self.open_section(&id);
                            }
                            return;
                        }
                        if only.is_none() {
                            sel = Some((id.clone(), nth));
                            ui.data_mut(|d| d.insert_temp(sel_key, (id.clone(), nth)));
                        }
                        // Play from the start of the part.
                        self.seek_song(ui.ctx(), song.sections[k].start_s);
                    }
                } else {
                    self.seek_song(ui.ctx(), t);
                }
            }
        } else if only.is_none() && sel.is_some() && !loop_clicked && ui.input(|i| i.pointer.any_click()) && !resp.hovered() && !resp.clicked() {
            // A click anywhere else lets go of the tab.
            ui.data_mut(|d| d.remove::<(String, usize)>(sel_key));
            sel = None;
        }
        // Delete or Backspace takes the selected tab out of the song (Undo puts it back).
        if let Some((id, nth)) = sel.clone() {
            let del = ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace));
            if del && !super::typing_now(ui.ctx()) && self.editor_open().is_none() && !self.busy() {
                ui.data_mut(|d| d.remove::<(String, usize)>(sel_key));
                if let Some(i) = song.order.iter().enumerate().filter(|(_, x)| **x == id).map(|(i, _)| i).nth(nth) {
                    let name = section_label(view, &id);
                    let label = |x: &str| section_label(view, x);
                    match arrange(&song.order, i, Arrange::Out, &name, &label) {
                        Some((o, say, undo, _)) => self.call_with("set_song", json!({ "order": o }), super::Pending { say: Some(format!("{say} Undo puts it back.")), undo: Some((undo, None)) }),
                        None => self.say(last_part_words(view, &id), true),
                    }
                }
                return;
            }
        }
        // Delete with nothing chosen says what it would do, instead of nothing.
        if sel.is_none() && only.is_none() && ui.data(|d| d.get_temp::<String>(egui::Id::new(ROW_SEL))).is_none() && ui.ui_contains_pointer() && !super::typing_now(ui.ctx()) && self.editor_open().is_none() && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
            self.say("Click a part's name on top first; then Delete takes it out of the song.", false);
        }
        // A part's own menu (right-click its tab).
        let menu_key = egui::Id::new(("song-menu-sec", only.unwrap_or("")));
        if resp.secondary_clicked() {
            match resp.interact_pointer_pos().and_then(|p| copy_at(t_of(p.x))) {
                Some((_, id, nth)) => {
                    ui.data_mut(|d| d.insert_temp(menu_key, (id, nth)));
                }
                None => {
                    ui.data_mut(|d| d.remove::<(String, usize)>(menu_key));
                }
            }
        }
        let ctx_copy = ui.data(|d| d.get_temp::<(String, usize)>(menu_key));
        let mut act: Option<SecAct> = None;
        egui::Popup::context_menu(resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            let Some((id, nth)) = ctx_copy.clone() else {
                ui.label(RichText::new("Right-click a part.").weak());
                return;
            };
            let name = section_label(view, &id);
            ui.label(RichText::new(&name).strong());
            let looped = view.section.as_deref() == Some(id.as_str()) && self.sel_copy == nth;
            if ui.button(if looped { "Stop looping" } else { "Loop it" }).clicked() {
                act = Some(SecAct::Loop(id.clone(), nth));
                ui.close();
            }
            if only.is_none() && ui.button("Open it").on_hover_text("Its own panel: its tracks, chords, tempo and notes.").clicked() {
                act = Some(SecAct::Open(id.clone()));
                ui.close();
            }
            ui.menu_button("Name it", |ui| {
                if let Some(n) = self.name_choices(ui, view, song, &id) {
                    act = Some(SecAct::Rename(id.clone(), n));
                    ui.close();
                }
            });
            ui.separator();
            if let Some(i) = song.order.iter().enumerate().filter(|(_, x)| **x == id).map(|(i, _)| i).nth(nth) {
                let label = |x: &str| section_label(view, x);
                for (how, text) in [(Arrange::Repeat, "Repeat it"), (Arrange::Earlier, "Move earlier"), (Arrange::Later, "Move later"), (Arrange::Out, "Take out of the song")] {
                    if let Some(change) = arrange(&song.order, i, how, &name, &label) {
                        if ui.button(text).clicked() {
                            act = Some(SecAct::Order(change.0, change.1, change.2));
                            ui.close();
                        }
                    }
                }
            }
        });
        match act {
            Some(SecAct::Loop(id, nth)) => self.toggle_loop_copy(&id, nth),
            Some(SecAct::Open(id)) => self.open_section(&id),
            Some(SecAct::Rename(id, n)) => self.rename_part(view, song, &id, &n),
            Some(SecAct::Order(order, say, label)) => self.call_with("set_song", json!({ "order": order }), super::Pending { say: Some(say), undo: Some((label, None)) }),
            None => {}
        }
    }

    /// One of the band's rows on the song: its name, mute and solo, then what it plays in each part.
    #[allow(clippy::too_many_arguments)]
    fn band_row(&mut self, ui: &mut Ui, view: &View, song: &SongView, i: usize, label: &'static str, sub_lanes: &[&str], g: &super::tracks::Geom, only: Option<&str>) {
        let row_h = g.row_h;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), egui::Sense::hover());
        self.keep_in_sight(ui, rect, &format!("band:{label}"));
        if !ui.is_rect_visible(rect) {
            return;
        }
        let v = ui.visuals().clone();
        let lanes = egui::Rect::from_min_max(egui::pos2(g.left, rect.top()), egui::pos2(g.right.min(rect.right()), rect.bottom()));
        let x_of = |t: f64| g.left + ((t - g.left_s) as f32) * g.pps;
        let t_of = |x: f32| g.left_s + ((x - g.left) / g.pps) as f64;
        let p = ui.painter_at(rect);
        let lp = ui.painter_at(lanes);
        let top = rect.top();
        p.rect_filled(rect, 0.0, if i % 2 == 1 { v.extreme_bg_color.gamma_multiply(0.9) } else { v.extreme_bg_color });
        p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, v.faint_bg_color));
        let colour = target_colour(label);
        let idx: Vec<usize> = row_sources(label).iter().filter_map(|s| render::sources::SOURCES.iter().position(|x| x == s)).collect();
        let muted = !idx.is_empty() && idx.iter().all(|&k| view.mute.get(k).copied().unwrap_or(false));
        // Several can be soloed at once ("bass,drums"): a row is soloed when it is in the list.
        let solo_list = render::mix::solo_list(&view.solo);
        let soloed = solo_list.contains(&label);
        let quiet = muted || (!solo_list.is_empty() && !soloed && !solo_list.contains(&"master"));
        let (one, hint) = if matches!(label, "guitar" | "keys" | "lead") { lane_label(Some(song), label) } else { (None, String::new()) };
        let part_inst = only.and_then(|id| song.sections.iter().find(|x| x.id == id)).and_then(|x| x.parts.iter().find(|(l, _)| l == label).map(|(_, inst)| inst_title(inst).to_lowercase()));
        let named = lane_named(view, label);
        let shown = named.clone().or(part_inst).or_else(|| one.map(|n| n.to_lowercase())).unwrap_or_else(|| label.to_string());
        p.rect_filled(egui::Rect::from_min_size(egui::pos2(rect.left() + 2.0, top + 4.0), vec2(4.0, row_h - 8.0)), 1.0, colour);
        let name_r = egui::Rect::from_min_max(egui::pos2(rect.left() + 10.0, top), egui::pos2(lanes.left() - 46.0, top + row_h));
        p.with_clip_rect(name_r).text(name_r.left_center(), egui::Align2::LEFT_CENTER, cap_first(&shown), egui::FontId::proportional(12.5), if quiet { v.weak_text_color() } else { colour });
        let tip = if hint.is_empty() { format!("The {label}, played by the band in each part. Double-click a part to change its notes.") } else { format!("The {label} row. {hint} Double-click a part to change its notes.") };
        let tip = format!("{tip} Right-click to rename it, remove it or make it a track.");
        let name_resp = ui.interact(name_r, ui.id().with(("lane-name", label)), egui::Sense::click()).on_hover_text(tip);
        let row_key = format!("band:{label}");
        if name_resp.clicked() {
            select_row(ui.ctx(), &row_key);
        }
        if row_selected(ui.ctx(), &row_key) {
            p.rect_stroke(name_r.expand2(vec2(4.0, -3.0)), 3.0, Stroke::new(1.0, colour), egui::StrokeKind::Inside);
        }
        let sr = egui::Rect::from_center_size(egui::pos2(lanes.left() - 12.0, top + row_h * 0.5), vec2(18.0, 16.0));
        let mr = sr.translate(vec2(-21.0, 0.0));
        let mut row_hit: Option<bool> = None;
        if ui.put(mr, egui::Button::selectable(muted, RichText::new("M").small())).on_hover_text(format!("Mute: silence the {label}. Click again to bring it back.")).clicked() {
            row_hit = Some(true);
        }
        if ui.put(sr, egui::Button::selectable(soloed, RichText::new("S").small())).on_hover_text(format!("Solo: hear only the {label}, with anything else you soloed. Click again to take it out of the solo.")).clicked() {
            row_hit = Some(false);
        }
        // Each part's own stripe, so the parts line up with their tabs above.
        let mut cells: Vec<(egui::Rect, String, bool)> = vec![];
        for (n, s) in song.sections.iter().enumerate() {
            if only.is_some_and(|id| id != s.id) {
                continue;
            }
            let (x0, x1) = (x_of(s.start_s), x_of(s.start_s + s.dur_s));
            if x1 < lanes.left() || x0 > lanes.right() {
                continue;
            }
            if n % 2 == 1 {
                lp.rect_filled(egui::Rect::from_min_max(egui::pos2(x0, top), egui::pos2(x1, rect.bottom())), 0.0, Color32::from_white_alpha(5));
            }
            lp.line_segment([egui::pos2(x0, top), egui::pos2(x0, rect.bottom())], Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color));
            let bar_w = if s.bars > 0 { (x1 - x0) / s.bars as f32 } else { 0.0 };
            if bar_w > 6.0 {
                for b in 1..s.bars {
                    let x = x0 + bar_w * b as f32;
                    lp.line_segment([egui::pos2(x, top), egui::pos2(x, rect.bottom())], Stroke::new(1.0, Color32::from_white_alpha(8)));
                }
            }
            let (a, b) = (s.start_s as f32, (s.start_s + s.dur_s) as f32);
            let empty = !song.takes.iter().any(|t| t.0 == label && t.1 < b && t.1 + t.2 > a)
                && !song.lanes.iter().any(|(l, e)| sub_lanes.contains(&l.as_str()) && e.iter().any(|e| e[0] >= a && e[0] < b));
            cells.push((egui::Rect::from_min_max(egui::pos2(x0 + 1.0, top + 2.0), egui::pos2(x1 - 1.0, rect.bottom() - 2.0)), s.id.clone(), empty));
        }
        // The recorded playing in this row, to draw and to move and trim.
        let mut spans: Vec<Span> = vec![];
        let mut waves = vec![];
        if let Some(tv) = view.tracks.as_ref() {
            for (n, (lane, start, len, _)) in song.takes.iter().enumerate() {
                let Some((sec, id)) = song.take_ids.get(n).filter(|_| lane == label) else { continue };
                let Some(ti) = tv.takes.iter().find(|t| t.section == *sec && t.take.id == *id) else { continue };
                let wave = tv.waves.get(&ti.take.file).cloned();
                let file_s = wave.as_ref().map(|w| w.len_s).unwrap_or(ti.take.src_start_s + *len as f64 * 4.0);
                let sec_end = song.sections.iter().find(|s| s.id == *sec).map(|s| s.start_s + s.dur_s).unwrap_or((*start + *len) as f64);
                spans.push(take_span(ti, *start as f64, *len as f64, file_s, sec_end));
                waves.push(wave);
            }
        }
        let sub = row_h / sub_lanes.len().max(1) as f32;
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
                    let y = top + 3.0 + (row_h - 7.0) * (1.0 - (e[2] - lo) / range);
                    lp.line_segment([egui::pos2(xa, y), egui::pos2(xb.max(xa + 1.5), y)], Stroke::new(if row_h > 40.0 { 2.2 } else { 1.6 }, dim(colour, (0.5 + 0.5 * (e[3] / 127.0).clamp(0.0, 1.0)) * alpha)));
                }
            }
        }
        // A lane that changes sound from part to part (keys here, a tenor sax there) says in each part what
        // plays it, so nobody has to open the part to find out.
        if matches!(label, "guitar" | "keys" | "lead") {
            let sounds = lane_sounds(song, label);
            if sounds.len() > 1 || sounds.iter().any(|i| i != label) {
                for sec in song.sections.iter().filter(|s| only.is_none_or(|id| s.id == id)) {
                    let Some((_, inst)) = sec.parts.iter().find(|(l, _)| l == label) else { continue };
                    let (xa, xb) = (x_of(sec.start_s).max(lanes.left()), x_of(sec.start_s + sec.dur_s).min(lanes.right()));
                    if xb - xa < 46.0 || row_h < 14.0 {
                        continue;
                    }
                    let cell = egui::Rect::from_min_max(egui::pos2(xa, top), egui::pos2(xb - 2.0, top + row_h));
                    let cp = lp.with_clip_rect(cell);
                    let gl = cp.layout_no_wrap(inst_title(inst).to_lowercase(), egui::FontId::proportional(9.0), dim(colour, 0.9 * alpha));
                    let at = egui::pos2(xa + 3.0, top + row_h - 1.0 - gl.size().y);
                    cp.rect_filled(egui::Rect::from_min_size(at - vec2(2.0, 0.0), gl.size() + vec2(4.0, 0.0)), 2.0, v.extreme_bg_color.gamma_multiply(0.85));
                    cp.galley(at, gl, colour);
                }
            }
        }
        let resp = ui.interact(lanes, ui.id().with(("band-cells", label)), egui::Sense::click());
        let on_piece = self.pieces(ui, lanes, (top + 2.0, top + row_h - 2.0), g, &spans, &waves, colour, quiet, label);
        // The row's own menu, as a track's: on its name or anywhere along it.
        let title = cap_first(named.as_deref().unwrap_or(label));
        let mut act: Option<(&str, serde_json::Value, String, String)> = None;
        let mut menu = |ui: &mut Ui, st: &mut St| {
            ui.label(RichText::new(&title).strong());
            let make = if label == "voice" { "Cut and move its takes" } else { "Change its notes" };
            if ui.button(make).on_hover_text(format!("Opens {title} so you can change every note: it plays exactly the same until you do. Undo turns it back.")).clicked() {
                act = Some(st.band_to_track_call(view, label));
                ui.close();
            }
            ui.separator();
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut st.tracks_ui.rename).hint_text("a new name").desired_width(120.0));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let new = st.tracks_ui.rename.trim().to_string();
                if (ui.button("Rename").clicked() || enter) && !new.is_empty() && new != title {
                    act = Some(("set_band_lane", json!({ "lane": label, "name": new }), format!("{title} is now called {new}."), format!("renaming {title}")));
                    st.tracks_ui.rename.clear();
                    ui.close();
                }
            });
            if named.is_some() && ui.button(format!("Call it {} again", cap_first(label))).clicked() {
                act = Some(("set_band_lane", json!({ "lane": label, "name": "" }), format!("{title} is called {} again.", cap_first(label)), format!("renaming {title}")));
                ui.close();
            }
            ui.separator();
            if ui.button(format!("Remove {title}")).on_hover_text("Takes it out of every part. Undo brings it back.").clicked() {
                act = Some(band_remove_call(label, &title));
                ui.close();
            }
        };
        egui::Popup::context_menu(&name_resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| menu(ui, self));
        egui::Popup::context_menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| menu(ui, self));
        if let Some((tool, args, say, undo)) = act {
            if tool == "band_to_track" && label == "drums" && self.tracks_ui.editor.as_ref().is_some_and(|e| e.band_drums) {
                self.tracks_ui.editor = None;
            }
            self.track_call(tool, args, say, undo);
            return;
        }
        let hover = resp.hover_pos().and_then(|p| cells.iter().find(|(r, ..)| r.contains(p)).cloned());
        if let Some((r, sec, empty)) = &hover {
            if *empty && label != "voice" {
                // An empty part of the row says how to start.
                super::tracks::empty_hint(&lp, *r, v.weak_text_color());
            }
            let what = if label == "voice" { "Your singing goes here: record a take over the song." } else if *empty { "Nothing here yet. Double-click to write its notes." } else { "Double-click to change its notes." };
            resp.clone().on_hover_text(format!("The {label} in {}. {what}", section_label(view, sec)));
        }
        let x = x_of(g.play_s);
        if x >= lanes.left() && x <= lanes.right() {
            lp.line_segment([egui::pos2(x, top), egui::pos2(x, rect.bottom())], Stroke::new(2.0, Color32::WHITE));
        }
        if let Some(mute) = row_hit {
            let srcs = row_sources(label);
            if mute {
                let on = !muted;
                self.set_mute(&srcs, on);
                self.say(if on { format!("Muted: {label}.") } else { format!("Back: {label}.") }, false);
            } else {
                // In or out of the solo, the others soloed stay soloed.
                let on = !soloed;
                let mut list: Vec<String> = render::mix::solo_list(&view.solo).into_iter().map(String::from).filter(|x| x != label).collect();
                if on {
                    list.push(label.to_string());
                }
                self.set_solo(&list.join(","));
                let names: Vec<String> = list.iter().map(|x| lane_named(view, x).unwrap_or_else(|| x.clone())).collect();
                self.say(
                    match names.as_slice() {
                        [] => super::after_solo_text(view),
                        [one] => format!("Only the {one} can be heard. Click S again to hear everything."),
                        [rest @ .., last] => format!("Only the {} and {last} can be heard. Click S again to take one out.", rest.join(", ")),
                    },
                    false,
                );
            }
            return;
        }
        if resp.clicked() {
            let Some(at) = resp.interact_pointer_pos() else { return };
            let cell = cells.iter().find(|(r, ..)| r.contains(at)).map(|c| c.1.clone());
            if let Some(sec) = cell.filter(|sec| super::tracks::second_click(ui, &resp, &format!("band/{label}/{sec}"))) {
                self.cell_seek_back(ui.ctx());
                self.write_band_notes(ui.ctx(), &sec, label, only.is_some());
                return;
            }
            if !on_piece {
                self.cell_seek(ui.ctx(), t_of(at.x));
            }
        }
    }

    /// Where the band's notes for one row in one part are written: that part's panel, on that row.
    fn write_band_notes(&mut self, ctx: &egui::Context, sec: &str, label: &str, here: bool) {
        if label == "drums" {
            // The band's drums are a grid of steps: moving one hit off it, or changing one hit's sound, needs
            // a track. Offered once, in one line over the song.
            offer_band_track(ctx, label);
        }
        let lane = match label {
            "voice" => "takes",
            l => l,
        };
        let has = self.view.as_ref().and_then(|v| v.song.as_ref()).and_then(|s| s.sections.iter().find(|x| x.id == sec)).is_some_and(|x| lane == "takes" || (lane == "drums" && x.drums) || x.play.iter().any(|p| p.lane == lane));
        let name = self.part_name(sec);
        if lane == "drums" && has {
            // The band's drums are written in the Editor, like a drum track (seq worker).
            self.open_band_drums(sec);
            self.say(format!("The drums in {name}: click a square to add or remove a hit."), false);
            return;
        }
        // The part's panel shows that row's notes first.
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new(("part-lane-want", sec)), lane.to_string());
            d.insert_temp(egui::Id::new(("part-lane", sec)), lane.to_string());
        });
        if !here {
            self.open_section(sec);
        }
        if has {
            self.say(format!("The {label} in {name}: its notes are below. Double-click on the notes grid to add one."), false);
        } else {
            self.say(format!("{name} has no {label} part yet: click + Add a part below and pick {}.", cap_first(label)), false);
        }
    }

    /// Once a project is open and the whole song has been played through, a track that plays nothing is said
    /// in the status line (once for each project and trouble); its row keeps the mark and the words on hover.
    fn say_silent_track(&mut self, ctx: &egui::Context, view: &View) {
        let Some(tv) = view.tracks.as_ref() else { return };
        let Some(words) = tv.tracks.iter().filter_map(|t| super::tracks::track_trouble(&view.track_notes, &t.name)).find(|(silent, _)| *silent).map(|(_, w)| w) else { return };
        let key = egui::Id::new(("silent-said", self.project.clone(), words.clone()));
        if ctx.data(|d| d.get_temp::<bool>(key)).is_some() || self.busy() {
            return;
        }
        ctx.data_mut(|d| d.insert_temp(key, true));
        self.say(words, false);
    }

    /// Makes a band row a track: the call, its words and its Undo label. The track takes the row's name, or
    /// "Drums 2" when a track has that name already.
    fn band_to_track_call(&self, view: &View, label: &str) -> (&'static str, serde_json::Value, String, String) {
        let title = cap_first(&lane_named(view, label).unwrap_or_else(|| label.to_string()));
        let taken = |n: &str| view.tracks.as_ref().is_some_and(|t| t.tracks.iter().any(|x| x.name.eq_ignore_ascii_case(n)));
        let name = (1..).map(|k| if k == 1 { title.clone() } else { format!("{title} {k}") }).find(|n| !taken(n)).unwrap_or_default();
        (
            "band_to_track",
            json!({ "lane": label, "name": name }),
            {
                // Its blocks go with it, out of the Blocks panel: say where they are now.
                let blocks: Vec<String> = view.chains.iter().filter(|c| c.target == label).flat_map(|c| c.blocks.iter().map(|b| b.name.clone())).collect();
                let moved = match blocks.len() {
                    0 => String::new(),
                    1 => format!(" {} moved with it: Mixer > {name} > Effects.", blocks[0]),
                    _ => format!(" {} moved with it: Mixer > {name} > Effects.", and_list(&blocks)),
                };
                format!("{name} is a track now: double-click a part on it to change any note.{moved} Undo turns it back.")
            },
            format!("making {title} a track"),
        )
    }

    /// Delete or Backspace on a selected row (its name clicked) takes it out; Undo brings it back.
    fn row_keys(&mut self, ui: &mut Ui, view: &View) {
        let ctx = ui.ctx().clone();
        let hit = ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new(ROW_HIT))).unwrap_or(false);
        let Some(sel) = ctx.data(|d| d.get_temp::<String>(egui::Id::new(ROW_SEL))) else { return };
        if !hit && ctx.input(|i| i.pointer.primary_clicked()) {
            // A click anywhere else lets go of the row.
            ctx.data_mut(|d| d.remove::<String>(egui::Id::new(ROW_SEL)));
            return;
        }
        if super::typing_now(&ctx) || self.editor_open().is_some() || self.busy() {
            return;
        }
        if sel.starts_with("take:") || sel.starts_with("clip:") {
            self.piece_keys(&ctx, &sel);
            return;
        }
        let del = ctx.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace));
        if !del {
            return;
        }
        ctx.data_mut(|d| d.remove::<String>(egui::Id::new(ROW_SEL)));
        if let Some(label) = sel.strip_prefix("band:") {
            let title = cap_first(&lane_named(view, label).unwrap_or_else(|| label.to_string()));
            let (tool, args, say, undo) = band_remove_call(label, &title);
            self.track_call(tool, args, say, undo);
        } else if let Some(id) = sel.strip_prefix("track:") {
            let Some(t) = view.tracks.as_ref().and_then(|t| t.track(id)).cloned() else { return };
            self.track_call("remove_track", json!({ "track": t.id }), format!("Removed the track {}. Undo brings it back.", t.name), format!("removing the track {}", t.name));
        }
    }

    /// One line over the rows: "Want to change single hits in Drums?" with one button (made a
    /// track, undoable) and "Not now". Returns the height it took.
    fn band_track_offer(&mut self, ui: &mut Ui, view: &View, song: &SongView) -> f32 {
        let key = egui::Id::new(OFFER_KEY);
        let Some(label) = ui.data(|d| d.get_temp::<String>(key)) else { return 0.0 };
        if !self.band_rows(view, song).iter().any(|(l, _)| *l == label) {
            // Made a track (or emptied) another way: nothing left to offer.
            ui.data_mut(|d| d.remove::<String>(key));
            return 0.0;
        }
        let title = cap_first(&lane_named(view, &label).unwrap_or_else(|| label.clone()));
        let top = ui.cursor().top();
        let mut choice = None;
        egui::Frame::new().fill(ui.visuals().faint_bg_color).inner_margin(egui::Margin::symmetric(8, 4)).corner_radius(4.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Want to change single hits in {title}?"));
                if ui.add_enabled(!self.busy(), egui::Button::new(RichText::new("Change its notes").strong()))
                    .on_hover_text(format!("{title} keeps playing exactly the same, and every hit can be moved, added or taken out. Undo turns it back."))
                    .clicked()
                {
                    choice = Some(true);
                }
                if ui.button("Not now").clicked() {
                    choice = Some(false);
                }
            });
        });
        if let Some(yes) = choice {
            ui.data_mut(|d| d.remove::<String>(key));
            if yes {
                // The band's drum grid has nothing left to show once the drums are a track.
                if self.tracks_ui.editor.as_ref().is_some_and(|e| e.band_drums) && label == "drums" {
                    self.tracks_ui.editor = None;
                }
                let (tool, args, say, undo) = self.band_to_track_call(view, &label);
                self.track_call(tool, args, say, undo);
            }
        }
        ui.cursor().top() - top
    }

    /// The "+" tab's menu: an intro or an outro made from the song's parts, a part from Jam, or a new empty part.
    fn plus_menu(&mut self, ui: &mut Ui, view: &View, song: &SongView) {
        let busy = self.busy();
        // An intro is made from the first real part, an outro from the last (not from each other).
        let body = |x: &&String| !matches!(x.as_str(), "intro" | "outro");
        let first = song.order.iter().find(body).cloned();
        let last = song.order.iter().rev().find(body).cloned();
        let main_key = song_key_parts(view, song).1.map(|m| m.1);
        let home = main_key.as_deref().map(jam::key_chord);
        // The chord that leads home: the fifth above it, as a seventh in a minor key (B7 -> Em, D -> G).
        let lead_in = main_key.as_deref().and_then(song::theory::key_tonic).map(|(pc, minor)| {
            let sig = (pc + if minor { 3 } else { 0 }) % 12;
            format!("{}{}", song::theory::note_name((pc + 7) % 12, song::theory::sig_flats(sig)), if minor { "7" } else { "" })
        });
        // (name, source, place, label, thin, chords)
        let mut add: Option<(String, String, usize, String, bool, Option<String>)> = None;
        let mut items: Vec<(&str, Option<String>, usize, String, bool, Option<String>, &str)> = vec![];
        if let Some(src) = first.clone() {
            let l = section_label(view, &src);
            items.push(("intro", Some(src.clone()), 1, format!("Add an intro: 4 bars of {l}, drums and bass only"), true, None, "A quiet start: the first 4 bars of that part with only its drums and bass. Open it to change it; Undo takes it away."));
            items.push(("intro", Some(src), 1, format!("Add an intro: 4 bars of {l}, the whole band"), false, None, "A copy of that part's first 4 bars, band and your playing. Open it to change it; Undo takes it away."));
        }
        if let Some(src) = last.clone() {
            let l = section_label(view, &src);
            let bars = song.sections.iter().find(|x| x.id == src).map(|x| x.bars).unwrap_or(4).min(4) as usize;
            let chords = song.sections.iter().find(|x| x.id == src).map(|x| x.chords.clone()).unwrap_or_default();
            let ending = home.clone().filter(|_| !chords.trim().is_empty()).map(|h| {
                let mut b: Vec<String> = chords.split('|').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
                if b.is_empty() {
                    b.push(h.clone());
                }
                let mut out: Vec<String> = (0..bars).map(|i| b[i % b.len()].clone()).collect();
                match &lead_in {
                    Some(v) => {
                        out.push(v.clone());
                        out.push(h.clone());
                    }
                    None => {
                        if let Some(l) = out.last_mut() {
                            *l = h.clone();
                        }
                    }
                }
                out.join(" | ")
            });
            let key_words = main_key.clone().unwrap_or_default();
            let text = match (&ending, &lead_in) {
                (Some(_), Some(v)) => format!("Add an outro: {bars} bars of {l}, then two bars of {v} leading home to {key_words}"),
                (Some(_), _) => format!("Add an outro: {bars} bars of {l}, ending in {key_words}"),
                _ => format!("Add an outro: {bars} bars of {l}"),
            };
            items.push(("outro", Some(src), song.order.len() + 1, text, false, ending, "The end of the song: the band and your playing go through that part once more, then two more bars lead home to the song's key. Open it to change it; Undo takes it away."));
        }
        ui.add_enabled_ui(!busy, |ui| {
            for (name, src, at, text, thin, chords, hint) in items {
                let Some(src) = src else { continue };
                // The song has one of that kind already (by its name or how it is called on its tab).
                let taken = song.all.iter().any(|x| x.starts_with(name) || section_label(view, x).to_lowercase().starts_with(name));
                if taken {
                    continue;
                }
                if ui.button(text).on_hover_text(hint).clicked() {
                    let srcl = section_label(view, &src);
                    add = Some((name.to_string(), src, at, srcl, thin, chords));
                    ui.close();
                }
            }
            // Parts made in Jam that the song does not play.
            let rest: Vec<String> = song.all.iter().filter(|x| !song.order.contains(x)).cloned().collect();
            if !rest.is_empty() {
                ui.separator();
                ui.label(RichText::new("A part you made that the song does not play yet:").weak().small());
                for x in &rest {
                    let label = section_label(view, x);
                    if ui.button(&label).clicked() {
                        let mut o = song.order.clone();
                        o.push(x.clone());
                        self.call_with("set_song", json!({ "order": o }), super::Pending { say: Some(format!("{} is added at the end of the song.", cap_first(&label))), undo: Some((format!("adding {label} at the end"), None)) });
                        ui.close();
                    }
                }
            }
            ui.separator();
            if ui.button("A new empty part (4 bars)").on_hover_text("An empty part at the end of the song, at the song's tempo. Open it to give it chords and notes.").clicked() {
                let name = fresh_part_name(&song.all);
                let mut args = json!({ "section": name, "bars": 4, "at": song.order.len() + 1 });
                if let Some(t) = song.sections.last().map(|s| s.tempo) {
                    args["tempo"] = json!(t.round());
                }
                let title = crate::builder::part_title(&name);
                self.call_with("set_section", args, super::Pending { say: Some(format!("Added {title}, 4 empty bars at the end. Double-click its tab to open it and write in it.")), undo: Some((format!("adding {title}"), None)) });
                ui.close();
            }
        });
        if let Some((name, src, at, srcl, thin, chords)) = add {
            let bars = chords.as_ref().map(|c| c.split('|').count() as u32).unwrap_or_else(|| song.sections.iter().find(|x| x.id == src).map(|x| x.bars).unwrap_or(4).min(4));
            let how = if thin { ", drums and bass only" } else { "" };
            let end_key = main_key.unwrap_or_default();
            let tail: Vec<String> = chords.as_ref().map(|c| c.split('|').map(|x| x.trim().to_string()).collect()).unwrap_or_default();
            let ends = match tail.as_slice() {
                [.., v, h] if bars >= 3 => format!(", then {v} and {h} bring it home to {end_key}"),
                [.., h] => format!(", ending on {h} ({end_key})"),
                _ => String::new(),
            };
            let shown = if name == "outro" && lead_in.is_some() && bars >= 3 && tail.len() >= 2 { bars - 2 } else { bars };
            let say = format!("Added an {name}: {shown} bars of {srcl}{how}{ends}, {}. Double-click its tab to open it.", if name == "intro" { "before everything" } else { "after everything" });
            let mut args = json!({ "section": name, "copy_from": src, "bars": bars, "at": at, "thin": thin });
            if let Some(c) = chords {
                args["chords"] = json!(c);
                if name == "outro" && lead_in.is_some() && bars >= 3 {
                    args["takes_bars"] = json!(bars - 2);
                }
            }
            self.call_with("set_section", args, super::Pending { say: Some(say), undo: Some((format!("adding the {name}"), None)) });
        }
    }

    /// The names a part can be given (intro and outro only where they fit), and a field for any other.
    fn name_choices(&mut self, ui: &mut Ui, view: &View, song: &SongView, id: &str) -> Option<String> {
        let _ = view;
        let mut rename: Option<String> = None;
        ui.label(RichText::new("Call it:").weak());
        for n in ["intro", "verse", "chorus", "bridge", "solo", "outro"] {
            if id == n {
                ui.add_enabled(false, egui::Button::new(format!("{} (its name now)", crate::builder::part_title(n))));
                continue;
            }
            let taken = song.all.iter().any(|x| x == n);
            // An intro opens the song and an outro ends it: offer them only there, and only once.
            let first = song.order.first().map(|x| x.as_str()) == Some(id);
            let last = song.order.last().map(|x| x.as_str()) == Some(id);
            if (n == "intro" && (taken || !first)) || (n == "outro" && (taken || !last)) {
                continue;
            }
            let pick = if taken { (2..10).map(|k| format!("{n}-{k}")).find(|c| !song.all.iter().any(|x| x == c)).unwrap_or_else(|| n.to_string()) } else { n.to_string() };
            if ui.button(crate::builder::part_title(&pick)).clicked() {
                rename = Some(pick);
            }
        }
        ui.separator();
        let key = egui::Id::new(("rename-text", id));
        let mut t: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
        let r = ui.add(egui::TextEdit::singleline(&mut t).hint_text("another name").desired_width(140.0));
        ui.data_mut(|d| d.insert_temp(key, t.clone()));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.button("Name it").clicked() || enter) && !t.trim().is_empty() {
            rename = Some(t.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("-"));
            ui.data_mut(|d| d.remove::<String>(key));
        }
        rename
    }

    /// Gives a part a new name (undoable).
    fn rename_part(&mut self, view: &View, song: &SongView, id: &str, n: &str) {
        if n == id {
            return;
        }
        let name = section_label(view, id);
        if song.all.iter().any(|x| x == n) {
            self.say(format!("There is already a part called {}. Pick another name.", crate::builder::part_title(n)), true);
            return;
        }
        let nt = crate::builder::part_title(n);
        let say = format!("{} is now called {nt}.", cap_first(&name));
        self.call_with("set_section", json!({ "section": id, "rename": n }), super::Pending { say: Some(say), undo: Some((format!("naming {name} {nt}"), None)) });
    }
}

enum SecAct {
    Loop(String, usize),
    Open(String),
    Rename(String, String),
    /// The new order, what to say and what Undo calls it.
    Order(Vec<String>, String, String),
}

const ROW_SEL: &str = "song-sel-row";
const ROW_HIT: &str = "song-row-hit";
const OFFER_KEY: &str = "band-track-offer";

/// Selects a row of the Song tab (its name was clicked): "band:drums" or "track:<id>". Delete takes it out.
pub(super) fn select_row(ctx: &egui::Context, key: &str) {
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new(ROW_SEL), key.to_string());
        d.insert_temp(egui::Id::new(ROW_HIT), true);
    });
}

pub(super) fn row_selected(ctx: &egui::Context, key: &str) -> bool {
    ctx.data(|d| d.get_temp::<String>(egui::Id::new(ROW_SEL))).is_some_and(|k| k == key)
}

/// Offers, in one line over the Song rows, to make a band row a track that can be edited note by note: for
/// when the person tries something its band part cannot hold (the Editor can call this too).
pub(crate) fn offer_band_track(ctx: &egui::Context, lane: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(OFFER_KEY), lane.to_string()));
}

/// The name the person gave a band row ("Beat" for the drums), if any.
fn lane_named(view: &View, lane: &str) -> Option<String> {
    view.tracks.as_ref().and_then(|t| t.lane_names.get(lane)).map(|n| n.trim().to_string()).filter(|n| !n.is_empty())
}

fn band_remove_call(label: &str, title: &str) -> (&'static str, serde_json::Value, String, String) {
    ("set_band_lane", json!({ "lane": label, "remove": true }), format!("Took {title} out of every part. Undo brings it back."), format!("removing {title}"))
}

/// What Delete on the song's only part says: the song keeps one part, and how to keep just its drums.
fn last_part_words(view: &crate::builder::View, id: &str) -> String {
    let title = section_label(view, id);
    let others: Vec<String> = view.song.as_ref().map(|s| {
        let mut l: Vec<String> = s.takes.iter().zip(s.take_ids.iter()).filter(|(_, (sec, _))| sec == id).map(|(t, _)| t.0.clone()).collect();
        l.dedup();
        l
    }).unwrap_or_default().into_iter().filter(|l| l != "drums").map(|l| cap_first(&l)).collect();
    let rows = if others.is_empty() { "a row".to_string() } else { others.join(" or ") };
    format!("{title} is the only part, so it stays. To play over just the drums, mute {rows} (M), or click the playing in it and press Delete.")
}

/// How long one turn of a loop is, in bars and beats: "4 bars", "3 bars and 2 beats", "3 beats".
fn loop_words(sp: &Span) -> String {
    let beats = (sp.turn.unwrap_or(0.0) / sp.beat_s * 4.0).round() / 4.0;
    let per = (sp.bar_s / sp.beat_s).round().max(1.0);
    let (bars, rest) = ((beats / per).floor(), beats - (beats / per).floor() * per);
    let n = |x: f64, one: &str| {
        let v = if (x - x.round()).abs() < 1e-6 { format!("{}", x.round()) } else { format!("{x}") };
        if v == "1" { format!("1 {one}") } else { format!("{v} {one}s") }
    };
    match (bars > 0.0, rest > 1e-6) {
        (true, true) => format!("{} and {}", n(bars, "bar"), n(rest, "beat")),
        (true, false) => n(bars, "bar"),
        _ => n(rest, "beat"),
    }
}

/// A part's name, then shorter forms of it for a narrow tab: the first letters of its first word and
/// its number, if it has one ("Chorus 2", "Cho 2", "Ch 2", "C2"). Never a word cut anywhere else.
pub(super) fn short_names(title: &str) -> Vec<String> {
    let mut words: Vec<&str> = title.split_whitespace().collect();
    let num = words.last().filter(|w| words.len() > 1 && w.chars().all(|c| c.is_ascii_digit())).map(|w| w.to_string());
    if num.is_some() {
        words.pop();
    }
    let first = words.first().copied().unwrap_or("");
    let mut out = vec![title.to_string()];
    for n in [3usize, 2, 1] {
        if first.chars().count() <= n {
            continue;
        }
        let head: String = first.chars().take(n).collect();
        out.push(match (&num, n) {
            (Some(k), 1) => format!("{head}{k}"),
            (Some(k), _) => format!("{head} {k}"),
            (None, _) => head,
        });
    }
    out.dedup();
    out
}

/// "A", "A and B", "A, B and C".
fn and_list(x: &[String]) -> String {
    match x {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The arranging moves on one part of the order.
#[derive(Clone, Copy)]
pub(super) enum Arrange {
    Repeat,
    Earlier,
    Later,
    Out,
}

/// What an arranging move does to the order for the part at place `i`: the new order, what to say
/// and what Undo calls it (None when it cannot be done there). A move goes past copies of the same
/// part right beside it, so something on screen really changes.
pub(super) fn arrange(order: &[String], i: usize, how: Arrange, name: &str, label: &dyn Fn(&str) -> String) -> Option<(Vec<String>, String, String, Option<usize>)> {
    let id = order.get(i)?.clone();
    let n = order.len();
    let mut o = order.to_vec();
    // "Idea A" when it plays once; "Idea A's second time" when it plays more often.
    let copies = order.iter().filter(|x| **x == id).count();
    let which = |at: &[String], k: usize| -> String {
        if copies > 1 { format!("{}'s {} time", cap_first(name), ordinal(at[..k].iter().filter(|x| **x == id).count() + 1)) } else { cap_first(name) }
    };
    let cap = cap_first(name);
    match how {
        Arrange::Repeat => {
            o.insert(i, id.clone());
            let (mut a, mut b) = (i, i);
            while a > 0 && o[a - 1] == id {
                a -= 1;
            }
            while b + 1 < o.len() && o[b + 1] == id {
                b += 1;
            }
            let c = b - a + 1;
            let times = if c == 2 { "twice".to_string() } else { format!("{c} times") };
            Some((o, format!("{cap} now plays {times} in a row here."), format!("repeating {name}"), Some(i)))
        }
        Arrange::Earlier => {
            let mut j = i;
            while j > 0 && order[j - 1] == id {
                j -= 1;
            }
            if j == 0 {
                return None;
            }
            let x = o.remove(i);
            o.insert(j - 1, x);
            let after = o.get(j).map(|x| label(x)).unwrap_or_default();
            Some((o.clone(), format!("{} now comes before {after}.", which(&o, j - 1)), format!("moving {name} earlier"), Some(j - 1)))
        }
        Arrange::Later => {
            let mut j = i;
            while j + 1 < n && order[j + 1] == id {
                j += 1;
            }
            if j + 1 >= n {
                return None;
            }
            let x = o.remove(i);
            o.insert(j + 1, x);
            let before = o.get(j).map(|x| label(x)).unwrap_or_default();
            Some((o.clone(), format!("{} now comes after {before}.", which(&o, j + 1)), format!("moving {name} later"), Some(j + 1)))
        }
        Arrange::Out => {
            if n < 2 {
                return None;
            }
            o.remove(i);
            Some((o, format!("{cap} is taken out of the song here (the part itself stays, in Jam)."), format!("taking {name} out of the song"), None))
        }
    }
}

/// The text with its first letter a capital (for a name at the start of a sentence).
impl St {
    /// The band's rows on the whole song: the parts that play somewhere, and the ones the person brought
    /// back with "+ Track". A song with nothing at all still shows drums, bass and guitar.
    pub(super) fn band_rows(&self, view: &View, song: &SongView) -> Vec<(&'static str, &'static [&'static str])> {
        let used = |row: &str, srcs: &[&str]| {
            song.takes.iter().any(|t| t.0 == row) || song.lanes.iter().any(|(l, e)| srcs.contains(&l.as_str()) && !e.is_empty())
        };
        let rows: Vec<(&'static str, &'static [&'static str])> = ROWS.iter().copied().filter(|(l, srcs)| used(l, srcs) || self.tracks_ui.band_shown.contains(*l)).collect();
        let free = view.tracks.as_ref().is_some_and(|t| !t.tracks.is_empty());
        if rows.is_empty() && !free { ROWS[..3].to_vec() } else { rows }
    }
}

/// The band row a block target belongs to ("snare" is the drums' row); None for master and the rest.
pub(super) fn row_of_target(target: &str) -> Option<&'static str> {
    ROWS.iter().find(|(l, srcs)| *l == target || srcs.contains(&target)).map(|(l, _)| *l)
}

/// The band's parts, for "+ Track": (row, its name in the menu).
pub(super) fn band_parts() -> Vec<&'static str> {
    ROWS.iter().map(|(l, _)| *l).collect()
}

pub(crate) fn cap_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// What a part is called on the timeline.
/// What going back from `now` to the earlier version `then` does, in the person's words, for Undo after
/// the project was opened again ("Drums became a band row again", "Bass is called Bass again"). Falls
/// back to the newer version's own note when it reads plainly, else to a general sentence.
pub(crate) fn undo_words(then: &song::Song, now: &song::Song) -> String {
    let mut said: Vec<String> = vec![];
    let lane_title = |s: &song::Song, l: &str| {
        let n = s.lane_name(l);
        let mut c = n.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    };
    // Tracks made or taken out.
    for t in now.tracks.iter().filter(|t| !then.tracks.iter().any(|o| o.id == t.id)) {
        match super::tracks::from_lane(t) {
            Some(l) => said.push(format!("{} became a band row again", lane_title(then, l))),
            None => said.push(format!("the track {} came out", t.name)),
        }
    }
    for t in then.tracks.iter().filter(|t| !now.tracks.iter().any(|o| o.id == t.id)) {
        said.push(format!("the track {} came back", t.name));
    }
    for t in now.tracks.iter() {
        if let Some(o) = then.tracks.iter().find(|o| o.id == t.id) {
            if o.name != t.name {
                said.push(format!("{} is called {} again", t.name, o.name));
            } else if o.parts != t.parts {
                said.push(format!("{}'s notes went back", t.name));
            } else if o.mute != t.mute || o.solo != t.solo || o.level_db != t.level_db || o.fx != t.fx || o.pan != t.pan {
                said.push(format!("{} sounds as it did", t.name));
            }
        }
    }
    // Band rows renamed.
    for l in song::model::BAND_LANES {
        if then.lane_name(l) != now.lane_name(l) {
            said.push(format!("{} is called {} again", lane_title(now, l), lane_title(then, l)));
        }
    }
    // Parts made, taken out, moved.
    let added: Vec<&String> = now.order.iter().filter(|x| !then.order.contains(x)).collect();
    let gone: Vec<&String> = then.order.iter().filter(|x| !now.order.contains(x)).collect();
    for x in &added {
        said.push(format!("{} came out of the song", crate::builder::part_title(x)));
    }
    for x in &gone {
        said.push(format!("{} is back in the song", crate::builder::part_title(x)));
    }
    if said.is_empty() && then.order != now.order {
        said.push("the parts are back in their old order".into());
    }
    if then.key != now.key {
        said.push(format!("the song is in {} again", then.key));
    }
    if said.is_empty() {
        // A band row's notes or a part's length or tempo: name the part.
        for sec in &now.sections {
            let Some(o) = then.sections.iter().find(|o| o.id == sec.id) else { continue };
            let title = crate::builder::part_title(&sec.id);
            if o.bars != sec.bars || o.tempo != sec.tempo || o.chords != sec.chords {
                said.push(format!("{title} is as it was"));
            } else if o.drums != sec.drums || o.bass != sec.bass || o.parts != sec.parts || o.takes != sec.takes {
                let lanes: Vec<String> = song::model::BAND_LANES
                    .iter()
                    .filter(|l| match **l {
                        "drums" => o.drums != sec.drums,
                        "bass" => o.bass != sec.bass,
                        "voice" => o.takes != sec.takes,
                        l => o.parts.get(l) != sec.parts.get(l),
                    })
                    .map(|l| lane_title(now, l))
                    .collect();
                said.push(if lanes.is_empty() { format!("{title} is as it was") } else { format!("{} in {title} went back", lanes.join(" and ")) });
            }
        }
    }
    if said.is_empty() {
        let n = now.note.trim();
        // A note written for people ("Set the song's order"), not one in the file's own words ('drumsin', ids).
        if !n.is_empty() && !n.contains(" '") && !n.contains('_') && !n.contains(':') && n.len() < 80 {
            return format!("{} (from before you opened it)", n.trim_end_matches('.'));
        }
        return "the last change to the song (from before you opened it)".into();
    }
    let more = said.len().saturating_sub(3);
    said.truncate(3);
    let mut out = said.join(", ");
    if more > 0 {
        out.push_str(&format!(" and {more} more"));
    }
    let mut c = out.chars();
    let out = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
    format!("{out} (from before you opened it)")
}

pub(crate) fn section_label(view: &View, id: &str) -> String {
    let _ = view;
    crate::builder::part_title(id)
}

impl St {
    /// Plays the song on from two bars before a part (where a key or tempo change can be heard).
    pub(super) fn hear_from(&mut self, id: &str) {
        let Some(view) = self.view.clone() else { return };
        let Some(song) = view.song.clone() else { return };
        let Some(sec) = song.sections.iter().find(|s| s.id == id) else { return };
        let before = song.sections.iter().take_while(|s| s.start_s < sec.start_s).last();
        let back = before.map(|b| (b.dur_s / b.bars.max(1) as f64 * 2.0).min(sec.start_s - b.start_s)).unwrap_or(0.0);
        let t = (sec.start_s - back).max(0.0);
        self.select(None);
        let rate = view.rate as f64;
        let _ = self.remote.send(crate::engine::Msg::Seek((t * rate) as usize));
        if !self.playing {
            self.toggle_play();
        }
        let name = self.part_name(id);
        self.say(format!("Playing from just before {name}."), false);
    }
}

/// An idea's title: "Idea A" for a letter, else its own name ("Verse").
pub(crate) fn idea_title(id: &str) -> String {
    crate::builder::part_title(id)
}

/// "7 parts", or "7 parts, 11 in the order" when some are played more than once.
pub(super) fn parts_text(song: &crate::builder::SongView) -> String {
    let distinct = song.all.len().max(1);
    let placed = song.sections.len();
    let word = if distinct == 1 { "part" } else { "parts" };
    if placed > distinct { format!("{distinct} {word}, {placed} in the order") } else { format!("{distinct} {word}") }
}

/// A part's chords as one text per written bar ("%" repeats the bar before).
pub(super) fn chord_bars(chords: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for bar in chords.split('|') {
        let bar = bar.split_whitespace().collect::<Vec<_>>().join(" ");
        if bar.is_empty() {
            continue;
        }
        // A bar that only repeats or rings on shows the chord that sounds in it.
        if bar.split_whitespace().all(|w| matches!(w, "%" | "." | "-" | "/")) {
            if let Some(b) = out.last().cloned() {
                out.push(b);
            }
            continue;
        }
        out.push(bar);
    }
    out
}


/// An instrument's name as a person says it.
/// The instruments offered for a note part on `lane`: what suits the lane first, no bass sounds.
pub(super) fn lane_instruments(lane: &str, project: &std::path::Path) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = inst::list().into_iter().filter(|(n, _)| n != "bass" && n != "synth-bass").collect();
    // Sounds made for this project (by the agent, from a description) come first.
    // New ones the person has not kept yet are offered too, marked as new.
    let own: Vec<(String, String)> = inst::faust::entries(project)
        .into_iter()
        .map(|e| {
            let m = &e.manifest;
            let name = if e.draft() { format!("{} (new)", m.name) } else { m.name.clone() };
            (format!("custom:{}", m.id), format!("{name}: {}", m.description))
        })
        .collect();
    all.push(("alto-sax".into(), "an alto saxophone: brighter and higher than the tenor (Db3 to Ab5)".into()));
    all.push(("flugelhorn".into(), "a flugelhorn: a softer, darker trumpet".into()));
    let first: &[&str] = match lane {
        "guitar" => &["guitar", "acoustic-guitar", "nylon-guitar"],
        "keys" => &["keys", "organ"],
        _ => &["lead", "trumpet", "flugelhorn", "sax", "alto-sax", "voice"],
    };
    all.sort_by_key(|(n, _)| first.iter().position(|f| f == n).unwrap_or(first.len()));
    own.into_iter().chain(all).collect()
}

/// The name to show for an instrument in a list: a made sound's own name, else the usual title.
pub(super) fn sound_label(name: &str, about: &str) -> String {
    if name.starts_with("custom:") {
        about.split(':').next().unwrap_or(name).trim().to_string()
    } else {
        inst_title(name)
    }
}

/// The sounds that play a lane across the whole song, in the order they first come in.
/// The nth time (0 is the first) a part plays in the song, or its last when it plays fewer times.
pub(crate) fn copy_of<'a>(song: &'a SongView, id: &str, nth: usize) -> Option<&'a crate::builder::SecView> {
    let mut it = song.sections.iter().filter(|s| s.id == id);
    let mut last = None;
    for (k, s) in it.by_ref().enumerate() {
        if k == nth {
            return Some(s);
        }
        last = Some(s);
    }
    last
}

pub(crate) fn ordinal(n: usize) -> &'static str {
    match n {
        1 => "first",
        2 => "second",
        3 => "third",
        4 => "fourth",
        5 => "fifth",
        6 => "sixth",
        7 => "seventh",
        8 => "eighth",
        _ => "later",
    }
}

pub(crate) fn lane_sounds(song: &SongView, lane: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for sec in &song.sections {
        for (l, i) in &sec.parts {
            if l == lane && !v.contains(i) {
                v.push(i.clone());
            }
        }
    }
    v
}

/// A lane's name as the person thinks of it: the one sound that plays it everywhere ("tenor sax") when that is
/// not the lane's usual sound, else the lane's own name. The second value lists every sound, for a hint.
pub(crate) fn lane_label(song: Option<&SongView>, lane: &str) -> (Option<String>, String) {
    let Some(song) = song else { return (None, String::new()) };
    let sounds = lane_sounds(song, lane);
    let names: Vec<String> = sounds.iter().map(|i| inst_title(i)).collect();
    let hint = match names.len() {
        0 => String::new(),
        1 => format!("Played by: {} in every part.", names[0]),
        _ => format!("Played by: {} (different parts use different sounds).", names.join(", ")),
    };
    let one = (sounds.len() == 1 && sounds[0] != lane).then(|| names[0].clone());
    (one, hint)
}

pub(crate) fn inst_title(name: &str) -> String {
    if let Some(id) = name.strip_prefix("custom:") {
        let n = id.replace(['-', '_'], " ");
        let mut c = n.chars();
        return c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
    }
    match name {
        "keys" => "Electric piano".into(),
        "lead" => "Synth lead".into(),
        "sax" => "Tenor sax".into(),
        "alto-sax" => "Alto sax".into(),
        "synth-bass" => "Synth bass".into(),
        n => {
            let n = n.replace('-', " ");
            let mut c = n.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}


/// The twelve tonics, as the key menu spells them.
const TONICS: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
/// Minor keys as guitarists name them (C# minor, G# minor).
/// The key the person picked from the Key menu in this sitting: only then are parts in other keys offered a move.
const KEY_CHOSEN: &str = "song-key-chosen";
/// A part in another key, said on the Key button's hover when no move is offered.
const KEY_NOTE: &str = "song-key-note";
const MINOR_TONICS: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B"];

impl St {
    /// "Key: E minor" in the Song tab's header: the key the song is in, which every part is judged against. Until
    /// someone picks one it shows the key most ideas share, as a guess.
    pub(super) fn key_menu(&mut self, ui: &mut egui::Ui, song: &crate::builder::SongView) {
        let view = self.view.clone();
        // What most ideas are in, for the guess and to list first.
        let mut count: Vec<(u8, String, usize)> = Vec::new();
        if let Some(v) = view.as_ref() {
            for i in &v.ideas {
                let key = crate::builder::idea_key(&i.chords, &i.idea.take.key);
                if let Some(sig) = crate::builder::key_sig(&key) {
                    let tonic = song::theory::key_tonic(&key);
                    match count.iter_mut().find(|e| e.0 == sig && song::theory::key_tonic(&e.1) == tonic) {
                        Some(e) => e.2 += 1,
                        None => count.push((sig, key, 1)),
                    }
                }
            }
        }
        count.sort_by(|a, b| b.2.cmp(&a.2));
        let label = if song.key_set {
            format!("Key: {}  \u{23f7}", song.key)
        } else {
            match count.first() {
                Some(c) => format!("Key: {}  \u{23f7}", c.1),
                None => "Key  \u{23f7}".to_string(),
            }
        };
        let r = ui.menu_button(label, |ui| {
            ui.label(RichText::new("The key the song is in. Parts in other keys are named under the title, with a button that moves them.").weak().small());
            if !count.is_empty() {
                ui.label(RichText::new("Your ideas are in:").weak());
                for (_, k, n) in count.iter().take(4) {
                    let text = format!("{k}  ({n} {})", if *n == 1 { "idea" } else { "ideas" });
                    if ui.add(egui::Button::new(text).selected(song.key_set && crate::builder::key_sig(&song.key) == crate::builder::key_sig(k) && song.key == *k)).clicked() {
                        self.choose_key(ui.ctx(), k, song);
                        ui.close();
                    }
                }
                ui.separator();
            }
            ui.columns(2, |cols| {
                for (c, mode) in [(0usize, "major"), (1usize, "minor")] {
                    for t in if mode == "minor" { MINOR_TONICS } else { TONICS } {
                        let k = format!("{t} {mode}");
                        if cols[c].add(egui::Button::new(&k).selected(song.key_set && song.key == k)).clicked() {
                            self.choose_key(cols[c].ctx(), &k, song);
                            cols[c].close();
                        }
                    }
                }
            });
        });
        let base = if song.key_set {
            "The key the song is in."
        } else {
            "A guess: the key most of your ideas are in. Pick one if it sounds wrong."
        };
        let note = ui.ctx().data(|d| d.get_temp::<String>(egui::Id::new(KEY_NOTE)));
        r.response.on_hover_text(match note {
            Some(n) => format!("{base}\n{n}"),
            None => base.to_string(),
        });
    }

    fn choose_key(&mut self, ctx: &egui::Context, key: &str, song: &crate::builder::SongView) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(KEY_CHOSEN), key.to_string()));
        if song.key_set && song.key == key {
            return;
        }
        let say = format!("The song is in {key} now. Parts in another key are named under the title, with a button that moves them. Nothing was moved.");
        self.call_with("set_song", json!({ "key": key }), super::Pending { say: Some(say), undo: Some((format!("setting the key to {key}"), None)) });
    }
}

/// Every part's key in song order, read from its chords ((id, key, signature, chords)), the key the song is judged
/// against (the one the person chose, else the one most parts are in, a tie going to where the song starts), and
/// whether to judge at all (a key was chosen, or the parts are in more than one).
/// Recorded playing that now sits under chords in another key than the chords it was kept with.
pub(crate) struct Clash {
    pub id: String,
    pub take: String,
    pub lane: String,
    /// The key he played in.
    pub played_key: String,
    /// The chords he played (to go back to).
    pub played: String,
    /// The key the part's chords are in now.
    pub now_key: String,
}

/// Every part whose recorded playing (the take it was kept from) sits under chords in another key, whoever
/// changed them: an agent, a typed chord row, or an Undo that brought an old take back.
pub(crate) fn take_clashes(view: &View, song: &SongView) -> Vec<Clash> {
    let mut out = Vec::new();
    for iv in &view.ideas {
        let id = &iv.idea.section;
        let Some(sec) = song.sections.iter().find(|s| &s.id == id) else { continue };
        let t = &iv.idea.take;
        if t.chords.trim().is_empty() {
            continue;
        }
        let played = if t.single_line { crate::builder::bar_roots(&t.chords) } else { t.chords.clone() };
        let norm = |c: &str| c.split(|ch: char| ch.is_whitespace() || ch == '|').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
        if norm(&sec.chords) == norm(&played) || norm(&sec.chords) == norm(&t.chords) || sec.chords.trim().is_empty() {
            continue;
        }
        let played_key = crate::builder::idea_key(&t.chords, &t.key);
        if crate::builder::key_fit(&sec.chords, &played_key).is_none_or(|f| f.fits) {
            continue;
        }
        let Some(now_key) = song::theory::key_of_chords(&sec.chords) else { continue };
        if crate::builder::keys_close(&now_key, &played_key) {
            continue;
        }
        // The take it was kept from (the first one on the idea's own lane).
        let Some((lane, take, _)) = iv.takes.iter().find(|x| x.0 == iv.idea.lane).or(iv.takes.first()).cloned() else { continue };
        out.push(Clash { id: id.clone(), take, lane, played_key, played, now_key });
    }
    out
}

pub(crate) fn song_key_parts(view: &View, song: &SongView) -> (Vec<(String, String, u8, String)>, Option<(u8, String)>, bool) {
    let mut keyed: Vec<(String, String, u8, String)> = Vec::new();
    for id in &song.order {
        if keyed.iter().any(|k| &k.0 == id) {
            continue;
        }
        let heard = view.ideas.iter().find(|i| &i.idea.section == id).map(|i| i.idea.take.key.clone()).unwrap_or_default();
        let chords = song.sections.iter().find(|x| &x.id == id).map(|x| x.chords.clone()).unwrap_or_default();
        let key = crate::builder::idea_key(&chords, &heard);
        if let Some(sig) = crate::builder::key_sig(&key) {
            keyed.push((id.clone(), key, sig, chords));
        }
    }
    let mut kc: Vec<(u8, String, usize)> = Vec::new();
    for (_, k, sig, _) in &keyed {
        match kc.iter_mut().find(|e| e.0 == *sig) {
            Some(e) => e.2 += 1,
            None => kc.push((*sig, k.clone(), 1)),
        }
    }
    let guessed = kc.iter().fold(None::<&(u8, String, usize)>, |best, e| if best.is_none_or(|b| e.2 > b.2) { Some(e) } else { best }).map(|e| (e.0, e.1.clone()));
    let chosen = song.key_set.then(|| crate::builder::key_sig(&song.key).map(|s| (s, song.key.clone()))).flatten();
    let judge = kc.len() > 1 || chosen.is_some();
    (keyed, chosen.or(guessed), judge)
}

/// The song's own tracks that are silent now: muted, not soloed while others are, or sent to a muted group.
fn silenced_tracks(tracks: &[song::tracks::Track], buses: &[song::tracks::Bus]) -> Vec<String> {
    let any_solo = tracks.iter().any(|t| t.solo);
    let muted_bus = |b: &str| buses.iter().any(|x| x.name == b && x.mute);
    tracks.iter().filter(|t| t.mute || (any_solo && !t.solo) || muted_bus(&t.out)).map(|t| t.name.clone()).collect()
}

/// "bass is silent now. Put it in the file anyway?", for one or more parts.
fn export_question(out: &[String]) -> String {
    let list = match out.len() {
        0 => return "nothing is silenced".into(),
        1 => format!("{} is silent now", out[0]),
        _ => format!("{} and {} are silent now", out[..out.len() - 1].join(", "), out[out.len() - 1]),
    };
    format!("{list}. Put {} in the file anyway?", if out.len() == 1 { "it" } else { "them" })
}

/// A name for a new empty part that no part has yet: verse, chorus, bridge, solo, then part-2, part-3...
fn fresh_part_name(all: &[String]) -> String {
    ["verse", "chorus", "bridge", "solo"].into_iter().map(String::from).chain((2..1000).map(|k| format!("part-{k}"))).find(|n| !all.iter().any(|x| x == n)).unwrap_or_else(|| "part".into())
}

// ---- Recorded playing on the timeline: moved, trimmed, nudged and taken out like in any recorder ----

/// One piece of recorded playing on the Song rows: a take in a band row or an audio clip on a track.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Piece {
    Take { section: String, id: String },
    Clip { track: String, section: String, id: String },
}

impl Piece {
    /// Its key among the chosen things (rows, pieces).
    pub(super) fn key(&self) -> String {
        match self {
            Piece::Take { section, id } => format!("take:{section}/{id}"),
            Piece::Clip { track, section, id } => format!("clip:{track}/{section}/{id}"),
        }
    }
}

/// Where a piece sits in the song and which stretch of its recording it plays, all in song seconds except
/// `src_s` and `file_s` (seconds of the recording).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Span {
    pub piece: Piece,
    pub start: f64,
    pub end: f64,
    /// A loop: how long one turn is.
    pub turn: Option<f64>,
    pub src_s: f64,
    /// Song seconds for one second of the recording (a recording played faster than the part is stretched).
    pub k: f64,
    pub file_s: f64,
    pub sec_start: f64,
    pub sec_end: f64,
    pub beat_s: f64,
    pub bar_s: f64,
    /// Its end was set (not the recording's own end).
    pub cut_end: bool,
}

/// Which part of a piece is being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Grip {
    Body,
    Start,
    End,
}

impl Span {
    /// The earliest a piece may start: a take at its part's first beat, a clip one bar before (a pickup).
    fn min_start(&self) -> f64 {
        match self.piece {
            Piece::Take { .. } => self.sec_start,
            Piece::Clip { .. } => self.sec_start - self.bar_s,
        }
    }

    /// The edge the End grip holds: the end of the first turn for a loop.
    pub(super) fn end_edge(&self) -> f64 {
        self.turn.map(|t| self.start + t).unwrap_or(self.end).min(self.end.max(self.start + 0.01))
    }

    fn snap(&self, t: f64) -> f64 {
        self.sec_start + ((t - self.sec_start) / self.beat_s).round() * self.beat_s
    }

    /// The piece after dragging `grip` by `d` seconds; `snap` puts the dragged edge on the nearest beat.
    pub(super) fn dragged(&self, grip: Grip, d: f64, snap: bool) -> Span {
        let mut s = self.clone();
        let fix = |t: f64| if snap { self.snap(t) } else { t };
        let shortest = (self.beat_s / 4.0).min(self.end_edge() - self.start).max(0.01);
        match grip {
            Grip::Body => {
                let len = self.end - self.start;
                let mut start = fix(self.start + d).min(self.sec_end - shortest);
                if start < self.min_start() {
                    if self.turn.is_some() || matches!(self.piece, Piece::Clip { .. }) {
                        // A loop, or a clip, stops at the edge.
                        start = self.min_start();
                    } else {
                        // A take dragged before its part's first beat: the playing before it is hidden, the rest
                        // stays where the pointer put it.
                        let cut = (self.min_start() - start).min(len - shortest).max(0.0);
                        s.src_s = self.src_s + cut / self.k;
                        s.start = self.min_start();
                        s.end = (start + len).max(s.start + shortest);
                        return s;
                    }
                }
                s.start = start;
                s.end = start + len;
            }
            Grip::Start => {
                let earliest = self.min_start().max(self.start - self.src_s * self.k);
                let start = fix(self.start + d).clamp(earliest.min(self.start), self.end_edge() - shortest);
                s.src_s = (self.src_s + (start - self.start) / self.k).max(0.0);
                if let Some(t) = self.turn {
                    s.turn = Some(t - (start - self.start));
                    s.end = self.end;
                }
                s.start = start;
            }
            Grip::End => {
                let latest = (self.start + (self.file_s - self.src_s) * self.k).min(if self.turn.is_some() { f64::MAX } else { self.sec_end.max(self.end) });
                let edge = fix(self.end_edge() + d).clamp(self.start + shortest, latest.max(self.start + shortest));
                match self.turn {
                    Some(_) => s.turn = Some(edge - self.start),
                    None => {
                        s.end = edge;
                        s.cut_end = true;
                    }
                }
            }
        }
        s
    }
}

/// The bar and beat a time falls on, in words ("bar 3, beat 2").
fn bar_beat_words(sp: &Span, t: f64) -> String {
    let beats_in_bar = (sp.bar_s / sp.beat_s).round().max(1.0);
    let beats = ((t - sp.sec_start) / sp.beat_s * 100.0).round() / 100.0;
    let bar = (beats / beats_in_bar).floor();
    let beat = beats - bar * beats_in_bar + 1.0;
    if (beat - beat.round()).abs() < 0.01 {
        if beat.round() == 1.0 { format!("bar {}", bar + 1.0) } else { format!("bar {}, beat {}", bar + 1.0, beat.round()) }
    } else {
        format!("bar {}, just after beat {}", bar + 1.0, beat.floor())
    }
}

/// Where a cut at `t` really goes, or None when it is not inside the piece: on the nearest beat of the part when
/// `snap`; for a loop that plays more turns after it, at the start of a turn less than a bar away (as the `split`
/// tool does), so it keeps sounding the same.
pub(super) fn split_point(sp: &Span, t: f64, snap: bool) -> Option<f64> {
    let mut c = if snap { sp.sec_start + ((t - sp.sec_start) / sp.beat_s).round() * sp.beat_s } else { t };
    if let Some(turn) = sp.turn.filter(|x| *x > 0.01) {
        let d = c - sp.start;
        if sp.end - sp.start > ((d / turn).floor() + 1.0) * turn + 1e-6 {
            let last = ((sp.end - sp.start) / turn).ceil() - 1.0;
            let at = sp.start + (d / turn).round().clamp(1.0, last.max(1.0)) * turn;
            // A turn starts less than a bar away: cut there, so the rest stays one loop. Further away, the cut
            // stays and the rest of that turn becomes a piece of its own, with the loop going on after it.
            if (at - c).abs() < sp.bar_s - 1e-9 {
                c = at;
            }
        }
    }
    (c > sp.start + 0.02 && c < sp.end - 0.02).then_some(c)
}

/// The id the `split` tool gives the right-hand piece: "t3-2", or the next number free.
pub(super) fn next_piece_id(id: &str, taken: &[String]) -> String {
    (2..).map(|n| format!("{id}-{n}")).find(|x| !taken.iter().any(|t| t == x)).unwrap_or_else(|| format!("{id}-x"))
}

fn r4(x: f64) -> f64 {
    (x * 10000.0).round() / 10000.0
}

/// The span of a take as the song has it, from where the song plays it (`start`, `len` from the view).
pub(super) fn take_span(ti: &super::tracks::TakeInfo, start: f64, len: f64, file_s: f64, sec_end: f64) -> Span {
    let t = &ti.take;
    let k = t.played_bpm.map(|p| p / ti.tempo).filter(|k| *k > 0.0).unwrap_or(1.0);
    let sec_start = start - t.at_bar * ti.bar_s;
    let avail = ((file_s - t.src_start_s) * k).max(0.01);
    let turn = t.looped.then(|| t.loop_bars.filter(|b| *b > 0.0).map(|b| b * ti.bar_s).unwrap_or_else(|| (avail / ti.bar_s).round().max(1.0) * ti.bar_s));
    Span {
        piece: Piece::Take { section: ti.section.clone(), id: t.id.clone() },
        start,
        end: start + len,
        turn,
        src_s: t.src_start_s,
        k,
        file_s,
        sec_start,
        sec_end,
        beat_s: 60.0 / ti.tempo,
        bar_s: ti.bar_s,
        cut_end: t.len_bars.is_some(),
    }
}

/// What to call to put a take where `sp` says.
pub(super) fn take_args(sp: &Span) -> Value {
    let Piece::Take { section, id } = &sp.piece else { return Value::Null };
    let mut a = json!({ "section": section, "take": id, "at_bar": r4(((sp.start - sp.sec_start) / sp.bar_s).max(0.0)), "src_start_s": r4(sp.src_s.max(0.0)) });
    if let Some(t) = sp.turn {
        a["loop_bars"] = json!(r4(t / sp.bar_s));
    }
    if sp.cut_end && sp.turn.is_none() {
        a["len_bars"] = json!(r4((sp.end - sp.start) / sp.bar_s));
    }
    a
}

/// The span of an audio clip on a track, its part starting at `sec_start`.
pub(super) fn clip_span(track: &str, section: &str, c: &song::tracks::AudioClip, info: &super::tracks::SecInfo, sec_start: f64, file_s: f64) -> Span {
    let tick_s = 60.0 / info.tempo / song::TPQ as f64;
    let k = match c.played_bpm {
        Some(b) if b > 0.0 => b / info.tempo,
        _ => 1.0 / c.speed.map(|[a, b]| ((a + b) / 2.0).max(0.05) as f64).unwrap_or(1.0),
    };
    let start = sec_start + c.at as f64 * tick_s;
    let cut = c.len_s.unwrap_or((file_s - c.src_start_s).max(0.01)) * k;
    let bar_s = info.bar_ticks() as f64 * tick_s;
    let (turn, end) = match c.loop_bars {
        Some(b) => (Some(cut), start + b * bar_s),
        None => (None, start + cut),
    };
    Span {
        piece: Piece::Clip { track: track.into(), section: section.into(), id: c.id.clone() },
        start,
        end,
        turn,
        src_s: c.src_start_s,
        k,
        file_s,
        sec_start,
        sec_end: sec_start + info.ticks() as f64 * tick_s,
        beat_s: 60.0 / info.tempo,
        bar_s,
        cut_end: c.len_s.is_some(),
    }
}

/// The audio clip moved and trimmed as `sp` says.
pub(super) fn clip_moved(c: &song::tracks::AudioClip, sp: &Span, tempo: f64) -> song::tracks::AudioClip {
    let tick_s = 60.0 / tempo / song::TPQ as f64;
    let mut c = c.clone();
    c.at = ((sp.start - sp.sec_start) / tick_s).round() as i64;
    c.src_start_s = r4(sp.src_s.max(0.0));
    match sp.turn {
        Some(t) => c.len_s = Some(r4(t / sp.k)),
        None if sp.cut_end => c.len_s = Some(r4((sp.end - sp.start) / sp.k)),
        None => c.len_s = None,
    }
    c
}

const PIECE_DRAG: &str = "song-piece-drag";
const PIECE_CUT: &str = "piece-cut";

/// A drag going on: the piece, its grip, and where the pointer was when it began.
#[derive(Clone)]
struct PieceDrag {
    key: String,
    grip: Grip,
    from_x: f32,
}

impl St {
    /// Draws the pieces of recorded playing in one row and lets them be chosen, moved and trimmed. Returns true
    /// when the pointer is on one (so the row under it does not act too).
    pub(super) fn pieces(&mut self, ui: &mut Ui, lanes: egui::Rect, y: (f32, f32), g: &super::tracks::Geom, spans: &[Span], waves: &[Option<Arc<super::tracks::Wave>>], colour: Color32, quiet: bool, label: &str) -> bool {
        let ctx = ui.ctx().clone();
        let x_of = |s: f64| lanes.left() + ((s - g.left_s) as f32) * g.pps;
        let lp = ui.painter_at(lanes);
        let drag = ctx.data(|d| d.get_temp::<PieceDrag>(egui::Id::new(PIECE_DRAG)));
        let snap = !ctx.input(|i| i.modifiers.alt);
        let mut took = false;
        for (n, sp0) in spans.iter().enumerate() {
            let key = sp0.piece.key();
            let r0 = egui::Rect::from_min_max(egui::pos2(x_of(sp0.start), y.0), egui::pos2(x_of(sp0.end).max(x_of(sp0.start) + 4.0), y.1));
            if r0.right() < lanes.left() - 8.0 || r0.left() > lanes.right() + 8.0 {
                continue;
            }
            // While it is dragged, it is drawn where it will go.
            let live = drag.as_ref().filter(|d| d.key == key).and_then(|d| ctx.pointer_latest_pos().map(|p| sp0.dragged(d.grip, ((p.x - d.from_x) / g.pps.max(1e-3)) as f64, snap)));
            let sp = live.clone().unwrap_or_else(|| sp0.clone());
            let r = egui::Rect::from_min_max(egui::pos2(x_of(sp.start), y.0), egui::pos2(x_of(sp.end).max(x_of(sp.start) + 4.0), y.1));
            if live.is_some() {
                lp.rect_stroke(r0, 2.0, Stroke::new(1.0, dim(colour, 0.35)), egui::StrokeKind::Inside);
            }
            let chosen = row_selected(&ctx, &key);
            lp.rect_filled(r, 2.0, dim(colour, if quiet { 0.12 } else { 0.28 }));
            // Its waveform, from the recording itself: where the playing starts can be seen.
            if let Some(w) = waves.get(n).cloned().flatten() {
                let mid = r.center().y;
                let half = (r.height() / 2.0 - 3.0).max(2.0);
                let (xa, xb) = (r.left().max(lanes.left()), r.right().min(lanes.right()));
                let mut x = xa;
                while x < xb {
                    let t = sp.start + ((x - r.left()) / g.pps.max(1e-3)) as f64;
                    let into = t - sp.start;
                    let into = sp.turn.filter(|t| *t > 0.0).map(|turn| into.rem_euclid(turn)).unwrap_or(into);
                    let f = sp.src_s + into / sp.k;
                    let h = w.peak(f, f + 1.0 / (g.pps.max(1e-3) as f64 * sp.k)).sqrt() * half;
                    if h > 0.5 {
                        lp.line_segment([egui::pos2(x, mid - h), egui::pos2(x, mid + h)], Stroke::new(1.0, dim(colour, if quiet { 0.35 } else { 0.8 })));
                    }
                    x += 1.0;
                }
            }
            // A loop: a line where each turn ends, the first one stronger (its edge is the one to drag).
            if let Some(turn) = sp.turn.filter(|t| *t > 0.05) {
                let mut t = sp.start + turn;
                let mut first = true;
                while t < sp.end - 0.01 {
                    let x = x_of(t);
                    lp.line_segment([egui::pos2(x, r.top() + 1.0), egui::pos2(x, r.bottom() - 1.0)], Stroke::new(if first { 1.5 } else { 1.0 }, dim(colour, if first { 0.9 } else { 0.4 })));
                    first = false;
                    t += turn;
                }
            }
            lp.rect_stroke(r, 2.0, if chosen || live.is_some() { Stroke::new(1.5, Color32::WHITE) } else { Stroke::new(1.0, dim(colour, 0.5)) }, egui::StrokeKind::Inside);
            let name = if label == "voice" { "your singing" } else { "your playing" };
            lp.with_clip_rect(r.intersect(lanes)).text(r.left_top() + vec2(3.0, 0.0), egui::Align2::LEFT_TOP, name, egui::FontId::proportional(9.0), colour);
            if let Some(l) = &live {
                lp.text(egui::pos2(r.left(), y.0 - 1.0), egui::Align2::LEFT_BOTTOM, bar_beat_words(l, l.start), egui::FontId::proportional(10.0), Color32::WHITE);
            }

            // The pointer: the edges trim, the body moves.
            let resp = ui.interact(r0.intersect(lanes.expand2(vec2(6.0, 0.0))), ui.id().with(("piece", &key)), egui::Sense::click_and_drag());
            let end_x = x_of(sp0.end_edge());
            let grip_at = |x: f32| {
                let edge = 6.0f32.min(r0.width() / 4.0);
                if (x - r0.left()).abs() <= edge {
                    Grip::Start
                } else if (x - end_x).abs() <= edge {
                    Grip::End
                } else {
                    Grip::Body
                }
            };
            if let Some(p) = resp.hover_pos() {
                took = true;
                ctx.set_cursor_icon(match grip_at(p.x) {
                    Grip::Body => egui::CursorIcon::Grab,
                    _ => egui::CursorIcon::ResizeHorizontal,
                });
                if drag.is_none() {
                    resp.clone().on_hover_text(format!("{}. Drag it to move it (it snaps to the beats; hold Option to place it freely). Drag its left or right edge to trim it. Click it, then: arrow keys move it by a beat, Cmd+E cuts it in two at the playhead, Delete takes it out. Right-click to cut it where you clicked. Double-click for more.", cap_first(name)));
                }
            }
            if resp.drag_started() {
                // Where the button went down picks the edge or the body, not where the drag was first noticed.
                if let Some(p) = ctx.input(|i| i.pointer.press_origin()).or_else(|| resp.interact_pointer_pos()) {
                    select_row(&ctx, &key);
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new(PIECE_DRAG), PieceDrag { key: key.clone(), grip: grip_at(p.x), from_x: p.x }));
                }
            }
            if resp.drag_stopped() {
                ctx.data_mut(|d| d.remove::<PieceDrag>(egui::Id::new(PIECE_DRAG)));
                if let (Some(to), Some(d)) = (live.clone(), drag.as_ref()) {
                    self.put_piece(sp0, &to, d.grip, label);
                }
            }
            if resp.clicked() {
                select_row(&ctx, &key);
                if super::tracks::second_click(ui, &resp, &key) {
                    match &sp0.piece {
                        Piece::Take { section, id } => self.take_open(&ctx, section, id),
                        Piece::Clip { track, section, .. } => self.open_editor(track, section),
                    }
                }
            }
            if chosen {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new(("piece-span", key.clone())), sp0.clone()));
            }
            // Right-click: cut it where the pointer was (on the beat; Option for exactly there), or take it out.
            if resp.secondary_clicked() {
                select_row(&ctx, &key);
                if let Some(p) = resp.interact_pointer_pos() {
                    let t = g.left_s + ((p.x - lanes.left()) / g.pps.max(1e-3)) as f64;
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new(PIECE_CUT), (key.clone(), t, snap)));
                }
            }
            egui::Popup::context_menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                let at = ctx.data(|d| d.get_temp::<(String, f64, bool)>(egui::Id::new(PIECE_CUT))).filter(|c| c.0 == key);
                if let Some((_, t, snapped)) = at {
                    let cut = split_point(sp0, t, snapped);
                    let words = cut.map(|c| bar_beat_words(sp0, c)).unwrap_or_default();
                    if ui.add_enabled(cut.is_some(), egui::Button::new(if cut.is_some() { format!("Split here ({words})") } else { "Split here".to_string() })).on_hover_text("Cuts it in two; it sounds the same. Then move, trim or delete either piece. Cmd+E does it at the playhead.").clicked() {
                        self.split_piece(&ctx, sp0, t, snapped, label);
                        ui.close();
                    }
                }
                if ui.button("Take it out").on_hover_text("Delete does it too. Undo brings it back.").clicked() {
                    self.remove_piece(&ctx, sp0);
                    ui.close();
                }
            });
        }
        took
    }

    /// Puts a piece where a drag (or an arrow key) left it: one call, one Undo.
    pub(super) fn put_piece(&mut self, from: &Span, to: &Span, grip: Grip, label: &str) {
        if (from.start - to.start).abs() < 1e-4 && (from.end - to.end).abs() < 1e-4 && from.turn == to.turn && (from.src_s - to.src_s).abs() < 1e-5 {
            return;
        }
        let what = if label == "voice" { "singing" } else { "playing" };
        let say = match grip {
            Grip::Body if to.src_s > from.src_s + 1e-4 => format!("Your {what} now starts at {}, with its first {:.1} seconds hidden. Undo puts it back.", bar_beat_words(to, to.start), to.src_s - from.src_s),
            Grip::Body => format!("Moved your {what} to {}. Undo puts it back.", bar_beat_words(to, to.start)),
            Grip::Start => format!("Trimmed the start of your {what}: it now comes in at {}. Undo puts it back.", bar_beat_words(to, to.start)),
            Grip::End if to.turn.is_some() => format!("Your {what} now loops every {}. Undo puts it back.", loop_words(to)),
            Grip::End => format!("Trimmed the end of your {what}: it stops at {}. Undo puts it back.", bar_beat_words(to, to.end)),
        };
        let part = match &to.piece {
            Piece::Take { section, .. } | Piece::Clip { section, .. } => self.part_name(section),
        };
        let undo = match grip {
            Grip::Body => format!("moving your {what} in {part}"),
            Grip::Start => format!("trimming the start of your {what} in {part}"),
            Grip::End => format!("trimming the end of your {what} in {part}"),
        };
        let pending = super::Pending { say: Some(say), undo: Some((undo, None)) };
        match &to.piece {
            Piece::Take { .. } => self.call_with("set_take", take_args(to), pending),
            Piece::Clip { track, section, id } => {
                let tv = self.view.as_ref().and_then(|v| v.tracks.clone());
                let Some(tv) = tv else { return };
                let Some(c) = tv.track(track).and_then(|t| t.parts.get(section)).and_then(|cs| cs.iter().find_map(|c| if let Clip::Audio(a) = c { (a.id == *id).then_some(a) } else { None })) else { return };
                let tempo = tv.secs.get(section).map(|s| s.tempo).unwrap_or(120.0);
                let moved = clip_moved(c, to, tempo);
                let mut audio = serde_json::to_value(&moved).unwrap_or(Value::Null);
                if let Some(o) = audio.as_object_mut() {
                    o.remove("id");
                    o.remove("kind");
                }
                self.call_with("set_clip", json!({ "track": track, "section": section, "clip": id, "audio": audio }), pending);
            }
        }
    }

    /// Takes a piece of recorded playing out: one Undo.
    fn remove_piece(&mut self, ctx: &egui::Context, sp: &Span) {
        ctx.data_mut(|d| d.remove::<String>(egui::Id::new(ROW_SEL)));
        match &sp.piece {
            Piece::Take { section, id } => {
                let part = self.part_name(section);
                self.call_with("remove_from_song", json!({ "section": section, "take": id }), super::Pending { say: Some(format!("Took that playing out of {part}. Undo brings it back.")), undo: Some((format!("taking your playing out of {part}"), None)) });
            }
            Piece::Clip { track, section, id } => {
                let part = self.part_name(section);
                self.call_with("remove_clip", json!({ "track": track, "section": section, "clip": id }), super::Pending { say: Some(format!("Took that recording out of {part}. Undo brings it back.")), undo: Some((format!("taking the recording out of {part}"), None)) });
            }
        }
    }

    /// Cuts a piece in two at `t` (song seconds; on the beat when `snap`), and chooses the right-hand piece, so
    /// Delete removes the end and a drag moves the rest. One call (`split`), one Undo; it sounds the same after.
    pub(super) fn split_piece(&mut self, ctx: &egui::Context, sp: &Span, t: f64, snap: bool, label: &str) {
        let Some(cut) = split_point(sp, t, snap) else { return };
        let at = r4((cut - sp.sec_start) / sp.bar_s);
        let what = if label == "voice" { "singing" } else { "playing" };
        let (section, args, right) = match &sp.piece {
            Piece::Take { section, id } => {
                let ids: Vec<String> = self.view.as_ref().and_then(|v| v.tracks.clone()).map(|tv| tv.takes.iter().filter(|x| &x.section == section).map(|x| x.take.id.clone()).collect()).unwrap_or_default();
                let right = Piece::Take { section: section.clone(), id: next_piece_id(id, &ids) };
                (section, json!({ "section": section, "take": id, "at": at }), right)
            }
            Piece::Clip { track, section, id } => {
                let ids: Vec<String> = self.view.as_ref().and_then(|v| v.tracks.clone()).and_then(|tv| tv.track(track).and_then(|t| t.parts.get(section)).map(|cs| cs.iter().map(|c| c.id().to_string()).collect())).unwrap_or_default();
                let right = Piece::Clip { track: track.clone(), section: section.clone(), id: next_piece_id(id, &ids) };
                (section, json!({ "track": track, "section": section, "clip": id, "at": at }), right)
            }
        };
        let part = self.part_name(section);
        let place = bar_beat_words(sp, cut);
        let plain = Span { turn: None, ..sp.clone() };
        let rest = sp.turn.is_some_and(|turn| sp.end - sp.start > ((cut - sp.start) / turn).floor() * turn + turn + 1e-6);
        let moved = if split_point(&plain, t, snap).is_none_or(|c| (c - cut).abs() > 1e-6) {
            " where the loop starts again, to keep it sounding the same"
        } else if rest {
            " (the loop goes on as a third piece from where it starts again)"
        } else {
            ""
        };
        let say = format!("Cut your {what} in {part} in two at {place}{moved}. The right-hand piece is chosen: Delete takes it out, a drag moves it. Undo joins them again.");
        let pending = super::Pending { say: Some(say), undo: Some((format!("splitting your {what} in {part} at {place}"), None)) };
        self.call_with("split", args, pending);
        select_row(ctx, &right.key());
    }

    /// Delete and the arrow keys on a chosen piece of recorded playing.
    fn piece_keys(&mut self, ctx: &egui::Context, sel: &str) -> bool {
        let Some(sp) = ctx.data(|d| d.get_temp::<Span>(egui::Id::new(("piece-span", sel.to_string())))) else { return false };
        let (del, left, right) = ctx.input(|i| (i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace), i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight)));
        if del {
            self.remove_piece(ctx, &sp);
            return true;
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::E)) {
            let rate = self.view.as_ref().map(|v| v.rate as f64).unwrap_or(48000.0).max(1.0);
            let t = self.remote.shared.pos.load(std::sync::atomic::Ordering::Relaxed) as f64 / rate;
            let snap = !ctx.input(|i| i.modifiers.alt);
            if split_point(&sp, t, snap).is_some() {
                self.split_piece(ctx, &sp, t, snap, "");
            } else {
                let what = if sp.turn.is_some() { "this loop" } else { "this playing" };
                self.say(&format!("The playhead is not inside {what}: click where to cut it on the ruler, then Cmd+E. Or right-click it where you want the cut."), false);
            }
            return true;
        }
        if left || right {
            let to = sp.dragged(Grip::Body, if left { -sp.beat_s } else { sp.beat_s }, false);
            self.put_piece(&sp, &to, Grip::Body, "");
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take_at(at: f64, src: f64, looped: bool) -> Span {
        // 120 bpm, 4/4: a beat is 0.5 s, a bar 2 s; the part is 8 bars from 10 s; the recording is 12 s.
        let start = 10.0 + at;
        Span {
            piece: Piece::Take { section: "b".into(), id: "t3".into() },
            start,
            end: if looped { 26.0 } else { start + 12.0 - src },
            turn: looped.then_some(4.0),
            src_s: src,
            k: 1.0,
            file_s: 12.0,
            sec_start: 10.0,
            sec_end: 26.0,
            beat_s: 0.5,
            bar_s: 2.0,
            cut_end: false,
        }
    }

    #[test]
    fn a_take_moves_on_the_beats_and_hides_what_goes_before_its_part() {
        let t = take_at(1.0, 0.0, false);
        let m = t.dragged(Grip::Body, 0.62, true);
        assert_eq!((m.start, m.src_s), (11.5, 0.0));
        assert_eq!(take_args(&m)["at_bar"], json!(0.75));
        // Free with Option.
        assert!((t.dragged(Grip::Body, 0.62, false).start - 11.62).abs() < 1e-9);
        // Dragged 1.5 s before the part: it starts on the first beat with its first 0.5 s hidden.
        let m = t.dragged(Grip::Body, -1.5, true);
        assert_eq!((m.start, m.src_s, m.end), (10.0, 0.5, 21.5));
        assert_eq!(take_args(&m)["src_start_s"], json!(0.5));
    }

    #[test]
    fn a_cut_lands_on_the_beat_inside_the_piece_and_on_a_turn_in_a_loop() {
        let t = take_at(0.0, 0.0, false); // 10 s .. 22 s
        assert_eq!(split_point(&t, 14.3, true), Some(14.5));
        assert_eq!(split_point(&t, 14.3, false), Some(14.3));
        assert_eq!(split_point(&t, 23.0, true), None, "past its end");
        assert_eq!(split_point(&t, 10.1, true), None, "on its very start");
        // A loop of 4 s turns from 10 s to 26 s: inside the last turn the cut stays, before it moves to a turn.
        let l = take_at(0.0, 0.0, true);
        assert_eq!(split_point(&l, 23.0, true), Some(23.0));
        assert_eq!(split_point(&l, 15.3, true), Some(14.0));
        // A turn start more than a bar away: the cut stays (the tool makes a third piece for the loop's rest).
        assert_eq!(split_point(&l, 16.0, true), Some(16.0));
        assert_eq!(next_piece_id("t3", &["t3".into(), "t3-2".into()]), "t3-3");
    }

    #[test]
    fn trimming_the_start_keeps_the_playing_where_it_was() {
        // Silence before the first strum: trim 1.4 s off the start, then move it to bar 1.
        let t = take_at(0.0, 0.0, false);
        let m = t.dragged(Grip::Start, 1.4, true);
        assert_eq!((m.start, m.src_s, m.end), (11.5, 1.5, t.end));
        let m = m.dragged(Grip::Body, -1.5, true);
        assert_eq!((m.start, m.src_s), (10.0, 1.5));
        // The start cannot be pulled before the recording begins.
        assert_eq!(take_at(1.0, 0.0, false).dragged(Grip::Start, -3.0, true).start, 11.0);
        // The end: trimmed, it is written as a length in bars.
        let e = t.dragged(Grip::End, -4.2, true);
        assert_eq!(e.end, 18.0);
        assert_eq!(take_args(&e)["len_bars"], json!(4.0));
    }

    #[test]
    fn a_loop_turn_is_said_in_bars_and_beats() {
        let mut t = take_at(0.0, 0.0, true);
        assert_eq!(loop_words(&t), "2 bars");
        t.turn = Some(3.5);
        assert_eq!(loop_words(&t), "1 bar and 3 beats");
        t.turn = Some(1.5);
        assert_eq!(loop_words(&t), "3 beats");
    }

    #[test]
    fn a_loop_trims_its_turn() {
        let t = take_at(0.0, 0.0, true);
        assert_eq!(t.end_edge(), 14.0);
        let e = t.dragged(Grip::End, -1.0, true);
        assert_eq!((e.turn, e.end), (Some(3.0), 26.0));
        assert_eq!(take_args(&e)["loop_bars"], json!(1.5));
        let s = t.dragged(Grip::Start, 0.5, true);
        assert_eq!((s.start, s.src_s, s.turn), (10.5, 0.5, Some(3.5)));
        // A loop stops at its part's first beat.
        assert_eq!(take_at(1.0, 0.0, true).dragged(Grip::Body, -5.0, true).start, 10.0);
    }

    #[test]
    fn an_audio_clip_moves_and_trims_in_ticks_and_recording_seconds() {
        let info = crate::ui::tracks::SecInfo { bars: 8, bar_q: 4.0, tempo: 120.0 };
        let c = song::tracks::AudioClip { id: "c".into(), file: "x.wav".into(), at: 0, played_bpm: Some(60.0), ..Default::default() };
        // Played at 60, the part is at 120: the 12 s recording takes 6 s.
        let sp = clip_span("tr", "b", &c, &info, 10.0, 12.0);
        assert_eq!((sp.start, sp.end, sp.k), (10.0, 16.0, 0.5));
        let m = sp.dragged(Grip::Start, 1.0, true).dragged(Grip::Body, -1.0, true);
        let out = clip_moved(&c, &m, 120.0);
        assert_eq!((out.at, out.src_start_s, out.len_s), (0, 2.0, None));
        let e = sp.dragged(Grip::End, -2.0, true);
        assert_eq!(clip_moved(&c, &e, 120.0).len_s, Some(8.0));
        // A clip may start a bar early (a pickup) but no earlier.
        assert_eq!(sp.dragged(Grip::Body, -9.0, true).start, 8.0);
    }

    #[test]
    fn muted_and_unsoloed_tracks_are_left_out() {
        let t = |n: &str| -> song::tracks::Track { serde_json::from_value(serde_json::json!({"id": n, "name": n})).unwrap() };
        let mut tracks = vec![t("a"), t("b"), t("c")];
        assert!(silenced_tracks(&tracks, &[]).is_empty());
        tracks[0].mute = true;
        assert_eq!(silenced_tracks(&tracks, &[]), v(&["a"]));
        tracks[0].mute = false;
        tracks[1].solo = true;
        assert_eq!(silenced_tracks(&tracks, &[]), v(&["a", "c"]));
        tracks[1].solo = false;
        tracks[2].out = "fx".into();
        let bus: song::tracks::Bus = serde_json::from_value(serde_json::json!({"name": "fx", "mute": true})).unwrap();
        assert_eq!(silenced_tracks(&tracks, &[bus]), v(&["c"]));
    }

    fn v(x: &[&str]) -> Vec<String> {
        x.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn narrow_tabs_get_short_names() {
        assert_eq!(short_names("Chorus 2"), v(&["Chorus 2", "Cho 2", "Ch 2", "C2"]));
        assert_eq!(short_names("Intro"), v(&["Intro", "Int", "In", "I"]));
        assert_eq!(short_names("Idea A"), v(&["Idea A", "Ide", "Id", "I"]));
        assert_eq!(short_names("Up"), v(&["Up", "U"]));
    }

    #[test]
    fn undo_after_reopening_says_what_it_takes_back() {
        use song::tracks::{Clip, NoteClip, Track};
        let mut then = song::Song::default();
        then.order = v(&["verse-1"]);
        let mut now = then.clone();
        let mut t = Track { id: "t1".into(), name: "Drums".into(), role: "drums".into(), ..Default::default() };
        t.parts.insert("verse-1".into(), vec![Clip::Notes(NoteClip { id: "drums-verse-1".into(), notes: vec![], sound: String::new(), gain_db: 0.0 })]);
        now.tracks.push(t);
        assert_eq!(undo_words(&then, &now), "Drums became a band row again (from before you opened it)");
        let mut renamed = then.clone();
        renamed.lane_names.insert("bass".into(), "Low end".into());
        assert_eq!(undo_words(&then, &renamed), "Low end is called Bass again (from before you opened it)");
        let mut noted = then.clone();
        noted.note = "Set the song's order".into();
        assert_eq!(undo_words(&then, &noted), "Set the song's order (from before you opened it)");
        noted.note = "Drums for 'drumsin' set".into();
        assert_eq!(undo_words(&then, &noted), "the last change to the song (from before you opened it)");
    }

    #[test]
    fn new_parts_get_free_names() {
        assert_eq!(fresh_part_name(&[]), "verse");
        assert_eq!(fresh_part_name(&v(&["verse", "chorus"])), "bridge");
        assert_eq!(fresh_part_name(&v(&["verse", "chorus", "bridge", "solo", "part-2"])), "part-3");
    }

    #[test]
    fn export_question_names_the_silenced_parts() {
        assert_eq!(export_question(&v(&["bass"])), "bass is silent now. Put it in the file anyway?");
        assert_eq!(export_question(&v(&["bass", "drums", "keys"])), "bass, drums and keys are silent now. Put them in the file anyway?");
    }

    #[test]
    fn row_height_has_a_default_and_limits() {
        let t = |row_h| Timeline { px_per_s: 0.0, left_s: 0.0, row_h }.row_h();
        assert_eq!(t(0.0), ROW_DEFAULT);
        assert_eq!(t(5.0), ROW_MIN);
        assert_eq!(t(500.0), ROW_MAX);
        assert_eq!(t(50.0), 50.0);
    }

    #[test]
    fn moving_and_taking_out_a_part() {
        let o = v(&["intro", "verse", "chorus"]);
        let label = |x: &str| x.to_string();
        let (later, ..) = arrange(&o, 1, Arrange::Later, "verse", &label).unwrap();
        assert_eq!(later, v(&["intro", "chorus", "verse"]));
        let (out, ..) = arrange(&o, 1, Arrange::Out, "verse", &label).unwrap();
        assert_eq!(out, v(&["intro", "chorus"]));
        let (rep, ..) = arrange(&o, 2, Arrange::Repeat, "chorus", &label).unwrap();
        assert_eq!(rep, v(&["intro", "verse", "chorus", "chorus"]));
    }
}
