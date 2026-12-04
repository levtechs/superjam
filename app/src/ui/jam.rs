//! The Jam panel: the tape of what was just played, and the ideas kept from it.
//!
//! The app listens all the time. Nothing has to be armed: play, and when a
//! phrase came out well, press K. The phrase is cut on its bar lines, its
//! timing is tightened, its tempo, key and chords are read, and a drummer and
//! a bass player join in. The idea then loops, ready to play over.

use super::St;
use crate::builder::{IdeaView, Job, KeepJob, View};
use crate::engine::Msg;
use crate::widgets::{BRAND, DRAFT, GOOD, dim};
use egui::{Color32, RichText, Stroke, Ui, vec2};
use render::sources::SOURCES;
use serde_json::json;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

/// Where a kept phrase goes: (lane, label, what it means).
pub const LANES: [(&str, &str, &str); 4] = [
    ("guitar", "Guitar", "Kept as a guitar part."),
    ("lead", "Lead", "Kept as a lead line on top of the rest."),
    ("bass", "Bass, from my guitar", "Play the bass line on the guitar. It is kept an octave down and shaped like a bass."),
    ("voice", "Voice", "Singing or humming into the microphone. It is kept as you sang it: the timing is not moved."),
];
pub const GENRES: [&str; 12] = ["any style", "rock", "funk", "jazz", "latin", "blues", "soul", "reggae", "punk", "pop", "hiphop", "country"];

/// One column of the tape picture covers this many frames (10 ms).
const BIN: u64 = 480;
/// Seconds of tape on screen.
const SHOWN: f64 = 40.0;
/// Width of an idea card's inside.
const CARD_W: f32 = 384.0;

pub struct JamSt {
    /// Play was on last frame (to see it being pressed), and the "Listen is off" hint was said this time.
    pub(super) was_playing: bool,
    pub(super) listen_hint_said: bool,
    /// When the Jam panel was last drawn (it is in sight, not only a tab behind another).
    pub(super) shown_at: Option<Instant>,
    /// The part open in "Play a part myself": what is kept goes on it.
    pub learning: Option<String>,
    /// "Record it again" on a take: (part, take id). The next keep on that part replaces it.
    pub replace_take: Option<(String, String)>,
    /// "Keep as" and the place chosen for the last keep, so an Undo can put both back.
    pub last_keep: Option<(usize, bool)>,
    /// After such an Undo: the next keep goes the other way from the usual, as the undone one did.
    pub again_other: bool,
    /// After Undo of a melody that went on top as a lead by itself: K makes it a new idea.
    pub again_new: bool,
    /// The last keep was a choice the person made (a button or Undo then K), not K's own pick.
    pub keep_explicit: bool,
    /// The idea that was looping when the last phrase was kept.
    pub keep_over: Option<String>,
    /// The last keep was a melody put on top as a lead by itself.
    pub last_lead_auto: bool,
    /// The last keep recorded a take again (its Undo brings the old take back, nothing to flip).
    pub last_replaced: bool,
    /// The stretch of the tape that Undo just gave back: the flip is for that phrase only.
    pub again_for: Option<(u64, u64)>,
    pub lane: usize,
    pub genre: usize,
    pub tighten: bool,
    bins: VecDeque<[f32; 2]>,
    /// Tape index of the first column, and of the next sample to draw.
    bins_from: u64,
    binned_to: u64,
    /// Phrases found on the tape, as tape indices.
    pub phrases: Vec<(u64, u64)>,
    finder: Option<Receiver<(u64, Vec<(u64, u64)>)>>,
    /// Where the tape strip's right edge sits when scrolled back (None: it follows now).
    strip_right: Option<u64>,
    found_at: Instant,
    found_to: u64,
    /// Look for phrases on the whole tape once (after earlier playing was put back on it).
    pub(crate) scan_all: bool,
    /// Where playing brought back from last time ends on the tape (its "ago" labels would be wrong).
    pub(crate) restored_end: Option<u64>,
    /// Playing before this point was let go of: it is not saved when the project closes.
    pub(crate) forget_before: Option<u64>,
    /// Stretches that became ideas: start, end, idea.
    pub kept: Vec<(u64, u64, String)>,
    select: Option<(u64, u64)>,
    drag_from: Option<u64>,
    pub keeping: bool,
    level: f32,
    pub(crate) chords: HashMap<String, String>,
    sent_lane: Option<(u8, bool)>,
    /// The idea whose card should be scrolled into view.
    pub reveal: Option<String>,
    /// With several ideas: the one shown in full beside the list.
    pub focus: Option<String>,
    /// The looping part last seen, so the full card follows a newly looped idea.
    pub loop_seen: Option<String>,
    /// Since when a real input has been open, and the loudest thing heard on it since.
    live_since: Option<Instant>,
    heard: f32,
    /// The style picker has been set from the project once.
    synced: bool,
    /// Finished example projects ("Demo - ..."), looked up once: name without the prefix, folder.
    demos: Option<Vec<(String, std::path::PathBuf)>>,
}

impl Default for JamSt {
    fn default() -> Self {
        Self {
            was_playing: false,
            listen_hint_said: false,
            shown_at: None,
            focus: None,
            loop_seen: None,
            strip_right: None,
            learning: None,
            replace_take: None,
            last_keep: None,
            again_other: false,
            again_new: false,
            keep_explicit: false,
            keep_over: None,
            last_lead_auto: false,
            last_replaced: false,
            again_for: None,
            lane: 0,
            genre: 0,
            tighten: true,
            bins: VecDeque::new(),
            bins_from: 0,
            binned_to: 0,
            phrases: Vec::new(),
            finder: None,
            found_at: Instant::now(),
            found_to: 0,
            scan_all: false,
            restored_end: None,
            forget_before: None,
            kept: Vec::new(),
            select: None,
            drag_from: None,
            keeping: false,
            level: 0.0,
            chords: HashMap::new(),
            sent_lane: None,
            reveal: None,
            synced: false,
            demos: None,
            live_since: None,
            heard: 0.0,
        }
    }
}

impl St {
    /// What to say when Listen is on and nothing, or next to nothing, comes in.
    pub(crate) fn no_input_note(&self) -> Option<String> {
        let since = self.jam.live_since?.elapsed().as_secs_f32();
        let dev = self.input.as_ref().map(|i| i.device.clone()).unwrap_or_default();
        if since > 4.0 && self.jam.heard == 0.0 {
            Some(format!(
                "Nothing at all is coming in from {dev}. If macOS never asked whether SuperJam may use the microphone, allow it in System Settings, Privacy & Security, Microphone, then switch Listen off and on. Otherwise pick the right input in the Sound menu."
            ))
        } else if since > 10.0 && self.jam.heard < 0.004 {
            Some(format!("Almost nothing is coming in from {dev}. Turn up the instrument or the input level, or pick another input in the Sound menu."))
        } else {
            None
        }
    }
}

fn find_phrases(from: u64, x: &[f32], rate: u32) -> Vec<(u64, u64)> {
    capture::phrase::phrases(x, rate, &jam::phrase_params()).iter().map(|p| (from + (p.start.max(0.0) * rate as f64) as u64, from + (p.end.max(0.0) * rate as f64) as u64)).collect()
}

impl St {
    /// True while the app hears the instrument.
    /// Something on the tape that K would keep: a marked stretch, a phrase not kept yet, or playing now.
    pub(crate) fn has_new_playing(&self) -> bool {
        if self.jam.select.is_some() {
            return true;
        }
        let kept = &self.jam.kept;
        let new_phrase = self.jam.phrases.iter().any(|&(a, b)| {
            !kept.iter().any(|k| k.0 < b && k.1 > a && (k.1.min(b) - k.0.max(a)) * 2 > b.saturating_sub(a))
        });
        // Playing brought back from last time that is not kept yet counts too (K keeps it).
        let restored = self.restored.is_some() && self.jam.restored_end.is_some_and(|e| !kept.iter().any(|k| k.1 + self.remote.rate as u64 >= e));
        new_phrase || restored || (self.listening() && self.input_level() > 0.02)
    }

    pub fn listening(&self) -> bool {
        self.input.is_some() || self.sim.as_ref().map(|s| s.tx.is_some()).unwrap_or(false)
    }

    /// The input level, 0 to 1.
    pub fn input_level(&self) -> f32 {
        self.jam.level
    }

