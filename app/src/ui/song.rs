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
        let label = if target.is_empty() { "hearing everything again".to_string() } else { format!("the solo on the {}", crate::widgets::target_title(target).to_lowercase()) };
        let t = target.to_string();
        self.mix_change(label, move |me| me.set_solo_now(&t));
    }

    fn set_solo_now(&mut self, target: &str) {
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
        if let (Some((_, m)), Some((id, k))) = (&main_key, odd_key.first()) {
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
                        self.choose_key(&k, song);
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
            let key_text = match (main_key, heard) {
                (Some((_, k)), Some(h)) if song.key_set && crate::builder::key_sig(&k) != crate::builder::key_sig(&h) => format!("in {h} (you picked {k}) · "),
                (Some((_, k)), _) => format!("in {k} · "),
                _ => String::new(),
            };
            ui.label(RichText::new(format!("{key_text}{}:{:02} · {}", total / 60, total % 60, parts_text(&song))).weak());
            // How it starts and ends, in two clicks.
            let busy = self.busy();
            // An intro is made from the first real part, an outro from the last (not from each other).
            let body = |x: &&String| !matches!(x.as_str(), "intro" | "outro");
            let first = song.order.iter().find(body).cloned();
            let last = song.order.iter().rev().find(body).cloned();
            // (name, source, place, label, thin, chords)
            let mut add: Option<(String, String, usize, String, bool, Option<String>)> = None;
            let main_key = song_key_parts(&view, &song).1.map(|m| m.1);
            let home = main_key.as_deref().map(jam::key_chord);
            // The chord that leads home: the fifth above it, as a seventh in a minor key (B7 → Em, D → G).
            let lead_in = main_key.as_deref().and_then(song::theory::key_tonic).map(|(pc, minor)| {
                let sig = (pc + if minor { 3 } else { 0 }) % 12;
                format!("{}{}", song::theory::note_name((pc + 7) % 12, song::theory::sig_flats(sig)), if minor { "7" } else { "" })
            });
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
                ui.menu_button("Add an intro or outro  \u{23f7}", |ui| {
                    let mut items: Vec<(&str, Option<String>, usize, String, bool, Option<String>, &str)> = vec![];
                    if let Some(src) = first.clone() {
                        let l = section_label(&view, &src);
                        items.push(("intro", Some(src.clone()), 1, format!("An intro: 4 bars of {l}, drums and bass only"), true, None, "A quiet start: the first 4 bars of that part with only its drums and bass. Open it to change it; Undo takes it away."));
                        items.push(("intro", Some(src), 1, format!("An intro: 4 bars of {l}, the whole band"), false, None, "A copy of that part's first 4 bars, band and your playing. Open it to change it; Undo takes it away."));
                    }
                    if let Some(src) = last.clone() {
                        let l = section_label(&view, &src);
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
                            (Some(_), Some(v)) => format!("An outro: {bars} bars of {l}, then two bars of {v} leading home to {key_words}"),
                            (Some(_), _) => format!("An outro: {bars} bars of {l}, ending in {key_words}"),
                            _ => format!("An outro: {bars} bars of {l}"),
                        };
                        items.push(("outro", Some(src), song.order.len() + 1, text, false, ending, "The end of the song: the band and your playing go through that part once more, then two more bars lead home to the song's key. Open it to change it; Undo takes it away."));
                    }
                    for (name, src, at, text, thin, chords, hint) in items {
                        let Some(src) = src else { continue };
                        let taken = song.all.iter().any(|x| x == name);
                        let r = ui.add_enabled(!taken, egui::Button::new(text));
                        let r = if taken { r.on_disabled_hover_text(format!("There is already a part called {}.", cap_first(name))) } else { r.on_hover_text(hint) };
                        if r.clicked() {
                            let srcl = section_label(&view, &src);
                            add = Some((name.to_string(), src, at, srcl, thin, chords));
                            ui.close();
                        }
                    }
                });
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
                self.versions_menu(ui, &view, song.rev);
            });
            if let Some((name, src, at, srcl, thin, chords)) = add {
                let bars = chords.as_ref().map(|c| c.split('|').count() as u32).unwrap_or_else(|| song.sections.iter().find(|x| x.id == src).map(|x| x.bars).unwrap_or(4).min(4));
                let how = if thin { ", drums and bass only" } else { "" };
                let end_key = song_key_parts(&view, &song).1.map(|m| m.1).unwrap_or_default();
                let tail: Vec<String> = chords.as_ref().map(|c| c.split('|').map(|x| x.trim().to_string()).collect()).unwrap_or_default();
                let ends = match tail.as_slice() {
                    [.., v, h] if bars >= 3 => format!(", then {v} and {h} bring it home to {end_key}"),
                    [.., h] => format!(", ending on {h} ({end_key})"),
                    _ => String::new(),
                };
                let shown = if name == "outro" && lead_in.is_some() && bars >= 3 && tail.len() >= 2 { bars - 2 } else { bars };
                let say = format!("Added an {name}: {shown} bars of {srcl}{how}{ends}, {}. Click its name to hear it; open it to change it.", if name == "intro" { "before everything" } else { "after everything" });
                let mut args = json!({ "section": name, "copy_from": src, "bars": bars, "at": at, "thin": thin });
                if let Some(c) = chords {
                    args["chords"] = json!(c);
                    if name == "outro" && lead_in.is_some() && bars >= 3 {
                        args["takes_bars"] = json!(bars - 2);
                    }
                }
                self.call_with("set_section", args, super::Pending { say: Some(say), undo: Some((format!("adding the {name}"), None)) });
            }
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
                let hint = "Pinch to zoom, swipe to scroll. Double-click a part's name to open it, drag it to move it, right-click it for more.";
                ui.add(egui::Label::new(RichText::new(hint).weak().small()).truncate()).on_hover_text(hint);
            });
        });
        // A part that does not match the rest (tempo or key): said once, with a one-click fix for the tempo.
        self.mismatch_line(ui, &view, &song);
        // The looping part's arranging moves in plain sight (they are also on its right-click menu).
        // The row always takes the same room, so the part names never jump down under the pointer.
        let looping = view.section.clone().filter(|id| song.order.contains(id));
        let mut order: Option<(Vec<String>, String, String, Option<usize>)> = None;
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_height(22.0);
            let Some(id) = looping.clone() else {
                ui.label(RichText::new("Click a part's name to loop it: Repeat, Move and Take out then show here.").weak().small());
                return;
            };
            let name = section_label(&view, &id);
            let i = song.order.iter().enumerate().filter(|(_, x)| **x == id).map(|(i, _)| i).nth(self.sel_copy).or_else(|| song.order.iter().position(|x| *x == id)).unwrap_or(0);
            let label = |x: &str| section_label(&view, x);
            let can = |how: Arrange| arrange(&song.order, i, how, &name, &label);
            ui.label(RichText::new(format!("{}:", cap_first(&name))).color(crate::widgets::BRAND));
            let busy = self.busy();
            if ui.add_enabled(!busy, egui::Button::new("Repeat it").small()).on_hover_text("Plays this part once more, right after itself.").clicked() {
                order = can(Arrange::Repeat);
            }
            let earlier = can(Arrange::Earlier);
            if ui.add_enabled(!busy && earlier.is_some(), egui::Button::new("Move earlier").small()).clicked() {
                order = earlier;
            }
            let later = can(Arrange::Later);
            if ui.add_enabled(!busy && later.is_some(), egui::Button::new("Move later").small()).clicked() {
                order = later;
            }
            let out = can(Arrange::Out);
            if ui.add_enabled(!busy && out.is_some(), egui::Button::new("Take out of the song").small()).on_hover_text("The part itself stays (in Jam); it just is not played here.").clicked() {
                order = out;
            }
            if ui.add(egui::Button::new("Open it").small()).on_hover_text("Its own panel below: its notes, chords, sounds and takes.").clicked() {
                self.open_section(&id);
            }
            let mut rename: Option<String> = None;
            ui.add_enabled_ui(!busy, |ui| {
                ui.menu_button(RichText::new("Name it  \u{23f7}").small(), |ui| {
                    ui.label(RichText::new("Call it:").weak());
                    for n in ["intro", "verse", "chorus", "bridge", "solo", "outro"] {
                        if id == n {
                            ui.add_enabled(false, egui::Button::new(format!("{} (its name now)", crate::builder::part_title(n))));
                            continue;
                        }
                        let taken = song.all.iter().any(|x| x == n);
                        // An intro opens the song and an outro ends it: offer them only there, and only once.
                        let first = song.order.first() == Some(&id);
                        let last = song.order.last() == Some(&id);
                        if (n == "intro" && (taken || !first)) || (n == "outro" && (taken || !last)) {
                            continue;
                        }
                        let pick = if taken { (2..10).map(|k| format!("{n}-{k}")).find(|c| !song.all.iter().any(|x| x == c)).unwrap_or_else(|| n.to_string()) } else { n.to_string() };
                        if ui.button(crate::builder::part_title(&pick)).clicked() {
                            rename = Some(pick);
                            ui.close();
                        }
                    }
                    ui.separator();
                    let key = egui::Id::new(("rename-text", id.clone()));
                    let mut t: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
                    let r = ui.add(egui::TextEdit::singleline(&mut t).hint_text("another name").desired_width(120.0));
                    ui.data_mut(|d| d.insert_temp(key, t.clone()));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui.button("Name it").clicked() || enter) && !t.trim().is_empty() {
                        rename = Some(t.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("-"));
                        ui.data_mut(|d| d.remove::<String>(key));
                        ui.close();
                    }
                });
            });
            if let Some(n) = rename.filter(|n| *n != id) {
                if song.all.iter().any(|x| *x == n) {
                    self.say(format!("There is already a part called {}. Pick another name.", crate::builder::part_title(&n)), true);
                } else {
                    let nt = crate::builder::part_title(&n);
                    let say = format!("{} is now called {nt}.", cap_first(&name));
                    self.call_with("set_section", json!({ "section": id, "rename": n }), super::Pending { say: Some(say), undo: Some((format!("naming {name} {nt}"), None)) });
                }
            }
        });
        if let Some((o, say, label, at)) = order {
            // The loop stays on the copy that moved.
            if let (Some(id), Some(at)) = (looping.as_ref(), at) {
                self.sel_copy = o[..at].iter().filter(|x| *x == id).count();
                self.sel_want = Some(Some(id.clone()));
            }
            self.call_with("set_song", json!({ "order": o }), super::Pending { say: Some(say), undo: Some((label, None)) });
        }
        ui.add_space(2.0);
        // One list of rows: the band's parts that play (or that the person brought back), then the free
        // tracks, all the same height. The part names and chords stay on top.
        let band = self.band_rows(&view, &song).len() as f32;
        let has_chords = song.sections.iter().any(|s| !s.chords.trim().is_empty());
        let head = if has_chords { 35.0 } else { 20.0 };
        let avail = ui.available_height();
        let tl_h = (head + band * super::tracks::ROW_H + 4.0).min(avail.max(60.0));
        let w = ui.available_width();
        ui.allocate_ui(vec2(w, tl_h), |ui| {
            ui.set_max_height(tl_h);
            self.timeline(ui, &view, &song, None)
        });
        self.tracks_area(ui, &view, &song, band as usize);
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
            self.playit_button_for(ui, id);
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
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
        let min_h = if only.is_none() { 20.0 } else { 60.0 };
        let (rect, resp) = ui.allocate_exact_size(ui.available_size().max(vec2(100.0, min_h)), egui::Sense::click_and_drag());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let v = ui.visuals().clone();
        // In a part's own tab the rows are named for the instrument that plays there (a lane can hold a
        // trumpet in one part and keys in another), which needs a little more room.
        let part_inst: Vec<(String, String)> = only.and_then(|id| song.sections.iter().find(|x| x.id == id)).map(|x| x.parts.clone()).unwrap_or_default();
        let whole_names: Vec<(&str, Option<String>, String)> = if only.is_none() {
            ["guitar", "keys", "lead"].iter().map(|l| {
                let (one, hint) = lane_label(Some(song), l);
                (*l, one, hint)
            }).collect()
        } else {
            Vec::new()
        };
        let free = only.is_none() && view.tracks.as_ref().is_some_and(|t| !t.tracks.is_empty());
        let label_w = if free {
            150.0
        } else if !part_inst.is_empty() || whole_names.iter().any(|(_, one, _)| one.is_some()) {
            128.0
        } else {
            92.0
        };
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
        // Over the whole timeline, including its row buttons and part names (not only bare lanes).
        if only.is_none() && ui.rect_contains_pointer(rect) {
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
                // Back to "fit" only when zoomed all the way out: a small first pinch step must stick.
                tl.px_per_s = if pps <= fit * 1.0005 { 0.0 } else { pps };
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
            // The free tracks' rows below line up with these lanes.
            ui.data_mut(|d| d.insert_temp(egui::Id::new(super::tracks::GEOM_ID), super::tracks::Geom { left: lanes.left(), right: lanes.right(), left_s: tl.left_s, pps, play_s: pos }));
        }
        let x_of = |t: f64| lanes.left() + ((t - tl.left_s) as f32) * pps;
        let t_of = |x: f32| tl.left_s + ((x - lanes.left()) / pps) as f64;
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 4.0, v.extreme_bg_color);
        let lp = ui.painter_at(lanes);
        // Only rows that have something in them: an empty row costs height everywhere, and the panel is
        // often short (a part open below it). A row comes back as soon as something plays in it.
        let used = |row: &str, srcs: &[&str]| {
            song.takes.iter().any(|t| t.0 == row) || song.lanes.iter().any(|(l, e)| srcs.contains(&l.as_str()) && !e.is_empty())
        };
        let rows: Vec<(&str, &[&str])> = if only.is_none() {
            self.band_rows(view, song)
        } else {
            let mut rows: Vec<(&str, &[&str])> = ROWS.iter().copied().filter(|(l, srcs)| used(l, srcs)).collect();
            if rows.is_empty() {
                rows = ROWS[..3].to_vec();
            }
            rows
        };
        // On the whole song every row is as tall as a free track's, so the two read as one list.
        let row_h = if only.is_none() { super::tracks::ROW_H } else { ((rect.height() - head) / rows.len().max(1) as f32).max(8.0) };
        if only.is_none() {
            // "+ Track" sits in the corner above the row names.
            let corner = egui::Rect::from_min_max(rect.min + vec2(4.0, 0.0), egui::pos2(rect.left() + label_w - 4.0, rect.top() + head.max(22.0)));
            let busy = self.busy();
            let tv = view.tracks.clone();
            let hidden: Vec<&str> = band_parts().into_iter().filter(|p| !rows.iter().any(|(l, _)| l == p)).collect();
            ui.scope_builder(egui::UiBuilder::new().max_rect(corner), |ui| {
                ui.add_enabled_ui(!busy, |ui| self.add_track_menu(ui, tv.as_deref(), &hidden));
            });
        }
        for (n, s) in song.sections.iter().enumerate() {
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
            let shown = lp.with_clip_rect(h).text(h.left_center() + vec2(5.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(11.0), if looped { Color32::from_gray(20) } else { v.text_color() });
            // A name cut short by the part's width: the whole name on hover.
            if shown.right() > h.right() && ui.rect_contains_pointer(h) {
                let ch = if s.chords.trim().is_empty() { String::new() } else { format!("\nChords: {}", s.chords.trim()) };
                egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), ui.id().with(("part-name-tip", n)), egui::PopupAnchor::Pointer).show(|ui| {
                    ui.label(format!("{}: {} bars at {:.0} bpm{ch}\nClick to loop it, double-click to open it.", section_label(view, &s.id), s.bars, s.tempo));
                });
            }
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
                // Some chords did not fit: say so with "…" (zooming in shows them).
                let mut hidden = false;
                for b in 0..s.bars as usize {
                    let text = written[b % written.len()].as_str();
                    let x = x0 + bar_w * b as f32 + 4.0;
                    if text == last {
                        continue;
                    }
                    if x < free_from {
                        hidden = true;
                        continue;
                    }
                    let wide = text.chars().count() as f32 * 5.6 + 8.0;
                    if x + wide > x1 - 12.0 {
                        hidden = true;
                        break;
                    }
                    lp.with_clip_rect(strip).text(egui::pos2(x, strip.center().y), egui::Align2::LEFT_CENTER, text, font.clone(), v.weak_text_color());
                    free_from = x + wide;
                    last = text;
                }
                if hidden && x1 - x0 > 14.0 {
                    let at = (x1 - 12.0).max(x0 + 2.0);
                    lp.with_clip_rect(strip).text(egui::pos2(at, strip.center().y), egui::Align2::LEFT_CENTER, "…", font.clone(), v.weak_text_color());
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
        for (i, (label, sub_lanes)) in rows.iter().enumerate() {
            let top = rect.top() + head + row_h * i as f32;
            let colour = target_colour(label);
            p.line_segment([egui::pos2(rect.left(), top), egui::pos2(rect.right(), top)], Stroke::new(1.0, v.faint_bg_color));
            let idx: Vec<usize> = row_sources(label).iter().filter_map(|s| render::sources::SOURCES.iter().position(|x| x == s)).collect();
            let muted = !idx.is_empty() && idx.iter().all(|&k| view.mute.get(k).copied().unwrap_or(false));
            let solo_target = *label;
            let soloed = view.solo.as_deref() == Some(solo_target);
            let quiet = muted || view.solo.as_deref().is_some_and(|s| !s.is_empty() && s != solo_target);
            let whole = whole_names.iter().find(|(l, _, _)| l == label);
            let shown = part_inst
                .iter()
                .find(|(lane, _)| lane == label)
                .map(|(_, inst)| inst_title(inst).to_lowercase())
                .or_else(|| whole.and_then(|(_, one, _)| one.as_ref().map(|n| n.to_lowercase())))
                .unwrap_or_else(|| label.to_string());
            let text_rect = if only.is_none() {
                // The same look as a free track's row: a colour bar, the name, M and S.
                if i % 2 == 1 {
                    p.rect_filled(egui::Rect::from_min_max(egui::pos2(rect.left(), top), egui::pos2(rect.right(), top + row_h)), 0.0, v.extreme_bg_color.gamma_multiply(0.9));
                }
                p.rect_filled(egui::Rect::from_min_size(egui::pos2(rect.left() + 2.0, top + 4.0), vec2(4.0, row_h - 8.0)), 1.0, colour);
                let name_r = egui::Rect::from_min_max(egui::pos2(rect.left() + 10.0, top), egui::pos2(rect.left() + label_w - 44.0, top + row_h));
                p.with_clip_rect(name_r).text(name_r.left_center(), egui::Align2::LEFT_CENTER, cap_first(&shown), egui::FontId::proportional(11.5), if quiet { v.weak_text_color() } else { colour })
            } else {
                p.text(egui::pos2(rect.left() + 6.0, top + row_h * 0.5), egui::Align2::LEFT_CENTER, shown, egui::FontId::proportional(11.0), if quiet { v.weak_text_color() } else { colour })
            };
            if let Some((_, _, hint)) = whole.filter(|(_, _, h)| !h.is_empty()) {
                ui.interact(text_rect, ui.id().with(("lane-name", *label)), egui::Sense::hover()).on_hover_text(format!("The {label} row. {hint}"));
            }
            if row_h >= 16.0 {
                let sr = egui::Rect::from_center_size(egui::pos2(rect.left() + label_w - if only.is_none() { 12.0 } else { 14.0 }, top + row_h * 0.5), vec2(18.0, 16.0));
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
                    // The take's own waveform, as it plays (stretched, repeated, cut), so a take can be
                    // told apart at a glance.
                    if let Some(env) = view.take_env.as_ref().and_then(|e| e.iter().find(|(l, _)| l == lane)).map(|(_, e)| e) {
                        let peak = env.iter().fold(0.0f32, |m, v| m.max(*v)).max(1e-4);
                        let mid = r.center().y;
                        let half = (r.height() / 2.0 - 3.0).max(2.0);
                        let (x0, x1) = (r.left().max(lanes.left()), r.right().min(lanes.right()));
                        let hz = crate::builder::ENV_HZ as f64;
                        let mut x = x0;
                        while x < x1 {
                            let t = tl.left_s + ((x - lanes.left()) / pps) as f64;
                            let t2 = tl.left_s + ((x + 1.0 - lanes.left()) / pps) as f64;
                            let (a, b) = ((t * hz).max(0.0) as usize, ((t2 * hz).max(0.0) as usize).max((t * hz).max(0.0) as usize + 1));
                            let v = env.get(a..b.min(env.len())).map(|w| w.iter().fold(0.0f32, |m, v| m.max(*v))).unwrap_or(0.0);
                            let h = (v / peak).sqrt() * half;
                            if h > 0.5 {
                                lp.line_segment([egui::pos2(x, mid - h), egui::pos2(x, mid + h)], Stroke::new(1.0, dim(colour, if quiet { 0.35 } else { 0.8 })));
                            }
                            x += 1.0;
                        }
                    }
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
            // On the whole song, a lane that changes sound from part to part (keys here, a tenor sax there) says
            // in each part what plays it, so nobody has to open the part to find out.
            if only.is_none() && matches!(*label, "guitar" | "keys" | "lead") {
                let sounds = lane_sounds(song, label);
                if sounds.len() > 1 || sounds.iter().any(|i| i != label) {
                    for sec in &song.sections {
                        let Some((_, inst)) = sec.parts.iter().find(|(l, _)| l == label) else { continue };
                        let (xa, xb) = (x_of(sec.start_s).max(lanes.left()), x_of(sec.start_s + sec.dur_s).min(lanes.right()));
                        if xb - xa < 46.0 || row_h < 14.0 {
                            continue;
                        }
                        let cell = egui::Rect::from_min_max(egui::pos2(xa, top), egui::pos2(xb - 2.0, top + row_h));
                        let cp = lp.with_clip_rect(cell);
                        let g = cp.layout_no_wrap(inst_title(inst).to_lowercase(), egui::FontId::proportional(9.0), dim(colour, 0.9 * alpha));
                        let at = egui::pos2(xa + 3.0, top + row_h - 1.0 - g.size().y);
                        cp.rect_filled(egui::Rect::from_min_size(at - vec2(2.0, 0.0), g.size() + vec2(4.0, 0.0)), 2.0, v.extreme_bg_color.gamma_multiply(0.85));
                        cp.galley(at, g, colour);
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
        // Which part, and which time it plays, at a moment of the song.
        let copy_at = |t: f64| {
            let k = song.sections.iter().position(|s| t >= s.start_s && t < s.start_s + s.dur_s)?;
            let id = song.sections[k].id.clone();
            let nth = song.sections[..k].iter().filter(|s| s.id == id).count();
            Some((id, nth))
        };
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
        // A second click on the same part's name soon after the first opens it.
        if resp.clicked() && in_lanes {
            if let Some((p, id)) = at.filter(|p| p.y < rect.top() + head).and_then(|p| sec_at(t_of(p.x)).map(|id| (p, id))) {
                let now = ui.input(|i| i.time);
                let key = egui::Id::new("song-name-click");
                let last: Option<(f64, egui::Pos2, String)> = ui.data(|d| d.get_temp(key));
                if resp.double_clicked() || last.as_ref().is_some_and(|(t0, p0, i0)| now - t0 < 0.55 && p0.distance(p) < 8.0 && *i0 == id) {
                    ui.data_mut(|d| d.remove::<(f64, egui::Pos2, String)>(key));
                    self.open_section(&id);
                    return;
                }
                ui.data_mut(|d| d.insert_temp(key, (now, p, id)));
            }
        }
        if resp.clicked() && in_lanes {
            let at = at.unwrap();
            let t = t_of(at.x).clamp(span0, span1);
            if let Some((sec, take)) = take_rects.iter().find(|(r, _)| r.contains(at)).and_then(|(_, n)| song.take_ids.get(*n)).cloned() {
                self.take_open(ui.ctx(), &sec, &take);
            } else if at.y < rect.top() + head {
                if let Some((id, nth)) = copy_at(t) {
                    self.toggle_loop_copy(&id, nth);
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
            match resp.interact_pointer_pos().and_then(|p| copy_at(t_of(p.x))) {
                Some(c) => ui.data_mut(|d| {
                    d.insert_temp(menu_key, c);
                }),
                None => ui.data_mut(|d| {
                    d.remove::<(String, usize)>(menu_key);
                }),
            }
        }
        let ctx_copy = ui.data(|d| d.get_temp::<(String, usize)>(menu_key));
        let ctx_sec = ctx_copy.as_ref().map(|c| c.0.clone());
        let ctx_nth = ctx_copy.as_ref().map(|c| c.1).unwrap_or(0);
        let mut act: Option<SecAct> = None;
        resp.context_menu(|ui| {
            let Some(id) = ctx_sec.clone() else {
                ui.label(RichText::new("Right-click a part.").weak());
                return;
            };
            let name = section_label(view, &id);
            ui.label(RichText::new(&name).strong());
            let looped = view.section.as_deref() == Some(id.as_str()) && self.sel_copy == ctx_nth;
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
            if let Some(i) = song.order.iter().enumerate().filter(|(_, x)| **x == id).map(|(i, _)| i).nth(ctx_nth).or_else(|| song.order.iter().position(|x| *x == id)) {
                let _ = n;
                let label = |x: &str| section_label(view, x);
                for (how, text) in [(Arrange::Earlier, "Move earlier"), (Arrange::Later, "Move later"), (Arrange::Repeat, "Repeat it"), (Arrange::Out, "Take out of the song")] {
                    if let Some(change) = arrange(&song.order, i, how, &name, &label) {
                        if ui.button(text).clicked() {
                            act = Some(SecAct::Order(change.0, change.1, change.2));
                            ui.close();
                        }
                    }
                }
            }
            let rest: Vec<String> = song.all.iter().filter(|x| !song.order.contains(x)).cloned().collect();
            if !rest.is_empty() {
                ui.menu_button("Add a part at the end", |ui| {
                    for x in &rest {
                        if ui.button(section_label(view, x)).clicked() {
                            let mut o = song.order.clone();
                            o.push(x.clone());
                            let label = section_label(view, x);
                            act = Some(SecAct::Order(o, format!("{} is added at the end of the song.", cap_first(&label)), format!("adding {label} at the end")));
                            ui.close();
                        }
                    }
                });
            }
        });
        match act {
            Some(SecAct::Loop(id)) => self.toggle_loop_copy(&id, ctx_nth),
            Some(SecAct::Open(id)) => self.open_section(&id),
            Some(SecAct::Order(order, say, label)) => self.call_with("set_song", json!({ "order": order }), super::Pending { say: Some(say), undo: Some((label, None)) }),
            None => {}
        }
    }
}

enum SecAct {
    Loop(String),
    Open(String),
    /// The new order, what to say and what Undo calls it.
    Order(Vec<String>, String, String),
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
                Some(c) => format!("Key: {}?  \u{23f7}", c.1),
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
                        self.choose_key(k, song);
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
                            self.choose_key(&k, song);
                            cols[c].close();
                        }
                    }
                }
            });
        });
        r.response.on_hover_text(if song.key_set {
            "The key you chose for the song."
        } else {
            "Not chosen yet: this is the key most of your ideas are in. Pick one to judge every part against it."
        });
    }

    fn choose_key(&mut self, key: &str, song: &crate::builder::SongView) {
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