    /// Once per frame: follow the tape.
    pub(super) fn jam_tick(&mut self) {
        // Play pressed with the Jam in sight while Listen is off (it is off after a project is reopened with it
        // off): playing along would go unheard and uncaught. Said once.
        let started = self.playing && !self.jam.was_playing;
        self.jam.was_playing = self.playing;
        // Not over "Your agent pressed Play.": that line says who started it, and the hint waits for the person's own Play.
        if started && !self.listening() && !self.jam.listen_hint_said && !self.status.starts_with("Your agent") && self.jam.shown_at.is_some_and(|t| t.elapsed() < Duration::from_millis(500)) {
            self.jam.listen_hint_said = true;
            self.say("Play is on but Listen is off, so your guitar is not heard. Press Listen at the top to hear yourself and catch what you play.", false);
        }
        let tape = self.remote.tape.clone();
        let (lo, hi) = tape.available();
        if self.jam.binned_to < lo || self.jam.binned_to > hi {
            self.jam.bins.clear();
            self.jam.bins_from = lo - lo % BIN + if lo % BIN == 0 { 0 } else { BIN };
            self.jam.binned_to = self.jam.bins_from;
        }
        let to = hi - (hi.saturating_sub(self.jam.binned_to)) % BIN;
        if to > self.jam.binned_to {
            if let Some(x) = tape.read(self.jam.binned_to, to) {
                for c in x.chunks(BIN as usize) {
                    let (mut a, mut b) = (0.0f32, 0.0f32);
                    for v in c {
                        a = a.min(*v);
                        b = b.max(*v);
                    }
                    self.jam.bins.push_back([a, b]);
                }
                self.jam.binned_to = to;
            }
        }
        while self.jam.bins.len() > 18_000 {
            self.jam.bins.pop_front();
            self.jam.bins_from += BIN;
        }
        if let Some(rx) = &self.jam.finder {
            match rx.try_recv() {
                Ok((from, p)) => {
                    // Phrases that ended before this reading's window stay (up to the tape's start).
                    let mut all: Vec<(u64, u64)> = self.jam.phrases.iter().copied().filter(|q| q.1 < from && q.1 > lo).collect();
                    all.extend(p);
                    self.jam.phrases = all;
                    self.jam.finder = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.jam.finder = None,
            }
        }
        if self.jam.finder.is_none() && hi > self.jam.found_to && self.jam.found_at.elapsed() > Duration::from_millis(500) {
            let (from, x) = if std::mem::take(&mut self.jam.scan_all) {
                let (lo, hi) = tape.available();
                (lo, tape.read(lo, hi).unwrap_or_default())
            } else {
                tape.read_last(60.0)
            };
            let rate = self.remote.rate;
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let _ = tx.send((from, find_phrases(from, &x, rate)));
            });
            self.jam.finder = Some(rx);
            self.jam.found_at = Instant::now();
            self.jam.found_to = hi;
        }
        let peak = f32::from_bits(self.remote.shared.input_peak.swap(0, Relaxed));
        self.jam.level = peak.max(self.jam.level * 0.85);
        if self.input.is_some() {
            self.jam.live_since.get_or_insert_with(Instant::now);
            self.jam.heard = self.jam.heard.max(peak);
        } else {
            self.jam.live_since = None;
            self.jam.heard = 0.0;
        }
        // What is played live goes on top of an idea's own parts, and in
        // place of the stand-in guitar on the practice loop.
        if let Some(view) = &self.view {
            let name = match LANES[self.jam.lane].0 {
                "lead" => "lead",
                "voice" => "voice",
                _ => "guitar",
            };
            let lane = SOURCES.iter().position(|s| *s == name).unwrap_or(0) as u8;
            let adds = view.section.is_some() || view.whole;
            if self.jam.sent_lane != Some((lane, adds)) && self.remote.send(Msg::LiveLane { lane, adds }).is_ok() {
                self.jam.sent_lane = Some((lane, adds));
            }
        }
    }

    /// Keeps the selected stretch of the tape, or the last phrase played.
    pub fn keep_now(&mut self) {
        self.keep_as(false);
    }

    /// Where K would put a phrase played right now: on top of the idea that
    /// is looping (its id), or `None` for a new idea.
    pub fn keep_target(&self) -> Option<String> {
        let view = self.view.as_ref()?;
        let sec = view.section.clone()?;
        let lane = LANES[self.jam.lane.min(LANES.len() - 1)].0;
        // A lead, a bass or a voice goes on top of the selected part, playing or not: on its own
        // it is almost never an idea. Guitar goes on top only when played along and that part has
        // no recorded guitar yet: another guitar phrase over an idea is usually a new idea.
        if lane != "guitar" {
            return Some(sec);
        }
        if self.playing && !section_has_take(view, &sec, lane) { Some(sec) } else { None }
    }

    /// Keeps the selected stretch of the tape, or the last phrase played.
    /// A phrase played along with a looping idea goes on top of that idea,
    /// anything else becomes a new idea; `other` asks for the opposite.
    pub fn keep_as(&mut self, other: bool) {
        if self.jam.keeping {
            self.say("Still keeping the last phrase. K works again as soon as it is done.", false);
            return;
        }
        if self.view.is_none() {
            self.say("The project is still opening. Press K again in a moment: your playing stays on the tape.", false);
            return;
        }
        let flip = std::mem::take(&mut self.jam.again_other);
        let force_new = std::mem::take(&mut self.jam.again_new);
        let flip_for = self.jam.again_for.take();
        let Some(view) = self.view.clone() else { return };
        let rate = self.remote.rate as f64;
        let tape = self.remote.tape.clone();
        let (lo, hi) = tape.available();
        let marked = self.jam.select.take().filter(|(a, b)| *b > a + (rate * 0.2) as u64).map(|(a, b)| (a.max(lo), b.min(hi)));
        let kept_part = |p: (u64, u64), share: u64| -> Option<String> {
            let len = p.1.saturating_sub(p.0).max(1);
            self.jam.kept.iter().find(|(ka, kb, _)| (p.1.min(*kb)).saturating_sub(p.0.max(*ka)) * share > len * (share - 1)).map(|k| k.2.clone())
        };
        let mut pick = marked.or_else(|| {
            let last = self.jam.phrases.last().copied().filter(|p| p.1 > lo);
            // Playing brought back from last time and nothing new since: its longest phrase not kept yet
            // (the last one may be a short scrap).
            match (last, self.jam.restored_end.filter(|e| *e > 0)) {
                (Some(l), Some(e)) if l.1 <= e + rate as u64 => self
                    .jam
                    .phrases
                    .iter()
                    .copied()
                    .filter(|p| p.1 <= e + rate as u64 && p.1 > lo && kept_part(*p, 2).is_none())
                    .max_by_key(|p| p.1 - p.0)
                    .or(Some(l)),
                (l, _) => l,
            }
        });
        // A marked stretch that is already an idea: say which, rather than make a copy.
        if let Some(m) = marked {
            if let Some(sec) = kept_part(m, 5) {
                let name = self.part_name(&sec);
                self.say(format!("That stretch is already kept: it is {name}. Mark another stretch, or play something new."), false);
                return;
            }
        }
        if pick.is_none() && hi > lo {
            let (from, x) = tape.read_last(60.0);
            pick = find_phrases(from, &x, self.remote.rate).last().copied();
        }
        // The last phrase is already an idea and nothing was played since.
        if let (None, Some((a, b))) = (marked, pick) {
            let len = b.saturating_sub(a).max(1);
            let again = self.jam.kept.iter().any(|(ka, kb, _)| (b.min(*kb)).saturating_sub(a.max(*ka)) * 2 > len);
            if again {
                self.say("Nothing new since the last keep. Play something, or click a phrase on the tape to keep it again.", false);
                return;
            }
        }
        let Some((a, b)) = pick else {
            self.say(if self.listening() { "Nothing to keep yet: play something first." } else { "Nothing to keep yet. Switch on Listen and play something." }, true);
            return;
        };
        // After an Undo, K keeps that same phrase the other way; a new phrase goes the usual way.
        // (The undone keep may have used only one pass of the phrase, so compare with the shorter of the two.)
        let same = flip_for.is_none_or(|(ka, kb)| {
            let len = b.saturating_sub(a).max(1).min(kb.saturating_sub(ka).max(1));
            (b.min(kb)).saturating_sub(a.max(ka)) * 2 > len
        });
        let other = other || (flip && same);
        let force_new = force_new && same;
        self.jam.last_keep = Some((self.jam.lane, other));
        self.jam.keep_explicit = other || force_new || (self.jam.replace_take.is_some() && !other);
        self.jam.keep_over = if self.playing { view.section.clone() } else { None };
        let a = a.max(lo);
        let from = a.saturating_sub((2.0 * rate) as u64).max(lo);
        let to = (b + (2.0 * rate) as u64).min(hi);
        let Some(audio) = tape.read(from, to) else {
            self.say("That playing is no longer on the tape.", true);
            return;
        };
        // Was the loop sounding while this was played? Then its tempo and bar
        // lines are known, which is far more reliable than reading them.
        let mid = a + (b.saturating_sub(a)) / 2;
        let along = tape.transport_at(a).filter(|_| tape.transport_at(mid.min(hi.saturating_sub(1))).is_some());
        let (known_bpm, bar_line, onto, loop_at) = match along {
            Some(pos) => {
                let p = pos as f64;
                // The part that was sounding: the looped one, the one the song was in, or the practice loop.
                let (start, len, bpm) = match (view.range, view.song.as_ref()) {
                    (Some((s, e)), _) => (s as f64, (e - s) as f64, view.bpm),
                    (None, Some(song)) if view.whole => match song.sections.iter().find(|s| p / rate >= s.start_s && p / rate < s.start_s + s.dur_s) {
                        Some(s) => (s.start_s * rate, s.dur_s * rate, s.tempo),
                        None => (0.0, view.frames.max(1) as f64, view.bpm),
                    },
                    _ => (0.0, view.frames.max(1) as f64, view.bpm),
                };
                let bar = rate * 60.0 / bpm * 4.0;
                let into = p - start;
                let ahead = (bar - into.rem_euclid(bar)) % bar;
                let line = (a - from) as f64 / rate + ahead / rate + self.round_trip();
                let at_start = (into - (a - from) as f64).rem_euclid(len.max(1.0));
                (Some(bpm), Some(line), view.section.clone(), Some((at_start, len)))
            }
            None => (None, None, None, None),
        };
        // While a part is being learned ("Play a part myself"), what is kept is a take on that part.
        // Recording a take again works like learning that part: what is kept goes on it.
        // A press of an other-place button (or Shift+K) means "not as the new take": the old take stays.
        if other || force_new {
            self.jam.replace_take = None;
        }
        let replacing = self.jam.replace_take.clone().filter(|(s, _)| view.section.as_deref() == Some(s.as_str()));
        let learning = self.jam.learning.clone().or_else(|| replacing.as_ref().map(|r| r.0.clone())).filter(|p| view.section.as_deref() == Some(p.as_str()));
        // On top of the looping part only when it fits there (see `keep_target`).
        let lane = LANES[self.jam.lane.min(LANES.len() - 1)].0;
        let fits = onto.as_ref().is_some_and(|s| lane != "guitar" || !section_has_take(&view, s, lane));
        let mut lead_if_line = false;
        let (known_bpm, bar_line, onto, loop_at) = match (learning, other, onto.is_some(), view.section.clone()) {
            // The melody that went on top by itself, taken back: now a new idea.
            (None, _, true, _) if force_new => (known_bpm, bar_line, None, None),
            // Played along with the part: its tempo and bar lines are known.
            (Some(_), _, true, _) => (known_bpm, bar_line, onto, loop_at),
            // Played with the loop stopped: it still goes on the part, at the part's tempo, starting on its first note.
            (Some(part), _, false, _) => (Some(view.bpm), None, Some(part), None),
            // Played along: on top when it fits, else a new idea at the loop's tempo; `other` swaps the two.
            // Guitar over a part that already has guitar: a melody goes on top as a lead,
            // chords become a new idea (decided once it has been read).
            (None, false, true, _) if !fits => {
                lead_if_line = true;
                (known_bpm, bar_line, onto, loop_at)
            }
            (None, true, true, _) if !fits => (known_bpm, bar_line, onto, loop_at),
            (None, true, true, _) => (known_bpm, bar_line, None, None),
            // Guitar played alone while an idea with guitar is selected: a melody goes on top of it
            // as a lead, at its tempo; chords become a new idea at their own tempo.
            (None, false, false, Some(sec)) if lane == "guitar" && section_has_take(&view, &sec, "guitar") => {
                lead_if_line = true;
                (Some(view.bpm), None, Some(sec), None)
            }
            // A lead, voice or bass played alone while an idea is selected goes on that idea, at its
            // tempo; `other` makes it an idea of its own.
            (None, false, false, Some(sec)) if lane != "guitar" => (Some(view.bpm), None, Some(sec), None),
            (None, true, false, Some(_)) if lane != "guitar" => (known_bpm, bar_line, None, None),
            // Guitar played alone, but meant for the selected idea: it takes that idea's tempo.
            (None, true, false, Some(sec)) => (Some(view.bpm), None, Some(sec), None),
            _ => (known_bpm, bar_line, onto, loop_at),
        };
        let genre = if self.jam.genre == 0 { None } else { Some(GENRES[self.jam.genre].to_string()) };
        let job = KeepJob {
            rough: ((a - from) as f64 / rate, (b.saturating_sub(from)) as f64 / rate),
            audio,
            tape_from: from,
            lane: LANES[self.jam.lane].0.to_string(),
            genre,
            // A voice is kept as sung: moving its notes can be heard.
            tighten: self.jam.tighten && LANES[self.jam.lane].0 != "voice",
            known_bpm,
            bar_line,
            round_trip: self.round_trip(),
            onto,
            loop_at,
            from_file: None,
            lead_if_line,
            replace: replacing.map(|r| r.1),
        };
        if job.replace.is_some() {
            self.jam.replace_take = None;
        }
        if self.builder.jobs.send(Job::Keep(Box::new(job))).is_ok() {
            self.busy += 1;
            self.jam.keeping = true;
            self.say("Keeping that…", false);
        }
    }

    /// Keeps a recording from a sound file as a new idea, the way a phrase from the tape is kept.
    pub fn import_file(&mut self, path: &std::path::Path) {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "the file".to_string());
        if self.jam.keeping {
            self.say("Still keeping the last one. Drop the file again in a moment.", true);
            return;
        }
        let mut sound = match render::sources::load_sound_mono(path, render::RATE) {
            Ok(a) if !a.is_empty() => a,
            _ => {
                self.say(format!("Could not read {name}. It needs to be a sound file: WAV, a voice memo (m4a), mp3, AIFF or FLAC."), true);
                return;
            }
        };
        let rate = render::RATE as usize;
        let long = sound.len() > rate * 90;
        sound.truncate(rate * 90);
        // Quiet before and after, as on the tape.
        let mut audio = vec![0.0f32; rate / 2];
        audio.extend_from_slice(&sound);
        audio.extend(std::iter::repeat(0.0).take(rate));
        let genre = if self.jam.genre == 0 { None } else { Some(GENRES[self.jam.genre].to_string()) };
        let job = KeepJob {
            rough: (0.0, audio.len() as f64 / rate as f64),
            audio,
            tape_from: 0,
            lane: LANES[self.jam.lane].0.to_string(),
            genre,
            tighten: self.jam.tighten && LANES[self.jam.lane].0 != "voice",
            known_bpm: None,
            bar_line: None,
            round_trip: crate::builder::ROUND_TRIP_S,
            onto: None,
            loop_at: None,
            from_file: Some(name.clone()),
            replace: None,
            lead_if_line: false,
        };
        if self.builder.jobs.send(Job::Keep(Box::new(job))).is_ok() {
            self.busy += 1;
            self.jam.keeping = true;
            self.say(if long { format!("Reading the first minute and a half of {name}…") } else { format!("Reading {name}…") }, false);
        }
    }

    /// What a part is called on the Keep buttons: "idea A", or a written part's own name.
    pub(super) fn keep_name(&self, id: &str) -> String {
        match &self.view {
            Some(v) => Self::section_title(v, id),
            None => crate::builder::idea_or_part(id),
        }
    }

    pub(super) fn jam_panel(&mut self, ui: &mut Ui) {
        self.jam.shown_at = Some(Instant::now());
        let Some(view) = self.view.clone() else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(self.opening()).weak());
            });
            return;
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new("Keep as").weak());
            egui::ComboBox::from_id_salt("jam-lane").selected_text(LANES[self.jam.lane].1).show_ui(ui, |ui| {
                for (i, l) in LANES.iter().enumerate() {
                    ui.selectable_value(&mut self.jam.lane, i, l.1).on_hover_text(l.2);
                }
            });
            ui.label(RichText::new("Band plays").weak()).on_hover_text("The style of the practice drummer you play along with, and of the drummer and bass suggested for what you keep.");
            if !self.jam.synced {
                self.jam.synced = true;
                if let Some(i) = view.practice_style.as_ref().and_then(|s| GENRES.iter().position(|g| g == s)) {
                    self.jam.genre = i;
                }
            }
            let before = self.jam.genre;
            egui::ComboBox::from_id_salt("jam-genre").selected_text(GENRES[self.jam.genre]).show_ui(ui, |ui| {
                for (i, g) in GENRES.iter().enumerate() {
                    ui.selectable_value(&mut self.jam.genre, i, *g);
                }
            });
            if self.jam.genre != before {
                let g = GENRES[self.jam.genre];
                let practice = !view.whole;
                let (style, say) = if self.jam.genre == 0 { ("", "The practice drummer is back to the standard rock groove.".to_string()) } else { (g, format!("The practice drummer now plays {g}.")) };
                // Stored with the project either way (it is the practice drummer's style), so it is remembered.
                let say = if practice { say } else { format!("The next idea you keep gets a {} band.", if self.jam.genre == 0 { "matching" } else { g }) };
                self.call_say("set_loop", json!({ "style": style }), say);
            }
            // Keep is always here, the same button before the first idea and after it.
            let first_screen = view.ideas.is_empty() && self.jam.replace_take.is_none();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let lane = LANES[self.jam.lane].0;
                let usual = self.keep_target();
                let selected = view.section.clone();
                // After an Undo of a keep that went the other way, K goes that way again.
                let flip = self.jam.again_other;
                let target = if flip { if usual.is_some() { None } else { selected.clone() } } else { usual };
                // Guitar over a looping part that already has guitar: decided once it is read.
                let smart = !flip && lane == "guitar" && target.is_none() && selected.as_ref().is_some_and(|id| self.playing || self.view.as_ref().is_some_and(|v| section_has_take(v, id, "guitar")));
                let again = self.jam.replace_take.is_some();
                let can = !self.jam.keeping && self.has_new_playing();
                // The small menu beside Keep: how a phrase is kept, and the other place it can go.
                self.keep_menu(ui, &target, &selected, smart, flip, can && !again);
                let label = match (self.jam.keeping, lane, &target) {
                    (true, _, _) => "Keeping…".to_string(),
                    (false, _, _) if first_screen => "Keep it  (K)".to_string(),
                    (false, _, _) if again => "Keep as the new take  (K)".to_string(),
                    (false, "guitar", None) if smart => "Keep  (K)".to_string(),
                    (false, "guitar", Some(id)) => format!("Keep on {}  (K)", self.keep_name(id)),
                    (false, "guitar", None) => "Keep as new idea  (K)".to_string(),
                    (false, l, Some(id)) => format!("Keep {l} on {}  (K)", self.keep_name(id)),
                    (false, l, None) => format!("Keep {l} as new idea  (K)"),
                };
                let b = egui::Button::new(RichText::new(label).size(15.0).strong().color(Color32::from_gray(20))).fill(BRAND).min_size(vec2(130.0, 30.0));
                let smart_what = selected.as_ref().map(|id| format!("Chords become a new idea. A single-note melody goes on top of {} as a lead.\nDrag on the tape to mark another stretch.", self.keep_name(id))).unwrap_or_default();
                let what = if smart { smart_what.as_str() } else { match (self.jam.select.is_some(), target.is_some()) {
                    (true, true) => "Keeps the stretch you marked, on top of the idea that is looping. Esc clears the mark.",
                    (true, false) => "Keeps the stretch you marked as an idea of its own. Esc clears the mark.",
                    (false, true) => "Keeps the last phrase you played, on top of the idea that is looping.\nDrag on the tape to mark another stretch.",
                    (false, false) if first_screen => "Keeps the last phrase you played as idea A, with a drummer and a bass player.\nDrag on the tape to mark another stretch.",
                    (false, false) => "Keeps the last phrase you played as an idea of its own.\nDrag on the tape to mark another stretch. Play along with a looping idea to add to it.",
                } };
                let r = ui.add_enabled(can, b);
                let r = if can || self.jam.keeping { r.on_hover_text(what) } else { r.on_disabled_hover_text("Nothing new on the tape to keep: switch on Listen and play something (or drag over the tape to pick older playing).") };
                if r.clicked() {
                    self.keep_now();
                }
            });
        });
        // Esc lets go of a stretch marked on the tape.
        if self.jam.select.is_some() && !super::typing_now(ui.ctx()) && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.jam.select = None;
        }
        // Delete (or Backspace) takes out the idea shown in full: the one picked in the list, else the one looping.
        if !view.ideas.is_empty() && !super::typing_now(ui.ctx()) && ui.ui_contains_pointer() && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
            let is_idea = |id: &String| view.ideas.iter().any(|i| &i.idea.section == id);
            let list = view.ideas.len() >= 3;
            let pick = if list { self.jam.focus.clone().filter(is_idea) } else { None }
                .or_else(|| view.section.clone().filter(is_idea))
                .or_else(|| if list { view.ideas.last().map(|i| i.idea.section.clone()) } else { None });
            if let Some(id) = pick {
                self.discard_idea(&id);
            }
        }
        ui.add_space(4.0);
        let ideas = view.ideas.len();
        // The same height with and without ideas, so the tape does not jump.
        let strip = (ui.available_height() * 0.3).clamp(40.0, 84.0);
        self.tape_strip(ui, &view, strip);
        ui.add_space(4.0);
        if let Some(text) = self.no_input_note() {
            ui.label(RichText::new(text).color(crate::widgets::DRAFT));
        }
        if ideas == 0 {
            self.start_area(ui, &view);
            self.demo_row(ui);
            return;
        }
        // When a project opens, the idea that is selected is brought into view.
        let first_key = egui::Id::new(("jam-first-look", self.project.clone()));
        if !ui.data(|d| d.get_temp::<bool>(first_key)).unwrap_or(false) {
            ui.data_mut(|d| d.insert_temp(first_key, true));
            if self.jam.reveal.is_none() {
                self.jam.reveal = view.section.clone();
            }
        }
        if ideas >= 3 {
            self.idea_list(ui, &view);
            return;
        }
        // In the order they were kept, A first; more than fit go onto the next row.
        egui::ScrollArea::vertical().id_salt("ideas").auto_shrink([false, false]).show(ui, |ui| {
            // As many cards side by side as fit; the rest go onto the next row.
            let per_row = (((ui.available_width() + 8.0) / (CARD_W + 22.0)).floor() as usize).max(1);
            for row in view.ideas.chunks(per_row) {
                ui.horizontal_top(|ui| {
                    for iv in row {
                        self.idea_card(ui, &view, iv);
                    }
                });
                ui.add_space(4.0);
            }
        });
    }

    /// The small menu beside Keep: whether timing is tidied when a phrase is kept, and the other place a
    /// phrase can go (Shift+K keeps it there too).
    fn keep_menu(&mut self, ui: &mut Ui, target: &Option<String>, selected: &Option<String>, smart: bool, flip: bool, can_keep: bool) {
        let tip = if smart {
            "How a phrase is kept. K keeps chords as a new idea and a melody on top of the looping idea; this menu can keep it the other way."
        } else {
            "How a phrase is kept, and the other place it can go."
        };
        ui.menu_button(RichText::new("\u{23f7}"), |ui| {
            ui.checkbox(&mut self.jam.tighten, "Tighten timing").on_hover_text("Moves each note toward the beat when a phrase is kept. Your playing as it was is kept too.");
            let mut other: Vec<(String, &str, u8)> = Vec::new();
            match (target, selected) {
                (Some(_), _) => other.push(("Keep as a new idea  (Shift+K)".into(), "Keeps the phrase as an idea of its own.", 0)),
                (None, Some(id)) => {
                    if smart {
                        other.push(("Keep as a new idea, even a melody".into(), "Keeps the phrase as a new idea at the loop's tempo.", 1));
                    }
                    let t = if smart { format!("Keep on top of {}, chords too", self.keep_name(id)) } else { format!("Keep on top of {}  (Shift+K)", self.keep_name(id)) };
                    other.push((t, "Adds the phrase to this idea, at the idea's tempo, whatever it is.", 0));
                }
                (None, None) => {}
            }
            if !other.is_empty() {
                ui.separator();
            }
            for (label, hint, kind) in other {
                if ui.add_enabled(can_keep, egui::Button::new(label)).on_hover_text(hint).on_disabled_hover_text("Play something first.").clicked() {
                    ui.close();
                    if kind == 1 {
                        self.jam.again_new = true;
                        self.jam.again_for = None;
                        self.jam.again_other = false;
                        self.keep_as(false);
                    } else if flip {
                        self.jam.again_other = false;
                        self.keep_as(false);
                    } else {
                        self.keep_as(true);
                    }
                }
            }
            if self.jam.select.is_some() {
                ui.separator();
                if ui.button("Let go of the marked stretch  (Esc)").clicked() {
                    self.jam.select = None;
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(tip);
    }

    fn tape_strip(&mut self, ui: &mut Ui, view: &View, height: f32) {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::click_and_drag());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let p = ui.painter_at(rect);
        let v = ui.visuals().clone();
        p.rect_filled(rect, 4.0, v.extreme_bg_color);
        let rate = self.remote.rate as f64;
        let now = self.remote.tape.written();
        let (oldest, _) = self.remote.tape.available();
        let span = SHOWN * rate;
        // Scroll sideways (or with the wheel) to go back through the whole tape; it stays put while you play.
        if ui.rect_contains_pointer(rect) {
            // Taken here, so the panel around the tape does not scroll as well.
            let d = ui.input_mut(|i| {
                let d = i.smooth_scroll_delta;
                i.smooth_scroll_delta = egui::Vec2::ZERO;
                if d.x.abs() > d.y.abs() { d.x } else { d.y }
            });
            if d != 0.0 {
                let right = self.jam.strip_right.unwrap_or(now) as f64 - d as f64 / rect.width().max(1.0) as f64 * span;
                let least = (oldest as f64 + span).min(now as f64);
                let right = right.clamp(least, now as f64);
                self.jam.strip_right = if right >= now as f64 - rate * 0.25 { None } else { Some(right as u64) };
            }
        }
        let hi = self.jam.strip_right.map(|r| r.min(now)).unwrap_or(now);
        let back = (now - hi) as f64 / rate;
        let left = hi as f64 - span;
        let x_of = |i: f64| rect.left() + rect.width() * ((i - left) / span) as f32;
        let i_of = |x: f32| (left + ((x - rect.left()) / rect.width().max(1.0)) as f64 * span).max(0.0) as u64;
        let band = |a: u64, b: u64| egui::Rect::from_min_max(egui::pos2(x_of(a as f64).max(rect.left()), rect.top() + 3.0), egui::pos2(x_of(b as f64).min(rect.right()), rect.bottom() - 3.0));
        // Seconds back from now.
        let first = ((back / 5.0).floor() as i32 + 1) * 5;
        let restored_end = self.jam.restored_end.filter(|e| *e > 0);
        let mut ago_labels: Vec<(f32, String)> = Vec::new();
        for s in (first..(back + SHOWN) as i32).step_by(5) {
            let x = rect.right() - rect.width() * ((s as f64 - back) / SHOWN) as f32;
            // Playing brought back from last time has no "seconds ago" on this clock.
            if restored_end.is_some_and(|e| (now as f64 - s as f64 * rate) < e as f64) {
                continue;
            }
            p.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], Stroke::new(1.0, v.faint_bg_color));
            let label = if s >= 60 { format!("{}:{:02} ago", s / 60, s % 60) } else { format!("{s} s ago") };
            ago_labels.push((x, label));
        }
        let last = self.jam.phrases.len().saturating_sub(1);
        for (n, &(a, b)) in self.jam.phrases.iter().enumerate() {
            if (b as f64) < left {
                continue;
            }
            let r = band(a, b);
            let pick = n == last && self.jam.select.is_none();
            p.rect_filled(r, 3.0, dim(BRAND, if pick { 0.3 } else { 0.13 }));
            if pick {
                p.line_segment([r.left_top(), r.right_top()], Stroke::new(2.0, BRAND));
            }
        }
        for (a, b, id) in &self.jam.kept {
            if (*b as f64) < left {
                continue;
            }
            let r = band(*a, *b);
            p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(3.0, GOOD));
            p.text(r.left_top() + vec2(4.0, 2.0), egui::Align2::LEFT_TOP, super::song::idea_title(&id), egui::FontId::proportional(10.0), GOOD);
        }
        if let Some((a, b)) = self.jam.select {
            let r = band(a, b);
            p.rect_filled(r, 2.0, Color32::from_white_alpha(28));
            p.line_segment([r.left_top(), r.left_bottom()], Stroke::new(1.5, Color32::WHITE));
            p.line_segment([r.right_top(), r.right_bottom()], Stroke::new(1.5, Color32::WHITE));
        }
        // The sound itself.
        let mid = rect.center().y;
        let half = rect.height() * 0.42;
        let peak = self.jam.bins.iter().fold(0.05f32, |m, c| m.max(c[1]).max(-c[0]));
        let px = rect.width().max(1.0) as usize;
        let wave = if self.listening() { dim(BRAND, 0.9) } else { v.weak_text_color() };
        for x in 0..px {
            let (a, b) = (i_of(rect.left() + x as f32), i_of(rect.left() + x as f32 + 1.0));
            if b <= self.jam.bins_from || a >= self.jam.binned_to {
                continue;
            }
            let i0 = (a.saturating_sub(self.jam.bins_from) / BIN) as usize;
            let i1 = (((b.saturating_sub(self.jam.bins_from)) / BIN) as usize).max(i0 + 1).min(self.jam.bins.len());
            let (mut lo, mut top) = (0.0f32, 0.0f32);
            for i in i0..i1 {
                lo = lo.min(self.jam.bins[i][0]);
                top = top.max(self.jam.bins[i][1]);
            }
            let xx = rect.left() + x as f32 + 0.5;
            p.line_segment([egui::pos2(xx, mid - top / peak * half), egui::pos2(xx, mid - lo / peak * half + 1.0)], Stroke::new(1.0, wave));
        }
        if !self.listening() && now == 0 {
            p.text(rect.center(), egui::Align2::CENTER_CENTER, "The tape is empty", egui::FontId::proportional(12.0), v.weak_text_color());
        }
        // Playing brought back from last time: a line where it ends, and a label over it.
        if let Some(e) = restored_end {
            let x = x_of(e as f64);
            if x > rect.left() && x < rect.right() - 1.0 {
                p.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], Stroke::new(1.0, v.text_color()));
            }
            let xr = x.min(rect.right()) - 4.0;
            if xr > rect.left() + 170.0 {
                let g = p.layout_no_wrap("from last time".into(), egui::FontId::proportional(10.0), v.text_color());
                let r = egui::Rect::from_min_size(egui::pos2(xr - g.size().x - 6.0, rect.bottom() - g.size().y - 6.0), g.size() + vec2(6.0, 2.0));
                p.rect_filled(r, 3.0, Color32::from_black_alpha(170));
                p.galley(r.min + vec2(3.0, 1.0), g, v.text_color());
                // Not wanted: let it go, so it does not come back every time the project opens.
                if self.restored.is_some() {
                    let br = egui::Rect::from_min_size(egui::pos2(r.left() - 66.0, r.top() - 2.0), vec2(62.0, 18.0));
                    if ui.put(br, egui::Button::new(RichText::new("Let it go").small())).on_hover_text("This playing from last time is not wanted: it will not come back when the project opens again.").clicked() {
                        self.let_go_of_restored();
                    }
                }
            }
        }
        // The times go on top of the playing, on a dark backing, so none hides under a phrase.
        for (x, label) in ago_labels {
            let g = p.layout_no_wrap(label, egui::FontId::proportional(9.0), v.weak_text_color());
            let r = egui::Rect::from_min_size(egui::pos2(x + 2.0, rect.bottom() - g.size().y - 3.0), g.size() + vec2(4.0, 1.0));
            if r.right() < rect.right() - 2.0 {
                p.rect_filled(r, 2.0, Color32::from_black_alpha(150));
                p.galley(r.min + vec2(2.0, 0.5), g, v.weak_text_color());
            }
        }
        // Earlier playing is there: say so, and a way back to now.
        if back > 0.5 {
            let r = egui::Rect::from_min_size(egui::pos2(rect.right() - 92.0, rect.top() + 4.0), vec2(86.0, 18.0));
            if ui.put(r, egui::Button::new(RichText::new("Back to now").small())).on_hover_text("Shows what you play now again.").clicked() {
                self.jam.strip_right = None;
            }
        }
        // Mark a stretch by dragging; click a phrase to mark it.
        if let Some(at) = resp.interact_pointer_pos() {
            let i = i_of(at.x);
            if resp.drag_started() {
                self.jam.drag_from = Some(i);
            }
            if resp.dragged() {
                if let Some(d) = self.jam.drag_from {
                    self.jam.select = Some((d.min(i), d.max(i)));
                }
            }
            if resp.clicked() {
                self.jam.select = self.jam.phrases.iter().find(|p| p.0 <= i && i <= p.1).copied();
            }
        }
        if resp.drag_stopped() {
            self.jam.drag_from = None;
        }
        let about = if view.whole { "the song" } else { "the practice drummer" };
        let mins = (crate::engine::TAPE_SECONDS / 60.0).round();
        resp.on_hover_text(format!("What you played, newest on the right. The newest phrase is lit; K keeps it.\nDrag to mark another stretch, or click a phrase. Scroll sideways to go back up to {mins:.0} minutes.\nPlayed along with {about}, a phrase keeps its tempo."));
    }

    /// An idea's chords, band, takes and tempo fixes: on its card, and in its own tab.
    /// A change to an idea that is not looping would go unheard: loop it, and say how to hear it.
    fn loop_to_hear(&mut self, id: &str) -> &'static str {
        let looping = self.view.as_ref().is_some_and(|v| v.section.as_deref() == Some(id));
        if looping {
            return "";
        }
        self.select(Some(id.to_string()));
        if self.playing { " It loops now, so you hear it." } else { " It loops now: press Space to hear it." }
    }

    pub(super) fn idea_details(&mut self, ui: &mut Ui, view: &View, iv: &IdeaView) {
        let id = iv.idea.section.clone();
        let take = &iv.idea.take;
        let looped = view.section.as_deref() == Some(id.as_str());
        let name = super::song::idea_title(&id);
        let then_loop = looped.then(|| id.clone());
        if let Some(song) = view.song.as_ref().filter(|s| !s.order.is_empty() && !s.order.contains(&id)) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{name} is not in the song yet.")).weak().small());
                let mut order = song.order.clone();
                let at = jam::closing_from(&order);
                let before = order.get(at).map(|x| super::song::section_label(view, x));
                order.insert(at, id.clone());
                let say = match &before {
                    Some(b) => format!("{name} is in the song now, before {b}. Drag it on the Song tab to move it; Undo takes it out."),
                    None => format!("{name} is in the song now, at the end. Drag it on the Song tab to move it; Undo takes it out."),
                };
                if ui.add_enabled(self.busy == 0, egui::Button::new("Put it in the song").small()).clicked() {
                    self.call_with("set_song", json!({ "order": order }), super::Pending { say: Some(say), undo: Some((format!("putting {name} in the song"), None)) });
                }
            });
        }
        // His playing now under chords in another key: say so here too, with the same two ways out.
        let clash = view.song.as_ref().and_then(|song| super::song::take_clashes(view, song).into_iter().find(|c| c.id == id));
        match clash {
            Some(c) => self.clash_line(ui, &c, 1),
            None => {
                if let Some((k, f)) = idea_move(view, iv) {
                    let name = super::song::idea_title(&id);
                    let played = !iv.takes.is_empty();
                    let out = if f.outside.is_empty() { String::new() } else { crate::builder::outside_words(&f.outside) };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("Your other parts are in {k}.")).color(DRAFT).small());
                        let hint = format!(
                            "Moves this idea's chords{} {} (the timing stays), so it sits in {k}.{out} Undo puts it back.",
                            if played { " and your recorded playing" } else { "" },
                            crate::builder::shift_words(f.shift).trim_start_matches("moved ")
                        );
                        if ui.add_enabled(!self.busy(), egui::Button::new(format!("Move to {k}")).small()).on_hover_text(hint).clicked() {
                            self.call_undo(
                                "set_key",
                                serde_json::json!({ "section": id, "semitones": f.shift }),
                                format!(
                                    "{name} {} to sit in {k}{}.{out}",
                                    crate::builder::shift_words(f.shift),
                                    if played { ", your recorded playing with it; its timing is unchanged" } else { "" }
                                ),
                                None,
                            );
                        }
                    });
                }
            }
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Chords").weak());
            if let Some(chords) = self.chords_field(ui, id.clone(), &id, &iv.chords, 310.0, true) {
                let follow = view
                    .song
                    .as_ref()
                    .and_then(|s| s.sections.iter().find(|x| x.id == id))
                    .map(chord_followers)
                    .unwrap_or_else(|| if iv.bass.is_some() { vec!["bass".to_string()] } else { Vec::new() });
                let say = chords_said(&name, &chords, iv.bars, &follow, !iv.takes.is_empty());
                self.call_undo("set_section", json!({"section": id, "chords": chords}), say, then_loop.clone());
            }
        });
        self.chords_note(ui, &id, &id, &iv.chords, iv.bars as u32);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Drummer").weak());
            for (n, g) in iv.idea.band.grooves.iter().enumerate() {
                let on = iv.groove.as_deref() == Some(g.id.as_str());
                let (mut chip, hint) = iv.groove_words.get(n).cloned().unwrap_or_else(|| (format!("{} {}", style_name(g.style.split('/').next().unwrap_or("groove")), n + 1), format!("A real drummer's take, recorded at {:.0} bpm.", g.bpm)));
                if chip.is_empty() {
                    if !on {
                        continue;
                    }
                    chip = format!("{} {}", style_name(g.style.split('/').next().unwrap_or("groove")), n + 1);
                }
                if ui.selectable_label(on, chip.as_str()).on_hover_text(hint).clicked() && !on {
                    let hear = self.loop_to_hear(&id);
                    self.call_undo("set_drums", json!({"section": id, "groove": g.id}), format!("{name}: the drummer now plays \"{chip}\".{hear}"), then_loop.clone());
                }
            }
            if iv.own_drums {
                let _ = ui.selectable_label(true, "your own").on_hover_text("A drum part changed by hand or by your agent. The Drums tab shows it. Pick another drummer here to replace it.");
            }
            let has_drums = iv.groove.is_some() || iv.own_drums;
            if ui.selectable_label(!has_drums, "none").clicked() && has_drums {
                self.call_undo("remove_from_song", json!({"section": id, "part": "drums"}), format!("{name}: no drummer."), then_loop.clone());
            }
        });
        if iv.idea.lane != "bass" {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Bass").weak());
                // Always in the same order, whichever was suggested first.
                let mut styles: Vec<_> = iv.idea.band.bass.iter().collect();
                styles.sort_by(|a, b| a.label.cmp(&b.label));
                for b in styles {
                    let on = iv.bass.as_deref() == Some(b.name.as_str());
                    if ui.selectable_label(on, short(&b.label)).on_hover_text(format!("{}. {}", b.label, b.why)).clicked() && !on {
                        let hear = self.loop_to_hear(&id);
                        self.call_undo("set_bass", json!({"section": id, "style": b.name, "follow_kick": false, "notes": []}), format!("{name}: the bass now plays \"{}\".{hear}", short(&b.label)), then_loop.clone());
                    }
                }
                if iv.own_bass {
                    let _ = ui.selectable_label(true, "written out").on_hover_text("A bass line written note by note, by your agent. Pick a style here to replace it.");
                }
                let has_bass = iv.bass.is_some() || iv.own_bass;
                if ui.selectable_label(!has_bass, "none").clicked() && has_bass {
                    self.call_undo("remove_from_song", json!({"section": id, "part": "bass"}), format!("{name}: no bass player."), then_loop.clone());
                }
            });
        }
        // What you played, one row each; a part added on top can be taken off again.
        if !iv.takes.is_empty() {
            for (n, (lane, take_id, len)) in iv.takes.iter().enumerate() {
                ui.horizontal(|ui| {
                    let sung = lane == "voice";
                    ui.label(RichText::new(if n == 0 { if sung { "You sang".to_string() } else { "You played".to_string() } } else { "On top".to_string() }).weak());
                    ui.label(RichText::new(if sung && n == 0 { "a voice line" } else { lane.as_str() }).color(crate::widgets::target_colour(lane)));
                    let bars = if (len - len.round()).abs() < 0.05 { format!("{:.0}", len) } else { format!("{:.1}", len) };
                    ui.label(RichText::new(format!("{} bar{}", bars, if (len - 1.0).abs() < 0.05 { "" } else { "s" })).weak().small());
                    if n > 0 && ui.small_button("Take off").on_hover_text("Removes this part from the idea. Undo brings it back.").clicked() {
                        self.call_undo("remove_from_song", json!({"section": id, "take": take_id}), format!("{name}: the {lane} part on top is taken off."), then_loop.clone());
                    }
                });
            }
        }
        // Keeping again starts from the first take alone, so it is only
        // offered while nothing has been added on top (and says why otherwise).
        let notes: String = {
            let mut notes = Vec::new();
            if take.tightened {
                notes.push(if take.moved_ms.0 < 15.0 { "timing tidied a little" } else { "timing tidied" });
            }
            // When the chords leave the key unclear, the card says so already.
            if take.key_sure < 0.5 && key_settles(&iv.chords, &crate::builder::idea_key(&iv.chords, &take.key)) {
                notes.push("key is a guess");
            }
            notes.join(" · ")
        };
        if iv.takes.len() > 1 {
            let _ = ui
                .add_enabled(false, egui::Button::new("Tempo wrong?").small())
                .on_disabled_hover_text("Take off the parts on top first: reading the tempo again starts from your first take.");
        }
        if iv.takes.len() <= 1 {
            ui.horizontal_wrapped(|ui| {
                let now = iv.tempo as f64;
                let mut pick: Option<f64> = None;
                ui.menu_button("Tempo wrong?", |ui| {
                    ui.label(RichText::new(format!("It was read as {now:.0} bpm. Keep it at:")).weak().small());
                    let mut offered: Vec<f64> = Vec::new();
                    for (words, f) in [("Half as fast", 0.5), ("Two thirds as fast", 2.0 / 3.0), ("One and a half times as fast", 1.5), ("Twice as fast", 2.0)] {
                        let t = now * f;
                        if (40.0..=240.0).contains(&t) {
                            offered.push(t);
                            if ui.button(format!("{words}: {t:.0} bpm")).clicked() {
                                pick = Some(t);
                                ui.close();
                            }
                        }
                    }
                    for t in &take.other_tempos {
                        if offered.iter().all(|o| (o / t - 1.0).abs() > 0.04) && (t / now - 1.0).abs() > 0.04 {
                            if ui.button(format!("Another reading: {t:.0} bpm")).clicked() {
                                pick = Some(*t);
                                ui.close();
                            }
                        }
                    }
                    ui.separator();
                    let typed_key = egui::Id::new(("tempo-of-my-own", id.as_str()));
                    let mut typed: f64 = ui.data(|d| d.get_temp(typed_key)).unwrap_or(now);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Or set it:").weak().small());
                        let r = ui.add(egui::DragValue::new(&mut typed).update_while_editing(false).range(40.0..=240.0).speed(0.4).fixed_decimals(0).suffix(" bpm"));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, "My tempo"));
                        if ui.button("Keep at this tempo").clicked() {
                            pick = Some(typed);
                            ui.close();
                        }
                    });
                    ui.data_mut(|d| d.insert_temp(typed_key, typed));
                })
                .response
                .on_hover_text("Reading a tempo from playing alone often lands on half or double. Playing along with the drummer avoids this.");
                // The other likely tempos, in plain sight.
                // Only the usual misreadings show as buttons (half, double, two thirds, one and a half, or the
                // drummer's tempo, which comes first in the list); the rest stay in the menu.
                // Half and double come first (the usual misreading), using the reading itself when one is close;
                // then the first other reading (the drummer's tempo after a keep at the player's own tempo).
                let near = |t: f64| take.other_tempos.iter().copied().find(|o| (o / t - 1.0).abs() < 0.05);
                let mut others: Vec<f64> = Vec::new();
                for r in [0.5, 2.0] {
                    let t = near(now * r).unwrap_or((now * r).round());
                    if (40.0..=240.0).contains(&t) {
                        others.push(t);
                    }
                }
                // The loop's tempo (kept at the player's own tempo over a loop) is offered apart, below.
                let loop_bpm = take.loop_bpm.filter(|l| (l / now - 1.0).abs() > 0.04);
                if let Some(first) = take.other_tempos.first().copied() {
                    // Only a likely misreading: two thirds or one and a half (a triplet feel read the other way).
                    let ratio = first / now;
                    let likely = [2.0 / 3.0, 1.5].iter().any(|r| (ratio / r - 1.0).abs() < 0.04);
                    if likely && (40.0..=240.0).contains(&first) && others.iter().all(|o| (o / first - 1.0).abs() > 0.04) && loop_bpm.is_none_or(|l| (l / first - 1.0).abs() > 0.04) {
                        others.push(first);
                    }
                }
                others.retain(|o| loop_bpm.is_none_or(|l| (l / o - 1.0).abs() > 0.04));
                if take.with_drummer {
                    others.clear();
                }
                if !others.is_empty() {
                    ui.label(RichText::new("maybe").weak().small());
                    for t in others {
                        if ui.small_button(format!("{t:.0} bpm")).on_hover_text(format!("Keeps the same playing again at {t:.0} bpm. Your chords, drummer and bass stay.")).clicked() {
                            pick = Some(t);
                        }
                    }
                }
                if let Some(l) = loop_bpm {
                    ui.separator();
                    if ui.small_button(format!("Match the loop: {l:.0}")).on_hover_text(format!("Keeps the same playing again at the loop's {l:.0} bpm. Your chords, drummer and bass stay.")).clicked() {
                        pick = Some(l);
                    }
                }
                if let Some(t) = pick {
                    self.rekeep(&id, Some(t), true);
                }
                if let Some((n, of)) = take.pass {
                    ui.label(RichText::new(format!("try {n} of {of}")).weak()).on_hover_text("You played it several times; the cleanest try was kept.");
                    if ui.small_button("Keep all").clicked() {
                        self.rekeep(&id, None, false);
                    }
                }
                if !notes.is_empty() {
                    // One line: cut short when the row is full (all of it shows on hover).
                    ui.add(egui::Label::new(RichText::new(&notes).small().weak()).truncate()).on_hover_text(notes.as_str());
                }
            });
        } else if !notes.is_empty() {
            ui.label(RichText::new(&notes).small().weak());
        }
    }

    /// Three ideas or more: one line each, in a list that never moves, and the chosen one in full.
    /// The chosen one is the newest kept, or the one that starts looping, or the one clicked.
    fn idea_list(&mut self, ui: &mut Ui, view: &View) {
        let is_idea = |id: &str| view.ideas.iter().any(|i| i.idea.section == id);
        if view.section != self.jam.loop_seen {
            self.jam.loop_seen = view.section.clone();
            if let Some(s) = view.section.as_deref().filter(|s| is_idea(s)) {
                self.jam.focus = Some(s.to_string());
            }
        }
        if let Some(r) = self.jam.reveal.as_deref().filter(|r| is_idea(r)) {
            self.jam.focus = Some(r.to_string());
        }
        let focus = self
            .jam
            .focus
            .clone()
            .filter(|f| is_idea(f))
            .or_else(|| view.section.clone().filter(|s| is_idea(s)))
            .or_else(|| view.ideas.last().map(|i| i.idea.section.clone()))
            .unwrap_or_default();
        let list_w = 260.0;
        let wide = ui.available_width() >= list_w + CARD_W + 40.0;
        let rows = |me: &mut Self, ui: &mut Ui, w: f32| {
            for iv in &view.ideas {
                me.idea_row(ui, view, iv, iv.idea.section == focus, w);
            }
        };
        let Some(iv) = view.ideas.iter().find(|i| i.idea.section == focus) else { return };
        if wide {
            ui.horizontal_top(|ui| {
                let h = ui.available_height();
                ui.allocate_ui_with_layout(vec2(list_w, h), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::ScrollArea::vertical().id_salt("idea-list").auto_shrink([false, false]).show(ui, |ui| rows(self, ui, list_w - 14.0));
                });
                egui::ScrollArea::vertical().id_salt("idea-full").auto_shrink([false, false]).show(ui, |ui| self.idea_card(ui, view, iv));
            });
        } else {
            let h = (ui.available_height() * 0.38).max(80.0);
            egui::ScrollArea::vertical().id_salt("idea-list").max_height(h).auto_shrink([false, true]).show(ui, |ui| rows(self, ui, ui.available_width() - 14.0));
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt("idea-full").auto_shrink([false, false]).show(ui, |ui| self.idea_card(ui, view, iv));
        }
    }

    /// One idea on one line: its name (click to see it in full), Loop, its length and its chords.
    fn idea_row(&mut self, ui: &mut Ui, view: &View, iv: &IdeaView, focused: bool, width: f32) {
        let id = iv.idea.section.clone();
        let looped = view.section.as_deref() == Some(id.as_str());
        let v = ui.visuals().clone();
        let fill = if focused { v.selection.bg_fill.gamma_multiply(0.3) } else { v.faint_bg_color };
        let edge = if looped { Stroke::new(1.5, BRAND) } else { Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color) };
        let row = egui::Frame::group(ui.style()).fill(fill).stroke(edge).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                let title = ui.add(egui::Label::new(RichText::new(super::song::idea_title(&id)).strong().color(BRAND)).sense(egui::Sense::click()));
                if title.on_hover_text("Shows this idea in full beside the list.").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.jam.focus = Some(id.clone());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let b = ui.add(egui::Button::new(if looped { "Looping" } else { "Loop" }).selected(looped).small());
                    if b.on_hover_text(if looped { "Play goes round this idea. Click to play the song on through." } else { "Play goes round this idea." }).clicked() {
                        self.jam.focus = Some(id.clone());
                        self.toggle_loop(&id);
                        if !looped {
                            let title = self.part_name(&id);
                            if self.preparing() {
                                self.play_when_ready = true;
                                self.say(format!("Looping {title}. It plays as soon as the sounds are ready."), false);
                            } else {
                                if !self.playing {
                                    self.toggle_play();
                                }
                                self.say(format!("Looping {title}. Press Looping to play the song on through."), false);
                            }
                        }
                    }
                    let chords = if iv.chords.trim().is_empty() { "no chords yet".to_string() } else { iv.chords.replace(" . ", " ").replace('.', "") };
                    let line = format!("{} bars · {:.0} bpm · {}", iv.bars, iv.tempo, chords);
                    let l = ui.add(egui::Label::new(RichText::new(line).weak().small()).truncate().sense(egui::Sense::click()));
                    if l.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.jam.focus = Some(id.clone());
                    }
                });
            });
        });
        // Anywhere else on the row shows it too.
        let rr = ui.interact(row.response.rect, egui::Id::new(("idea-row", id.as_str())), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if rr.double_clicked() {
            self.open_section(&id);
        } else if rr.clicked() {
            self.jam.focus = Some(id.clone());
        }
        self.idea_menu(&rr, &id, looped);
    }

    /// Right-click on an idea: loop it, open it, take it out (Delete does that too).
    fn idea_menu(&mut self, r: &egui::Response, id: &str, looped: bool) {
        r.context_menu(|ui| {
            if ui.button(if looped { "Stop looping it" } else { "Loop it" }).clicked() {
                ui.close();
                self.toggle_loop(id);
            }
            if ui.button("Open it").on_hover_text("In its own tab, for finer work.").clicked() {
                ui.close();
                self.open_section(id);
            }
            if ui.button("Take it out  (Delete)").on_hover_text("Undo brings it back.").clicked() {
                ui.close();
                self.discard_idea(id);
            }
        });
    }

    /// Takes an idea out of the song, undoably.
    fn discard_idea(&mut self, id: &str) {
        let looped = self.view.as_ref().and_then(|v| v.section.clone()).as_deref() == Some(id);
        if looped {
            self.select(None);
        }
        let name = super::song::idea_title(id);
        self.call_undo("remove_from_song", json!({"section": id}), format!("Took {name} out. Undo brings it back."), looped.then(|| id.to_string()));
        if self.jam.focus.as_deref() == Some(id) {
            self.jam.focus = None;
        }
    }

    fn idea_card(&mut self, ui: &mut Ui, view: &View, iv: &IdeaView) {
        let id = iv.idea.section.clone();
        let take = &iv.idea.take;
        let looped = view.section.as_deref() == Some(id.as_str());
        let edge = if looped { BRAND } else { ui.visuals().widgets.noninteractive.bg_stroke.color };
        let _name = super::song::idea_title(&id);
        let card = egui::Frame::group(ui.style()).stroke(Stroke::new(if looped { 1.5 } else { 1.0 }, edge)).show(ui, |ui| {
            ui.set_width(CARD_W);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let title = ui.add(egui::Label::new(RichText::new(super::song::idea_title(&id)).strong().color(BRAND)).sense(egui::Sense::click()));
                    let title = title.on_hover_text("Click to loop this idea; double-click to open it in its own tab. Right-click for more.").on_hover_cursor(egui::CursorIcon::PointingHand);
                    if title.double_clicked() {
                        self.open_section(&id);
                    } else if title.clicked() {
                        self.toggle_loop(&id);
                    }
                    self.idea_menu(&title, &id, looped);
                    // A key that differs from the other ideas' is shown in another colour, with a word on hover.
                    // Keys are read from the chords (an E-minor riff that ends on E major is still in E minor).
                    let my_key = crate::builder::idea_key(&iv.chords, &take.key);
                    // Judged against the same key as the Song tab, so the two never point opposite ways.
                    let main: Option<String> = match view.song.as_deref() {
                        Some(sv) if sv.order.iter().any(|o| o == &id) => {
                            let (_, main, judge) = super::song::song_key_parts(view, sv);
                            main.filter(|_| judge).map(|m| m.1)
                        }
                        _ => {
                            let mut keys: Vec<String> = view.ideas.iter().filter(|o| o.idea.section != id).map(|o| crate::builder::idea_key(&o.chords, &o.idea.take.key)).collect();
                            keys.sort();
                            keys.chunk_by(|a, b| a == b).max_by_key(|c| c.len()).map(|c| c[0].clone())
                        }
                    };
                    let odd = main.as_deref().filter(|k| !crate::builder::sits_with(&iv.chords, &my_key, k));
                    ui.label(format!("{} bar{} · {:.0} bpm ·", iv.bars, if iv.bars == 1 { "" } else { "s" }, iv.tempo));
                    match odd {
                        Some(k) => {
                            ui.label(RichText::new(&my_key).color(DRAFT)).on_hover_text(format!(
                                "Your other ideas are in {k}. They can still go in one song (the band follows each idea's own chords), but going from one to the other will change key."
                            ));
                        }
                        None if !key_settles(&iv.chords, &my_key) => {
                            ui.label("key unclear").on_hover_text(format!(
                                "The chords ({}) do not settle in one key: some of them belong to another. {my_key} is the closest guess.",
                                iv.chords.split('|').map(str::trim).filter(|c| !c.is_empty()).collect::<Vec<_>>().join(", ")
                            ));
                        }
                        None => {
                            ui.label(&my_key);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(if looped { "Looping" } else { "Loop" }).selected(looped)).on_hover_text(if looped { "Play goes round this idea. Click to play the song on through." } else { "Play goes round this idea, so you can play over it and keep a part on top." }).clicked() {
                            self.toggle_loop(&id);
                            if !looped {
                                let title = self.part_name(&id);
                                // Loop means "let me hear it": start playing if it was stopped, or as soon
                                // as the sounds are ready right after opening.
                                if self.preparing() {
                                    self.play_when_ready = true;
                                    self.say(format!("Looping {title}. It plays as soon as the sounds are ready."), false);
                                } else {
                                    if !self.playing {
                                        self.toggle_play();
                                    }
                                    self.say(format!("Looping {title}. Press Looping to play the song on through."), false);
                                }
                            }
                        }
                    });
                });
                self.idea_details(ui, view, iv);
            });
        });
        // A freshly kept idea is brought into view.
        if self.jam.reveal.as_deref() == Some(id.as_str()) {
            self.jam.reveal = None;
            ui.scroll_to_rect(card.response.rect, Some(egui::Align::TOP));
        }
    }

    fn rekeep(&mut self, section: &str, bpm: Option<f64>, best_pass: bool) {
        if self.builder.jobs.send(Job::Rekeep { section: section.to_string(), bpm, best_pass }).is_ok() {
            self.busy += 1;
            self.jam.keeping = true;
            self.jam.chords.remove(section);
            self.say("Keeping that again…", false);
        }
    }
}

/// A bass style's name, short enough for a chip: "Half-time: long root on 1…"
/// becomes "Half-time". The Jam card and the part panel both use it.
pub(crate) fn bass_name(label: &str) -> &str {
    short(label)
}

fn short(label: &str) -> &str {
    let l = label.split(':').next().unwrap_or(label).trim();
    if l.len() > 18 { l.split(" on ").next().unwrap_or(l).trim() } else { l }
}

/// The first word in a row of chords that is not a chord, if any.
/// Bars are separated by |; % repeats the bar before.
/// Whether the project has no ideas kept from the person's playing.
/// The parts that play a part's chords for it: lanes playing a pattern or a bass style.
pub(crate) fn chord_followers(sec: &crate::builder::SecView) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in &sec.play {
        if p.written.is_empty() && (p.pattern.is_some() || p.lane == "bass") {
            if !out.contains(&p.lane) {
                out.push(p.lane.clone());
            }
        }
    }
    out
}

/// What a chord change means, in one status line: who plays the new chords, that recorded playing
/// stays as it was, and whether the number of chords fits the part's length.
pub(crate) fn chords_said(name: &str, chords: &str, bars: u32, follow: &[String], takes: bool) -> String {
    let list = super::song::chord_bars(chords);
    let n = list.len() as u32;
    let mut s = format!("{name}: the chords are now \"{chords}\".");
    match follow.len() {
        0 if takes => {}
        0 => s.push_str(" Nothing plays them yet: add a bass or keys part, or play them yourself."),
        1 => s.push_str(&format!(" The {} {} them.", follow[0], if follow[0] == "keys" { "follow" } else { "follows" })),
        _ => {
            let (last, rest) = follow.split_last().unwrap();
            s.push_str(&format!(" The {} and {} follow them.", rest.join(", "), last));
        }
    }
    let _ = takes;
    if bars > 0 && n > bars {
        s.push_str(&format!(" Only {bars} of the {n} fit in its {bars} bars."));
    } else if n > 0 && n < bars {
        if bars % n == 0 {
            s.push_str(&format!(" They repeat over its {bars} bars."));
        } else {
            let last = &list[((bars - 1) % n) as usize];
            s.push_str(&format!(" They repeat over its {bars} bars, so the last bar plays {last}."));
        }
    }
    s
}


/// What an empty Chords field shows.
pub(crate) const CHORD_HINT: &str = "Em A7 C5 ...  | between bars, . rings on, % repeats";
/// Shown under a Chords field while it is being typed in.
pub(crate) const CHORD_HELP: &str = "A word is a bar; put | between bars when a bar has two chords. . lets a chord ring on, % repeats the bar before. Enter puts them in.";

/// Why typed chords were refused, the same words everywhere.
pub(crate) fn chord_refusal(word: &str) -> String {
    if word == "%" {
        "Nothing changed: % repeats the bar before, and there is no bar before it here. Type a chord first, like \"C | %\".".to_string()
    } else {
        format!("Nothing changed: \"{word}\" is not a chord I can read. Names like G, Am7, C6, E5 or Bb/D work; | marks bars, . lets a chord ring on, % repeats a bar.")
    }
}

impl St {
    /// One Chords field, read and checked the same way wherever chords are typed (an idea's card, a part's
    /// panel): words without | are a bar each, . rings on, % repeats. Returns the new chords when the person
    /// put in readable ones that differ from `current`. A refused entry stays, selected, so typing again
    /// replaces it; it is not put in, and nothing else changes.
    pub(crate) fn chords_field(&mut self, ui: &mut Ui, key: String, id: &str, current: &str, width: f32, rows: bool) -> Option<String> {
        let busy = self.busy > 0;
        let bad_key = egui::Id::new(("chords-unreadable", id));
        let refused_key = egui::Id::new(("chords-refused", id));
        let sent_key = egui::Id::new(("chords-sent", id));
        let focus_key = egui::Id::new(("chords-focus", id));
        let mut bad: Option<String> = ui.data(|d| d.get_temp(bad_key));
        let refused: Option<String> = ui.data(|d| d.get_temp(refused_key));
        let mut sent: Option<String> = ui.data(|d| d.get_temp(sent_key));
        let spelled = crate::widgets::spell_out(current);
        let current = spelled.as_str();
        if sent.as_deref().is_some_and(|s| crate::widgets::spell_out(s) == current) {
            ui.data_mut(|d| d.remove::<String>(sent_key));
            sent = None;
        }
        let mut text = self.jam.chords.get(&key).cloned().unwrap_or_else(|| current.to_string());
        let edit = if rows { egui::TextEdit::multiline(&mut text).desired_rows(1).return_key(None) } else { egui::TextEdit::singleline(&mut text) };
        let r = ui.add(edit.hint_text(CHORD_HINT).desired_width(width));
        crate::widgets::select_all_on_focus(ui.ctx(), &r, &text);
        if text.contains('\n') {
            text = text.replace('\n', " ").split_whitespace().collect::<Vec<_>>().join(" ");
            r.surrender_focus();
        }
        let edited_key = egui::Id::new(("chords-edited", id));
        let enter = r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if enter {
            r.surrender_focus();
        }
        if r.changed() || enter {
            ui.data_mut(|d| d.insert_temp(edited_key, true));
        }
        let focused = r.has_focus();
        ui.data_mut(|d| d.insert_temp(focus_key, focused));
        let mut out = None;
        if r.lost_focus() {
            let edited: bool = ui.data_mut(|d| d.remove_temp::<bool>(edited_key)).unwrap_or(false);
            text = crate::widgets::chords_by_bar(&text);
            if crate::widgets::spell_out(&text) == current {
                if bad.take().is_some() {
                    self.say("The chords stay as they were.", false);
                } else if edited {
                    self.say("Those are already the chords, so nothing changed.", false);
                }
            } else if refused.as_deref() == Some(text.as_str()) {
                // Left with the refused entry still in it: it stays, red, until it is fixed or put back.
            } else if sent.as_deref() != Some(text.as_str()) {
                match unreadable_chord(&text) {
                    Some(word) => {
                        self.say(chord_refusal(&word), true);
                        bad = Some(word);
                        ui.data_mut(|d| d.insert_temp(refused_key, text.clone()));
                        r.request_focus();
                        crate::widgets::select_all(ui.ctx(), r.id, &text);
                    }
                    None => {
                        bad = None;
                        ui.data_mut(|d| d.insert_temp(sent_key, text.clone()));
                        out = Some(text.clone());
                    }
                }
            }
        } else if !r.has_focus() && !busy && bad.is_none() && sent.is_none() {
            text = current.to_string();
        }
        match &bad {
            Some(b) => {
                ui.data_mut(|d| d.insert_temp(bad_key, b.clone()));
            }
            None => ui.data_mut(|d| {
                d.remove::<String>(bad_key);
                d.remove::<String>(refused_key);
            }),
        }
        self.jam.chords.insert(key, text);
        out
    }

    /// Under a Chords field: the refusal in red with a way back, or how to type them while typing.
    pub(crate) fn chords_note(&mut self, ui: &mut Ui, key: &str, id: &str, current: &str, bars: u32) {
        let bad: Option<String> = ui.data(|d| d.get_temp(egui::Id::new(("chords-unreadable", id))));
        let focused: bool = ui.data(|d| d.get_temp(egui::Id::new(("chords-focus", id)))).unwrap_or(false);
        if let Some(word) = bad {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("\"{word}\" is not a chord I can read, so nothing changed.")).small().color(crate::widgets::BAD));
                if ui.small_button("Put the old chords back").clicked() {
                    self.jam.chords.insert(key.to_string(), current.to_string());
                    ui.data_mut(|d| {
                        d.remove::<String>(egui::Id::new(("chords-unreadable", id)));
                        d.remove::<String>(egui::Id::new(("chords-refused", id)));
                    });
                    self.say("The chords stay as they were.", false);
                }
            });
        } else if focused {
            ui.label(RichText::new(CHORD_HELP).small().weak());
        } else {
            // More chords than bars: one click makes room for all of them.
            let n = super::song::chord_bars(current).len() as u32;
            if bars > 0 && n > bars {
                let name = self.part_name(id);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("Only {bars} of the {n} chords play.")).small().color(crate::widgets::DRAFT));
                    if ui.small_button(format!("Make it {n} bars")).on_hover_text("Lengthens the part so every chord gets its bar. Undo puts it back.").clicked() {
                        self.call_undo("set_section", json!({"section": id, "bars": n}), format!("{name} is {n} bars now, so all its chords play."), None);
                    }
                });
            }
        }
    }
}

pub(crate) fn unreadable_chord(chords: &str) -> Option<String> {
    for bar in chords.split('|') {
        for word in bar.split_whitespace() {
            if matches!(word, "%" | "-" | "." | "/") {
                continue;
            }
            if song::theory::parse_chord(word).is_err() {
                return Some(word.to_string());
            }
        }
    }
    None
}

/// A groove style as a person would write it.
pub(crate) fn style_name(style: &str) -> String {
    match style {
        "neworleans" => "New Orleans".to_string(),
        "hiphop" => "hip hop".to_string(),
        "dance" => "dance".to_string(),
        "afrocuban" => "Afro-Cuban".to_string(),
        "afrobeat" => "afrobeat".to_string(),
        "highlife" => "highlife".to_string(),
        "middleeastern" => "Middle Eastern".to_string(),
        other => other.to_string(),
    }
}

impl St {
    /// On a project with nothing in it yet: the finished examples, one click away.
    /// An empty project: the three steps, with the first two as big buttons.
    fn start_area(&mut self, ui: &mut egui::Ui, view: &View) {
        let live = self.listening();
        let has_tape = self.remote.tape.available().1 > self.remote.tape.available().0;
        // A short window gets smaller buttons, so all three steps stay in sight.
        let tight = ui.available_height() < 330.0;
        let (bh, gap, size) = if tight { (34.0, 4.0, 17.0) } else { (44.0, 6.0, 20.0) };
        ui.add_space(if tight { 4.0 } else { 10.0 });
        ui.vertical_centered(|ui| {
            let big = |text: &str, on: bool| {
                let t = RichText::new(text).size(size);
                if on {
                    egui::Button::new(t.color(egui::Color32::from_gray(20))).fill(crate::widgets::BRAND).min_size(egui::vec2(240.0, bh))
                } else {
                    egui::Button::new(t).min_size(egui::vec2(240.0, bh))
                }
            };
            let title = if !live {
                "Catch an idea"
            } else if has_tape {
                "Listening. When a phrase comes out well, press K."
            } else {
                "Listening. Play something."
            };
            ui.label(RichText::new(title).size(if tight { 18.0 } else { 22.0 }));
            ui.add_space(gap + 4.0);
            // 1. Listen.
            if !live {
                if ui.add(big("1.  Listen", true)).on_hover_text("SuperJam hears your guitar or microphone and remembers the last ten minutes. macOS asks for microphone permission the first time.").clicked() {
                    self.listen_switch(true);
                }
            } else if ui.add(big("1.  Listening", false).selected(true)).on_hover_text("Click to stop listening.").clicked() {
                self.listen_switch(false);
            }
            ui.add_space(gap);
            // 2. Play, with or without the drummer.
            let drummer = if self.playing { "2.  Stop the drummer" } else { "2.  Play with a drummer" };
            let style = view.practice_style.as_deref().map(crate::ui::style_word).unwrap_or_else(|| "rock".to_string());
            if ui.add(big(drummer, false).selected(self.playing)).on_hover_text(format!("A real drummer's {style} groove at {:.0} bpm. Change the tempo in the top bar and the style with Band plays above. Or play on your own: that works too.", view.bpm)).clicked() {
                self.toggle_play();
                if !self.preparing() {
                    self.say(if self.playing { format!("The drummer plays {style} at {:.0} bpm. Play along, then press K.", view.bpm) } else { "The drummer stopped.".to_string() }, false);
                }
            }
            ui.add_space(gap);
            // 3. Keep: the one Keep button is the orange one at the top right, here and after the first idea,
            // so this step only points at it.
            let can = has_tape && self.has_new_playing();
            let three = RichText::new("3.  Press K, or Keep it at the top right").size(size - 3.0);
            ui.label(if can { three.strong() } else { three.weak() });
            ui.add_space(gap + 2.0);
            ui.label(RichText::new("No record button: the last ten minutes you play are kept.").weak());
        });
    }

    fn demo_row(&mut self, ui: &mut egui::Ui) {
        // Only for projects in the project list; a folder opened by hand (tests, `--session`) shows none.
        if self.project.parent() != Some(sj::session::projects_dir().as_path()) {
            return;
        }
        if self.jam.demos.is_none() {
            let list = sj::session::projects().into_iter().filter(|p| p.name.starts_with("Demo - ") && p.dir != self.project).map(|p| (p.name.trim_start_matches("Demo - ").to_string(), p.dir)).collect();
            self.jam.demos = Some(list);
        }
        let demos = self.jam.demos.clone().unwrap_or_default();
        if demos.is_empty() {
            return;
        }
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Or look at a finished song first:").weak());
            for (name, dir) in demos {
                if ui.button(&name).on_hover_text("Opens this example project. Your own project stays as it is; come back to it through the project's name, top left.").clicked() {
                    self.want_project = Some(dir);
                }
            }
        });
    }
}

/// True when a part already has a recorded take on that lane.
pub(crate) fn section_has_take(view: &crate::builder::View, sec: &str, lane: &str) -> bool {
    if let Some(iv) = view.ideas.iter().find(|i| i.idea.section == sec) {
        return iv.takes.iter().any(|t| t.0 == lane);
    }
    view.song.as_ref().is_some_and(|sv| sv.takes.iter().zip(sv.take_ids.iter()).any(|(t, (s, _))| s == sec && t.0 == lane))
}

/// The key the rest of the song is in and the move that puts this idea in it, when the idea is not in it and
/// a move really lands it there (judged the same way as the Song tab, so the two never disagree).
fn idea_move(view: &View, iv: &IdeaView) -> Option<(String, crate::builder::KeyFit)> {
    let id = &iv.idea.section;
    let my_key = crate::builder::idea_key(&iv.chords, &iv.idea.take.key);
    let main: String = match view.song.as_deref() {
        Some(sv) if sv.order.iter().any(|o| o == id) => {
            let (_, main, judge) = super::song::song_key_parts(view, sv);
            main.filter(|_| judge).map(|m| m.1)
        }
        _ => {
            let mut keys: Vec<String> = view.ideas.iter().filter(|o| &o.idea.section != id).map(|o| crate::builder::idea_key(&o.chords, &o.idea.take.key)).collect();
            keys.sort();
            keys.chunk_by(|a, b| a == b).max_by_key(|c| c.len()).map(|c| c[0].clone())
        }
    }?;
    if crate::builder::sits_with(&iv.chords, &my_key, &main) {
        return None;
    }
    let f = crate::builder::key_fit(&iv.chords, &main).filter(|f| f.shift != 0 && f.outside.len() <= 1)?;
    Some((main, f))
}

/// True when the sound has real playing in it: at least a second, in all, of tenth-of-a-second stretches
/// loud enough to be an instrument or a voice. Room noise, a knock or a cable touch does not count, so a
/// project nobody played in never says it has playing left over.
pub(crate) fn sounds_like_playing(x: &[f32], rate: u32) -> bool {
    let w = (rate as usize / 10).max(1);
    let loud = x.chunks(w).filter(|c| c.len() == w && (c.iter().map(|v| v * v).sum::<f32>() / w as f32).sqrt() >= 0.03).count();
    loud >= 10
}

#[cfg(test)]
mod playing_tests {
    use super::sounds_like_playing;

    #[test]
    fn a_knock_in_room_noise_is_not_playing() {
        let rate = 48000;
        let mut x: Vec<f32> = (0..rate * 9).map(|i| 0.001 * ((i * 7919 % 13) as f32 - 6.0) / 6.0).collect();
        for v in &mut x[rate * 3..rate * 3 + rate / 5] {
            *v = 0.25;
        }
        assert!(!sounds_like_playing(&x, rate as u32));
        // Two seconds of a strummed chord is.
        for (i, v) in x[rate * 5..rate * 7].iter_mut().enumerate() {
            *v = 0.2 * (i as f32 * 0.05).sin();
        }
        assert!(sounds_like_playing(&x, rate as u32));
    }
}

/// True the first time playing saved in `file` is brought back; false ever after, so "still had playing
/// you did not keep" is said once per saved take and not on every opening (the file keeps its first date
/// when it is saved again with the same playing in it). Remembered in the tape folder.
pub(crate) fn first_time_back(project: &std::path::Path, file: &std::path::Path) -> bool {
    let Some(stem) = file.file_stem().and_then(|s| s.to_str()) else { return true };
    let list = super::tape_dir(project).join("said.txt");
    let said = std::fs::read_to_string(&list).unwrap_or_default();
    if said.lines().any(|l| l.trim() == stem) {
        return false;
    }
    // The last few are enough: older takes are gone from the folder.
    let mut keep: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
    let skip = keep.len().saturating_sub(19);
    keep.drain(..skip);
    keep.push(stem);
    let _ = std::fs::create_dir_all(super::tape_dir(project));
    let _ = std::fs::write(&list, keep.join("\n") + "\n");
    true
}

#[cfg(test)]
mod said_tests {
    #[test]
    fn leftover_playing_is_announced_once() {
        let dir = std::env::temp_dir().join(format!("sj-said-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let take = super::super::tape_dir(&dir).join("1700000000000.wav");
        assert!(super::first_time_back(&dir, &take));
        assert!(!super::first_time_back(&dir, &take));
        let other = super::super::tape_dir(&dir).join("1700000099000.wav");
        assert!(super::first_time_back(&dir, &other));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Whether `key` is a fair name for these chords: every chord sits in it, or the chords start or end on its
/// home chord. "E | A | D | G" read as D major is neither (E major is not in D, and it neither starts nor ends on
/// D), so the card says the key is unclear and not something the chords contradict.
pub(crate) fn key_settles(chords: &str, key: &str) -> bool {
    let Some(sig) = crate::builder::key_sig(key) else { return true };
    let minor = key.split_whitespace().nth(1).is_some_and(|m| m.starts_with("min"));
    let tonic = if minor { (sig + 9) % 12 } else { sig };
    let list: Vec<song::theory::Chord> = chords.split(|c: char| c.is_whitespace() || c == '|').filter(|w| !matches!(*w, "" | "%" | "." | "-" | "/")).filter_map(|w| song::theory::parse_chord(w).ok()).collect();
    let (Some(first), Some(last)) = (list.first(), list.last()) else { return true };
    let inside = |c: &song::theory::Chord| c.pcs().iter().all(|p| [0u8, 2, 4, 5, 7, 9, 11].contains(&((p % 12 + 12 - sig) % 12)));
    list.iter().all(inside) || first.root % 12 == tonic || last.root % 12 == tonic
}

#[cfg(test)]
mod key_tests {
    use super::key_settles;

    #[test]
    fn chords_that_contradict_the_key_make_it_unclear() {
        assert!(!key_settles("E | A | D | G", "D major"));
        assert!(key_settles("Am | F | C | G", "C major"));
        assert!(key_settles("Em | C | G | D", "E minor"));
        // A borrowed chord is fine when the chords come home.
        assert!(key_settles("C | Bb | F | C", "C major"));
    }
}
