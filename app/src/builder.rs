//! The background thread. It owns the session, watches it for changes made
//! by agents, builds new mixers (compiling takes time, so not in the window
//! thread) and carries out the human's actions through the same tools the
//! agents use, so agents are told what the human did.

use pedal::manifest::{OptionSpec, SliderSpec};
use render::mix::{Mix, levels};
use render::sources::{SOURCES, TARGETS};
use anyhow::Context as _;
use render::sources::Loops;
use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::{Session, Slot, State};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, SystemTime};

pub enum Job {
    /// Run a tool as the human.
    Call { name: String, args: Value, undo: Option<(String, Option<String>)> },
    /// Look at the session again now.
    Refresh,
    Quit,
    /// Keep a stretch of what was played.
    Keep(Box<KeepJob>),
    /// Keep an idea again from what was played: at another tempo, or all of
    /// it and not only the cleanest pass.
    Rekeep { section: String, bpm: Option<f64>, best_pass: bool },
    /// Play the whole song (true) or the loop (false).
    /// Loop this section (a loop range in the song), or play the song through with `None`.
    Select(Option<String>),
    /// Take back the last thing the person did that can be taken back: a
    /// removed, discarded or moved block, or a change to the song. After a
    /// song change, `then_loop` is the section to loop again.
    Undo { then_loop: Option<String> },
    Redo,
    /// Before a change in the Mixer: remember the levels, mutes and solo as they are.
    MixMark,
    /// After it: if anything changed since the mark, Undo can take it back.
    MixRecord { label: String },
    /// Saves the song as a sound file, from the sound already prepared for playing.
    /// Save the song to a sound file; `everything` leaves no muted or un-soloed part out.
    Export { path: PathBuf, everything: bool },
    /// Set each instrument's level against the drums (one Undo step).
    Balance,
    /// Put back a built-in part the person had put their own take in place of.
    PutPart { section: String, lane: String },
    /// While an agent's song change waits: play the song as it was before it (true) or as changed (false).
    HearBefore(bool),
    /// Puts one part's drums, bass, guitar, keys or lead (its sound and how it plays) in every other part.
    Everywhere { section: String, lane: String },
    /// Makes the band play a part quieter or bigger: drums and bass together, one Undo.
    Energy { section: String, level: u8 },
}

/// Where the built-in parts a person replaced with their own take are
/// remembered, so they can be brought back after the window was closed.
pub fn replaced_path(dir: &std::path::Path) -> PathBuf {
    dir.join("replaced-parts.json")
}

/// The remembered parts, keyed "section/part".
pub fn replaced_parts(dir: &std::path::Path) -> std::collections::BTreeMap<String, Value> {
    std::fs::read_to_string(replaced_path(dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Remembers a built-in part of a section just before it is taken out.
pub fn remember_part(dir: &std::path::Path, section: &str, lane: &str) -> anyhow::Result<()> {
    let song = song::store::load(dir)?.ok_or_else(|| anyhow::anyhow!("there is no song"))?;
    let sec = song.section(section).ok_or_else(|| anyhow::anyhow!("that part of the song is gone"))?;
    let part = if lane == "bass" { serde_json::to_value(&sec.bass)? } else { serde_json::to_value(sec.parts.get(lane))? };
    if part.is_null() {
        return Ok(());
    }
    let mut all = replaced_parts(dir);
    all.insert(format!("{section}/{lane}"), part);
    std::fs::write(replaced_path(dir), serde_json::to_string_pretty(&all)?)?;
    Ok(())
}

/// A stretch of the tape to keep.
pub struct KeepJob {
    pub audio: Vec<f32>,
    /// The rough stretch, seconds into `audio`.
    pub rough: (f64, f64),
    /// Where `audio` starts on the tape.
    pub tape_from: u64,
    /// guitar, lead, or bass (a bass made from the guitar).
    pub lane: String,
    pub genre: Option<String>,
    pub tighten: bool,
    /// The tempo of the beat that was sounding, and a bar line of it
    /// (seconds into `audio`).
    pub known_bpm: Option<f64>,
    pub bar_line: Option<f64>,
    /// The delay from hearing the loop to the playing being on the tape (seconds).
    pub round_trip: f64,
    /// The idea that was playing: the take goes on top of it.
    pub onto: Option<String>,
    /// Where the loop was (frames into it) when `audio` began, and how long
    /// the loop is, when it was sounding.
    pub loop_at: Option<(f64, f64)>,
    /// Set when the sound came from a file, not from the tape: the file's name.
    pub from_file: Option<String>,
    /// Guitar played over a part that already has guitar: a single-note line goes
    /// on top of `onto` as a lead, anything else becomes a new idea.
    pub lead_if_line: bool,
    /// "Record it again": the take on `onto` that the new one replaces.
    pub replace: Option<String>,
}

/// "a", "a and b", "a, b and c".
fn list_words(w: &[&str]) -> String {
    match w.len() {
        0 => String::new(),
        1 => w[0].to_string(),
        n => format!("{} and {}", w[..n - 1].join(", "), w[n - 1]),
    }
}

/// Chords written for `old_bars` bars, laid over `new_bars` bars covering the
/// same stretch of time (the tempo was read again, so the bar lines moved).
/// Every chord cut down to its root with a fifth ("Cm7" becomes "C5"), bar lines and repeats kept.
/// One root per bar for a single-note line: the first note-chord of each bar as a power chord
/// ("E5 | A5 B5 C5 | D5 . C5" becomes "E5 | A5 | D5"), so the band follows the line's roots without
/// changing chord on every note.
pub fn bar_roots(chords: &str) -> String {
    chords
        .split('|')
        .map(|bar| {
            let first = bar.split_whitespace().find(|w| *w != "." && *w != "-");
            match first {
                Some("%") | None => "%".to_string(),
                Some(w) => roots_only(w),
            }
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

pub fn roots_only(chords: &str) -> String {
    chords
        .split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(l) if ('A'..='G').contains(&l) => {
                    let acc = match c.next() {
                        Some(a) if a == '#' || a == 'b' => a.to_string(),
                        _ => String::new(),
                    };
                    format!("{l}{acc}5")
                }
                _ => w.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn refit_chords(chords: &str, old_bars: u32, new_bars: u32, beats: u32) -> String {
    let beats = beats.max(1) as usize;
    let mut bars: Vec<Vec<String>> = Vec::new();
    for bar in chords.split('|') {
        let toks: Vec<String> = bar.split_whitespace().map(|t| t.to_string()).collect();
        if toks.is_empty() {
            continue;
        }
        if toks.len() == 1 && toks[0] == "%" {
            let prev = bars.last().cloned().unwrap_or_else(|| vec!["%".to_string()]);
            bars.push(prev);
        } else {
            bars.push(toks);
        }
    }
    if bars.is_empty() {
        return chords.to_string();
    }
    // One chord per beat of the old bars (they repeat when fewer were written).
    let mut per_beat: Vec<String> = Vec::new();
    for b in 0..old_bars as usize {
        let toks = &bars[b % bars.len()];
        for k in 0..beats {
            per_beat.push(toks[(k * toks.len() / beats).min(toks.len() - 1)].clone());
        }
    }
    let total_new = new_bars as usize * beats;
    let mut out = Vec::new();
    for b in 0..new_bars as usize {
        let at = |k: usize| {
            let j = b * beats + k;
            let i = ((j as f64 + 0.5) / total_new as f64 * per_beat.len() as f64) as usize;
            per_beat[i.min(per_beat.len() - 1)].clone()
        };
        let row: Vec<String> = (0..beats).map(at).collect();
        let half = beats / 2;
        if row.iter().all(|c| *c == row[0]) {
            out.push(row[0].clone());
        } else if half > 0 && beats % 2 == 0 && row[..half].iter().all(|c| *c == row[0]) && row[half..].iter().all(|c| *c == row[half]) {
            out.push(format!("{} {}", row[0], row[half]));
        } else {
            out.push(row.join(" "));
        }
    }
    out.join(" | ")
}

/// Assumed delay between the loop sounding and the playing reaching the tape.
pub const ROUND_TRIP_S: f64 = 0.025;

pub enum Event {
    /// The set of blocks or the loop changed: here is the new mixer.
    Built { view: View, mix: Box<Mix> },
    /// Only sliders, options or levels changed.
    Updated { view: View },
    /// A human action finished.
    Called { name: String, text: String, is_error: bool },
    Activity(Vec<LogLine>),
    Problem(String),
    /// A stretch of the tape became (part of) an idea.
    Kept { section: String, from: u64, to: u64 },
    /// An agent pressed Play or Stop, or moved the playhead.
    Transport(sj::transport::Request),
    /// What Undo would now take back after a keep (None: nothing).
    CanUndo(Option<String>),
    /// What Redo would bring back (None: nothing).
    CanRedo(Option<String>),
}

/// What is needed to bring back what Undo just took away.
#[derive(serde::Serialize, serde::Deserialize)]
enum Redo {
    Keep { k: KeepUndo, ideas: Vec<jam::Idea>, loop_after: Option<String> },
    Song { before: u64, rev: u64, loop_after: Option<String> },
    Chains(Vec<(String, Vec<Slot>, Vec<(String, u32)>)>),
    Levels { before: MixSnap, after: MixSnap },
}

/// The Mixer as it stands: levels, mutes and solo.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct MixSnap {
    gains_db: std::collections::BTreeMap<String, f32>,
    mute: std::collections::BTreeSet<String>,
    solo: Option<String>,
    #[serde(default)]
    pans: std::collections::BTreeMap<String, f32>,
}

fn mix_snap(st: &State) -> MixSnap {
    MixSnap { gains_db: st.gains_db.clone(), mute: st.mute.clone(), solo: st.solo.clone(), pans: st.pans.clone() }
}

/// The draft version and the accepted one from the note `song::draft::reject` gives the version it saves
/// ("rejected the draft (version 12), back to the accepted version 9").
fn rejected_draft(note: &str) -> Option<(u64, u64)> {
    let rest = note.strip_prefix("rejected the draft (version ")?;
    let (draft, rest) = rest.split_once(')')?;
    let accepted = rest.strip_prefix(", back to the accepted version ")?;
    Some((draft.trim().parse().ok()?, accepted.trim().parse().ok()?))
}

/// One thing Undo can take back.
#[derive(serde::Serialize, serde::Deserialize)]
enum Step {
    Keep(KeepUndo),
    /// The song version before the change, and the draft record (accepted-song.json) before
    /// "Undo song changes", put back when that is undone.
    Song { before: u64, draft: Option<Option<String>> },
    /// The blocks of each sound the change touched, as they were before it, and their ids after it.
    Chains(Vec<(String, Vec<Slot>, Vec<(String, u32)>)>),
    /// The Mixer before and after a change.
    Levels { before: MixSnap, after: MixSnap },
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Undoable {
    label: String,
    then_loop: Option<String>,
    step: Step,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Redoable {
    label: String,
    then_loop: Option<String>,
    redo: Redo,
}

/// What is needed to take back a phrase that was just kept.
#[derive(serde::Serialize, serde::Deserialize)]
struct KeepUndo {
    /// The song's version before and after the keep (0 before: there was no song).
    before: u64,
    after: u64,
    /// The ideas as they were.
    ideas: Vec<jam::Idea>,
    /// The idea the keep made, if it made one, and what was looping before it.
    new_idea: Option<String>,
    loop_before: Option<String>,
}

/// A kept idea as the window shows it.
#[derive(Clone)]
pub struct IdeaView {
    pub idea: jam::Idea,
    pub bars: u32,
    pub tempo: f64,
    pub chords: String,
    /// The drummer's groove and the bass style in use now.
    pub groove: Option<String>,
    pub bass: Option<String>,
    /// A drum part or a bass line that is not one of the ready-made choices
    /// (edited by hand in the Drums tab, or written by an agent).
    pub own_drums: bool,
    pub own_bass: bool,
    /// Recorded takes in it: (lane, take id, bars long).
    pub takes: Vec<(String, String, f64)>,
    /// For each suggested groove: a short name ("rock, busy") and a sentence about it.
    pub groove_words: Vec<(String, String)>,
}

/// Plain names for a set of grooves, saying what tells them apart.
pub fn groove_words(grooves: &[jam::GrooveChoice]) -> Vec<(String, String)> {
    let Ok(ix) = song::perform::index() else { return grooves.iter().map(|g| (g.style.clone(), String::new())).collect() };
    let infos: Vec<Option<&band::index::FileInfo>> = grooves.iter().map(|g| ix.find(&g.id)).collect();
    let mut dens: Vec<f32> = infos.iter().flatten().map(|f| f.density).collect();
    dens.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mid = dens.get(dens.len() / 2).copied().unwrap_or(1.0).max(0.01);
    let feats: Vec<Vec<&'static str>> = infos
        .iter()
        .map(|f| {
            let Some(f) = f else { return vec![] };
            let mut v = Vec::new();
            if f.half_time_share > 0.5 {
                v.push("half time");
            }
            if f.ride_share > 0.5 {
                v.push("on the ride");
            }
            if f.swing > 0.25 {
                v.push("swung");
            }
            if f.density > mid * 1.2 {
                v.push("busy");
            } else if f.density < mid * 0.83 {
                v.push("sparse");
            }
            if f.ghost_share > 0.3 {
                v.push("ghost notes");
            }
            if f.tom_rate > 0.25 {
                v.push("toms");
            }
            if v.is_empty() {
                v.push("steady");
            }
            v
        })
        .collect();
    let style = |g: &jam::GrooveChoice| crate::ui::style_word(g.style.split('/').next().unwrap_or("groove"));
    let mut out: Vec<(String, String)> = Vec::new();
    for (i, g) in grooves.iter().enumerate() {
        // The first feature no other choice has, else the first one.
        let pick = feats[i].iter().find(|w| feats.iter().enumerate().all(|(j, o)| j == i || !o.contains(w))).or(feats[i].first()).copied().unwrap_or("steady");
        let mut name = format!("{}, {pick}", style(g));
        if out.iter().any(|(n, _)| n == &name) {
            // Same words as a chip before it: add another of its features, else its recorded tempo.
            let more = feats[i].iter().filter(|w| **w != pick).map(|w| format!("{name}, {w}")).find(|n| !out.iter().any(|(o, _)| o == n));
            // Nothing tells them apart: the card shows only the first (an empty name means "leave it out").
            name = more.unwrap_or_default();
        }
        let all = feats[i].join(", ");
        out.push((name, format!("A real drummer's take ({}), recorded at {:.0} bpm: {all}. It plays at your idea's tempo.", style(g), g.bpm)));
    }
    out
}

/// How hard the band plays a part, read from its drums (or its bass when it has no drums).
pub fn energy_of(sec: &song::Section) -> Option<u8> {
    if let Some(d) = &sec.drums {
        return Some(if d.intensity < 0.42 { 0 } else if d.intensity < 0.78 { 1 } else { 2 });
    }
    let b = sec.bass.as_ref().filter(|b| b.notes.is_empty())?;
    Some(if b.simpler { 0 } else if b.busier { 2 } else { 1 })
}

pub const ENERGY: [&str; 3] = ["Quiet", "Normal", "Big"];

#[derive(Clone, Default)]
pub struct SecView {
    pub id: String,
    pub start_s: f64,
    pub dur_s: f64,
    pub bars: u32,
    pub tempo: f64,
    pub chords: String,
    /// The bass style the part plays ("" when it has none, or a written-out bass line).
    pub bass: Option<String>,
    /// Whether it has drums.
    pub drums: bool,
    /// Beats in a bar.
    pub beats: u8,
    /// The note parts it has, by lane (guitar, keys, lead), with the instrument each plays.
    pub parts: Vec<(String, String)>,
    /// Quarter beats in a bar.
    pub bar_q: f64,
    /// How each lane with notes plays (bass first, then guitar, keys, lead).
    pub play: Vec<LanePlay>,
    /// How hard the band plays this part: 0 quiet, 1 normal, 2 big (None: no drums or bass style to change).
    pub energy: Option<u8>,
}

/// How one lane of a part plays: a pattern over the chords, or notes written one by one.
#[derive(Clone, Default)]
pub struct LanePlay {
    pub lane: String,
    /// The instrument ("" for the bass, which has one sound).
    pub instrument: String,
    /// The comping pattern or bass style it plays, when it has no written notes.
    pub pattern: Option<String>,
    /// The bass takes its rhythm from the kick drum.
    pub follow_kick: bool,
    /// Its written notes (empty when it plays a pattern).
    pub written: Vec<song::WNote>,
}

/// The lanes of a part that play notes.
pub fn lane_play(sec: &song::Section) -> Vec<LanePlay> {
    let mut v = vec![];
    if let Some(b) = &sec.bass {
        v.push(LanePlay { lane: "bass".into(), instrument: String::new(), pattern: if b.notes.is_empty() { Some(b.style.clone().unwrap_or_else(|| "root8".into())) } else { None }, follow_kick: b.follow_kick, written: b.notes.clone() });
    }
    for lane in ["guitar", "keys", "lead"] {
        if let Some(p) = sec.parts.get(lane) {
            v.push(LanePlay { lane: lane.into(), instrument: p.instrument.clone(), pattern: if p.notes.is_empty() { p.comp.clone() } else { None }, follow_kick: false, written: p.notes.clone() });
        }
    }
    v
}

fn bar_q(sec: &song::Section) -> f64 {
    sec.meter[0] as f64 * 4.0 / sec.meter[1].max(1) as f64
}

/// The song laid out in time, for drawing.
#[derive(Clone, Default)]
pub struct SongView {
    pub rev: u64,
    pub title: String,
    pub key: String,
    /// The key was chosen (not a guess from the first idea).
    pub key_set: bool,
    pub total_s: f64,
    /// In play order.
    pub sections: Vec<SecView>,
    /// Per lane, events as [start s, length s, key, velocity].
    pub lanes: Vec<(String, Vec<[f32; 4]>)>,
    /// Recorded takes: lane, start s, length s, name.
    pub takes: Vec<(String, f32, f32, String)>,
    /// For each of `takes`, in the same order: the section it is in and its id.
    pub take_ids: Vec<(String, String)>,
    /// For each of `takes`: whether it repeats as a loop.
    pub take_loops: Vec<bool>,
    /// The play order, by section id (a section can come more than once).
    pub order: Vec<String>,
    /// Every section there is, in the order they were made.
    pub all: Vec<String>,
    /// Why the notes could not be worked out, when they could not (the parts are still drawn).
    pub note: Option<String>,
    /// How the song ends: "ring" or "fade".
    pub ending: String,
}

#[derive(Clone)]
pub struct OptView {
    pub spec: OptionSpec,
    pub value: f32,
    pub min: f32,
    pub max: f32,
}

#[derive(Clone)]
pub struct BlockView {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: u32,
    /// The version the human accepted, if any.
    pub accepted: Option<u32>,
    pub draft: bool,
    pub by: String,
    pub slider: f32,
    pub spec: SliderSpec,
    pub options: Vec<OptView>,
}

#[derive(Clone, Default)]
pub struct ChainView {
    pub target: &'static str,
    pub blocks: Vec<BlockView>,
}

/// Song changes an agent made that the person has not kept or undone yet.
#[derive(Clone, Debug, Default)]
pub struct DraftView {
    pub by: String,
    /// Short plain lines: "chorus: drums changed", "bridge added".
    pub changes: Vec<String>,
    /// Ids of the sections that differ from the kept song.
    pub sections: Vec<String>,
    /// False when there was no song before these changes.
    pub can_go_back: bool,
    /// True when there is an earlier song with parts in its order to play instead, so
    /// "Hear it before" can play something different.
    pub can_compare: bool,
    /// The person's own edits the agent's latest change left alone (paths like "track:Kick/drop-1").
    pub kept_theirs: Vec<String>,
    /// Paths of this agent's change that stayed out because the person had left them out of its earlier draft.
    pub left_out_again: Vec<String>,
    /// The first part whose chords changed under something the person recorded: (part, take id, lane).
    pub clash: Option<(String, String, String)>,
}

/// Values a second in `View::take_env`.
pub const ENV_HZ: u32 = 60;

#[derive(Clone)]
pub struct View {
    pub rev: u64,
    /// One per entry of `TARGETS`, same order as the mixer's chains.
    pub chains: Vec<ChainView>,
    /// Level per source in dB, in `SOURCES` order.
    pub gains_db: Vec<f32>,
    /// The whole kit's and the whole mix's level in dB.
    pub group_db: [f32; 2],
    pub mute: Vec<bool>,
    /// What is soloed: one target or several joined by commas (`render::mix::solo_list` splits it).
    pub solo: Option<String>,
    /// Pan per source (-1 left .. 1 right), in `SOURCES` order, and the whole kit's.
    pub pans: Vec<f32>,
    pub drums_pan: f32,
    pub bpm: f64,
    pub beats: f64,
    pub frames: usize,
    pub rate: u32,
    pub about: String,
    /// Lowest and highest sample of the dry mix per column, for the picture.
    pub overview: Arc<Vec<[f32; 2]>>,
    /// Sources that make no sound in this loop.
    pub silent: Vec<bool>,
    pub ideas: Vec<IdeaView>,
    /// The selected section: Play goes round it (a loop range in the song).
    pub section: Option<String>,
    /// Where the selected section is in what plays, in frames.
    pub range: Option<(usize, usize)>,
    pub song: Option<Arc<SongView>>,
    /// The song is what plays (there is one). Without it, the practice drummer plays.
    pub whole: bool,
    /// Shown before its sound is ready (a project just opened): Play waits for it.
    pub preparing: bool,
    /// What plays is the song's saved mix (the tracks are still being made): levels, mutes and edits wait.
    pub quick: bool,
    /// Frames made so far, when only the start of the song is made: playing waits there.
    pub ready: Option<usize>,
    /// How loud each lane with recorded takes is over the song, `ENV_HZ` values a second, for drawing
    /// the takes' waveforms on the timeline.
    pub take_env: Option<Arc<Vec<(String, Vec<f32>)>>>,
    pub song_draft: Option<DraftView>,
    /// The song's free tracks and buses, the sounds they can play and the agent's waiting changes as a tree.
    pub tracks: Option<Arc<crate::ui::tracks::TracksView>>,
    /// The song as it was before the agent's waiting change is what plays (the timeline shows the change).
    pub hearing_before: bool,
    /// The style asked of the practice drummer, if one was.
    pub practice_style: Option<String>,
    /// The drums of the looping section, for the Drums panel.
    pub drums: Option<std::sync::Arc<crate::ui::drums::DrumsView>>,
    /// Why a track plays nothing or less than written, one line each ("Talkbox: no instrument 'custom:talkbox-2'
    /// in this project"), from the last whole-song render.
    pub track_notes: Arc<Vec<String>>,
}

impl View {
    pub fn blocks(&self) -> impl Iterator<Item = (usize, usize, &BlockView)> {
        self.chains.iter().enumerate().flat_map(|(c, ch)| ch.blocks.iter().enumerate().map(move |(b, bl)| (c, b, bl)))
    }

    /// Where a block's load is reported by the audio thread.
    pub fn slot_of(&self, chain: usize, block: usize) -> usize {
        self.chains[..chain].iter().map(|c| c.blocks.len()).sum::<usize>() + block
    }

    pub fn levels(&self) -> ([f32; SOURCES.len()], [bool; SOURCES.len()]) {
        let mut s = render::mix::Setup::default();
        for (i, name) in SOURCES.iter().enumerate() {
            s.gains_db.insert(name.to_string(), self.gains_db[i]);
            if self.mute[i] {
                s.mute.insert(name.to_string());
            }
        }
        s.solo = self.solo.clone();
        levels(&s)
    }

    /// Left and right gains per source and for the whole kit, from the pans, for `Msg::Levels`.
    pub fn pan_gains(&self) -> ([(f32, f32); SOURCES.len()], (f32, f32)) {
        let mut s = render::mix::Setup::default();
        for (i, name) in SOURCES.iter().enumerate() {
            s.pans.insert(name.to_string(), self.pans.get(i).copied().unwrap_or(0.0));
        }
        s.pans.insert("drums".into(), self.drums_pan);
        render::mix::pans(&s)
    }
}

#[derive(Clone)]
pub struct LogLine {
    pub t_ms: u128,
    pub by: String,
    pub text: String,
    pub bad: bool,
}

pub struct Handle {
    pub jobs: Sender<Job>,
    pub events: Receiver<Event>,
    /// True while the thread is rebuilding the sound after a change it noticed.
    pub working: Arc<std::sync::atomic::AtomicBool>,
    /// What the window is doing, as it last said. Agents read it from a file kept from this.
    pub pulse: Arc<std::sync::Mutex<sj::transport::Window>>,
}

/// Starts the thread. `wake` is called after every event so the window redraws.
pub fn start(session: Option<PathBuf>, wake: impl Fn() + Send + Clone + 'static) -> anyhow::Result<Handle> {
    let session = Session::open(session)?;
    // A song an agent made before the person looked is where the person starts: what agents change next is a draft
    // against it, not against an empty song.
    if let Err(e) = song::draft::adopt(&session.dir) {
        eprintln!("superjam: could not take the song as it is: {e:#}");
    }
    let (jobs, job_rx) = channel::<Job>();
    let (ev_tx, events) = channel::<Event>();
    let working = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = working.clone();
    let pulse = Arc::new(std::sync::Mutex::new(sj::transport::Window::default()));
    {
        let (weak, dir, tx, wake) = (Arc::downgrade(&pulse), session.dir.clone(), ev_tx.clone(), wake.clone());
        std::thread::Builder::new().name("superjam-pulse".into()).spawn(move || pulse_thread(weak, dir, tx, wake))?;
    }
    // Load what the first Keep needs (the drummers' library, the bass samples) while the person is
    // still getting ready, so the first idea is kept as fast as the later ones.
    let _ = std::thread::Builder::new().name("superjam-warm".into()).spawn(|| {
        let _ = song::perform::index();
        let _ = inst::load("bass");
        let _ = jam::keep_warm();
    });
    std::thread::Builder::new().name("superjam-builder".into()).spawn(move || {
        let mut b = Builder { ctx: Ctx::new(session), tx: ev_tx, wake: Box::new(wake), key: String::new(), rev: None, log_len: 0, overview: None, said: String::new(), whole: false, stamp: (None, None, None, None), undos: Vec::new(), redos: Vec::new(), mix_before: None, renames: Vec::new(), history_saved: String::new(), kept_undo: None, song_view: None, whole_loops: Vec::new(), prebuild: None, prebuilt_for: None, want_before: None, before: false, before_song: None, env_cache: None, stems: song::render::StemCache::default(), working: flag, answer: None };
        b.load_history();
        b.run(job_rx);
    })?;
    Ok(Handle { jobs, events, working, pulse })
}

/// Keeps the note agents read about the window, and passes on what they ask
/// of it. It has its own thread so that neither stops while a song is being
/// rebuilt. It ends when the window lets go of its handle.
fn pulse_thread(pulse: std::sync::Weak<std::sync::Mutex<sj::transport::Window>>, dir: PathBuf, tx: Sender<Event>, wake: impl Fn()) {
    use sj::transport as tp;
    // Whatever was asked before this window opened is history.
    let mut seen = tp::read_request(&dir).map(|r| r.seq).unwrap_or(0);
    let mut stamp = mtime(&tp::request_path(&dir));
    let mut last: Option<(std::time::Instant, tp::Window)> = None;
    loop {
        let Some(p) = pulse.upgrade() else { break };
        let mut w = p.lock().map(|w| w.clone()).unwrap_or_default();
        drop(p);
        let now = mtime(&tp::request_path(&dir));
        if now != stamp {
            stamp = now;
            if let Some(r) = tp::read_request(&dir) {
                if r.seq > seen {
                    seen = r.seq;
                    if tp::now_ms().saturating_sub(r.t_ms) < 10_000 {
                        if tx.send(Event::Transport(r)).is_err() {
                            break;
                        }
                        wake();
                    }
                }
            }
        }
        // Written when something other than the moving playhead changed, and a few times a second anyway.
        let due = match &last {
            Some((t, old)) => t.elapsed() > Duration::from_millis(300) || (old.playing, &old.what, old.seq_done, old.getting_ready, old.listening) != (w.playing, &w.what, w.seq_done, w.getting_ready, w.listening),
            None => true,
        };
        if due {
            w.t_ms = tp::now_ms();
            let _ = tp::write_window(&dir, &w);
            last = Some((std::time::Instant::now(), w));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

struct Builder {
    ctx: Ctx,
    tx: Sender<Event>,
    wake: Box<dyn Fn() + Send>,
    /// What the last mixer was built from.
    key: String,
    rev: Option<u64>,
    log_len: u64,
    overview: Option<(String, Arc<Vec<[f32; 2]>>, Vec<bool>)>,
    /// The last problem reported, so it is not repeated every poll.
    said: String,
    whole: bool,
    /// When the song and the ideas were last written.
    /// When the song, the ideas, the draft record and the kept-theirs notes were last written: an agent's re-send
    /// that the guard kept out entirely writes only the notes, and the draft card still has to say so.
    stamp: (Option<SystemTime>, Option<SystemTime>, Option<SystemTime>, Option<SystemTime>),
    /// What Undo can take back, newest last, each with its name; and what Redo can bring back.
    undos: Vec<Undoable>,
    redos: Vec<Redoable>,
    /// The Mixer as it was when a Mixer change began (see Job::MixMark).
    mix_before: Option<MixSnap>,
    renames: Vec<(String, String)>,
    /// The undo history as last written to the project folder.
    history_saved: String,
    /// A keep's undo record, until the keep's answer gives it a name.
    kept_undo: Option<KeepUndo>,
    song_view: Option<(u64, Arc<SongView>)>,
    /// The whole song's sound by `whole_key`, newest first, with the song's own tracks and buses one by one (the
    /// mixer plays their mute, solo, level and pan at once from these). Two while an agent's song draft waits
    /// (its version and the one before it, so "Before the changes" only swaps them), else one.
    whole_loops: Vec<Whole>,
    /// The version before an agent's waiting draft, being made on its own thread: (its whole_key, the answer).
    prebuild: Option<(u64, Receiver<anyhow::Result<Whole>>)>,
    /// "Before the changes" was pressed before that version was ready: it plays once this prebuild arrives.
    want_before: Option<u64>,
    /// The last version a prebuild was started for, so a failed one is not tried again and again.
    prebuilt_for: Option<u64>,
    /// Playing the accepted song instead of the agent's waiting change.
    before: bool,
    /// The song heard while `before` is on (the one before the agent's changes).
    before_song: Option<song::Song>,
    /// The takes' waveforms for the loops they were drawn from (by the loops' address).
    env_cache: Option<(usize, Arc<Vec<(String, Vec<f32>)>>)>,
    /// An answer to send once the screen shows the change (see `look_then`).
    answer: Option<Event>,
    /// Rendered pieces of the song, so a change re-renders only the parts it touched.
    stems: song::render::StemCache,
    working: Arc<std::sync::atomic::AtomicBool>,
}

fn mtime(p: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl Builder {
    fn send(&self, e: Event) {
        let _ = self.tx.send(e);
        (self.wake)();
    }

    fn run(&mut self, jobs: Receiver<Job>) {
        self.look();
        loop {
            self.save_history();
            match jobs.recv_timeout(Duration::from_millis(120)) {
                Ok(Job::Quit) | Err(RecvTimeoutError::Disconnected) => return,
                // Each answer is sent after the window has the new picture, so
                // the message and what is on screen never disagree.
                Ok(Job::HearBefore(on)) => {
                    // Not ready yet (pressed soon after opening, while it is still being made): say so and switch
                    // once it is, so the window never waits on it.
                    self.want_before = None;
                    if on && self.whole {
                        if let Some(old) = self.earlier_song() {
                            let wk = whole_key(&old);
                            if !self.whole_loops.iter().any(|w| w.0 == wk) {
                                if self.prebuild.as_ref().map(|p| p.0) != Some(wk) {
                                    self.start_prebuild(old, wk);
                                }
                                self.want_before = Some(wk);
                                self.send(Event::Called { name: "before".into(), text: "Getting the song as it was before your agent's changes ready. It starts in a few seconds, from where the song is then; until then you hear the agent's version.".into(), is_error: false });
                                continue;
                            }
                        }
                    }
                    self.before = on;
                    self.rev = None;
                    self.look();
                    // Say what actually plays: look() turns `before` off when there is no earlier song.
                    let (text, is_error) = match (on, self.before) {
                        (true, true) => ("Now playing the song as it was before your agent's changes.", false),
                        (true, false) => ("There is no earlier version to compare with: the song as it is now is the only one.", true),
                        (false, _) => ("Now playing the song with your agent's changes.", false),
                    };
                    self.send(Event::Called { name: "before".into(), text: text.into(), is_error });
                }
                Ok(Job::Call { name, args, undo }) => {
                    // Any change by the person: what plays is the song as it is now.
                    self.before = false;
                    let quiet = matches!(name.as_str(), "set_slider" | "set_option" | "set_mix" | "get_state" | "get_song" | "get_song_events");
                    if !quiet && !self.redos.is_empty() {
                        self.redos.clear();
                        self.send(Event::CanRedo(None));
                    }
                    let blocks = matches!(name.as_str(), "remove_block" | "reject" | "move_block");
                    let songs = matches!(name.as_str(), "set_drums" | "set_bass" | "set_section" | "set_part" | "set_take" | "remove_from_song" | "set_song" | "reject_song" | "set_tempo" | "set_key" | "add_track" | "set_track" | "remove_track" | "set_clip" | "remove_clip" | "set_curve" | "add_bus" | "set_bus" | "remove_bus" | "keep_draft" | "apply_song_change" | "add_lineup" | "set_band_lane" | "band_to_track" | "split");
                    let dir = self.ctx.session.dir.clone();
                    let chains_before = if blocks { self.ctx.session.load().ok().map(|s| s.chains) } else { None };
                    let song_before = if songs { song::store::load(&dir).ok().flatten().map(|s| s.rev) } else { None };
                    let draft_before = if name == "reject_song" || song::draft::path(&dir).exists() { Some(std::fs::read_to_string(song::draft::path(&dir)).ok()) } else { None };
                    let out = sj::tools::call(&mut self.ctx, &name, &args, Some("human".to_string()));
                    if !out.is_error {
                        let (label, then_loop) = undo.clone().unwrap_or_else(|| ("the last change".to_string(), None));
                        if let Some(before) = chains_before {
                            if let Ok(after) = self.ctx.session.load() {
                                let ids = |v: Option<&Vec<Slot>>| v.map(|v| v.iter().map(|s| (s.block.clone(), s.version)).collect::<Vec<_>>()).unwrap_or_default();
                                let changed: Vec<(String, Vec<Slot>, Vec<(String, u32)>)> = before
                                    .into_iter()
                                    .filter(|(t, v)| ids(Some(v)) != ids(after.chains.get(t)))
                                    .map(|(t, v)| {
                                        let now = ids(after.chains.get(&t));
                                        (t, v, now)
                                    })
                                    .collect();
                                if !changed.is_empty() {
                                    self.record(label.clone(), then_loop.clone(), Step::Chains(changed));
                                }
                            }
                        }
                        if songs {
                            let now = song::store::load(&dir).ok().flatten();
                            if let (Some(before), Some(now)) = (song_before, now) {
                                if now.rev != before {
                                    self.record(label.clone(), then_loop.clone(), Step::Song { before, draft: draft_before.clone() });
                                }
                            }
                        }
                        // What the person adds is theirs: no "draft" to approve.
                        if name == "create_block" {
                            let _ = self.ctx.session.update(|st| {
                                for slots in st.chains.values_mut() {
                                    for s in slots.iter_mut() {
                                        if s.by == "human" && s.accepted.is_none() {
                                            s.accepted = Some(s.version);
                                        }
                                    }
                                }
                                Ok(())
                            });
                        }
                    }
                    self.look_then(Event::Called { name, text: out.text, is_error: out.is_error });
                }
                Ok(Job::PutPart { section, lane }) => {
                    if !self.redos.is_empty() {
                        self.redos.clear();
                        self.send(Event::CanRedo(None));
                    }
                    let before = song::store::load(&self.ctx.session.dir).ok().flatten().map(|s| s.rev);
                    let r = self.put_part(&section, &lane);
                    if let (Ok(()), Some(before)) = (&r, before) {
                        self.record(format!("bringing back the built-in {lane}"), None, Step::Song { before, draft: None });
                    }
                    let (text, is_error) = match r {
                        Ok(()) => (format!("The built-in {lane} plays in this part again. Your take is still there, on top of it."), false),
                        Err(e) => (format!("Could not bring the built-in {lane} back: {e:#}."), true),
                    };
                    self.look_then(Event::Called { name: "put_part".into(), text, is_error });
                }
                Ok(Job::Everywhere { section, lane }) => {
                    if !self.redos.is_empty() {
                        self.redos.clear();
                        self.send(Event::CanRedo(None));
                    }
                    let before = song::store::load(&self.ctx.session.dir).ok().flatten().map(|s| s.rev);
                    let r = self.everywhere(&section, &lane);
                    if let (Ok(_), Some(before)) = (&r, before) {
                        self.record(format!("putting the {lane} of {} in every part", idea_or_part(&section)), None, Step::Song { before, draft: None });
                    }
                    let (text, is_error) = match r {
                        Ok(t) => (t, false),
                        Err(e) => (format!("Nothing changed: {e:#}."), true),
                    };
                    self.look_then(Event::Called { name: "everywhere".into(), text, is_error });
                }
                Ok(Job::Energy { section, level }) => {
                    if !self.redos.is_empty() {
                        self.redos.clear();
                        self.send(Event::CanRedo(None));
                    }
                    let before = song::store::load(&self.ctx.session.dir).ok().flatten().map(|s| s.rev);
                    let r = self.energy(&section, level);
                    if let (Ok(_), Some(before)) = (&r, before) {
                        let word = ENERGY[level.min(2) as usize].to_lowercase();
                        self.record(format!("making {} {word}", idea_or_part(&section)), Some(section.clone()), Step::Song { before, draft: None });
                    }
                    let (text, is_error) = match r {
                        Ok(t) => (t, false),
                        Err(e) => (format!("Nothing changed: {e:#}."), true),
                    };
                    self.look_then(Event::Called { name: "energy".into(), text, is_error });
                }
                Ok(Job::Undo { then_loop }) => {
                    let r = self.undo(then_loop);
                    let (text, is_error) = match r {
                        Ok(()) => ("Undone.".to_string(), false),
                        Err(e) => (format!("Could not undo: {e:#}."), true),
                    };
                    self.tell_undo_redo();
                    self.look_then(Event::Called { name: "undo".into(), text, is_error });
                }
                Ok(Job::MixMark) => {
                    if self.mix_before.is_none() {
                        self.mix_before = self.ctx.session.load().ok().map(|st| mix_snap(&st));
                    }
                }
                Ok(Job::MixRecord { label }) => {
                    if let (Some(before), Ok(st)) = (self.mix_before.take(), self.ctx.session.load()) {
                        let after = mix_snap(&st);
                        if after != before {
                            self.redos.clear();
                            self.record(label, None, Step::Levels { before, after });
                            self.tell_undo_redo();
                        }
                    }
                }
                Ok(Job::Redo) => {
                    let r = self.redo();
                    let (text, is_error) = match r {
                        Ok(what) => (format!("Redone: {what}."), false),
                        Err(e) => (format!("Could not redo: {e:#}."), true),
                    };
                    self.tell_undo_redo();
                    self.look_then(Event::Called { name: "redo".into(), text, is_error });
                }
                Ok(Job::Balance) => {
                    let (text, is_error) = match self.balance() {
                        Ok(t) => (t, false),
                        Err(e) => (format!("Could not balance the parts: {e:#}."), true),
                    };
                    self.look_then(Event::Called { name: "balance".into(), text, is_error });
                }
                Ok(Job::Export { path, everything }) => {
                    let (text, is_error) = match self.export(&path, everything) {
                        Ok(t) => (t, false),
                        Err(e) => (format!("Could not save the song: {e:#}."), true),
                    };
                    self.send(Event::Called { name: "export".into(), text, is_error });
                }
                Ok(Job::Keep(job)) => {
                    if !self.redos.is_empty() {
                        self.redos.clear();
                        self.send(Event::CanRedo(None));
                    }
                    let from = job.tape_from;
                    let file = job.from_file.clone();
                    let kind = if job.lane == "voice" { "singing".to_string() } else { job.lane.clone() };
                    let rate = render::RATE as f64;
                    let r = self.keep(*job);
                    self.look();
                    match r {
                        Ok((section, text, span)) => {
                            // A file has no place on the tape.
                            let (a, b) = if file.is_some() { (u64::MAX, u64::MAX) } else { (from + (span.0 * rate) as u64, from + (span.1 * rate) as u64) };
                            self.send(Event::Kept { section, from: a, to: b });
                            if let Some(k) = self.kept_undo.take() {
                                let what = match &k.new_idea {
                                    Some(id) => format!("the new idea {}", id.to_uppercase()),
                                    None if text.contains("as a lead:") => "the lead you just kept".to_string(),
                                    None => format!("the {kind} you just kept"),
                                };
                                self.record(what, None, Step::Keep(k));
                            }
                            let text = match &file {
                                Some(name) => format!("From {name}: {}", text),
                                None => text,
                            };
                            self.send(Event::Called { name: "keep".into(), text, is_error: false });
                        }
                        Err(e) => self.send(Event::Called { name: "keep".into(), text: format!("Not kept: {e:#}."), is_error: true }),
                    }
                }
                Ok(Job::Rekeep { section, bpm, best_pass }) => {
                    let (text, is_error) = match self.rekeep(&section, bpm, best_pass) {
                        Ok(t) => (t, false),
                        Err(e) => (format!("Not changed: {e:#}."), true),
                    };
                    if !is_error {
                        if !self.redos.is_empty() {
                            self.redos.clear();
                            self.send(Event::CanRedo(None));
                        }
                        if let Some(k) = self.kept_undo.take() {
                            self.record(format!("the new reading of idea {}", section.to_uppercase()), None, Step::Keep(k));
                        }
                    }
                    self.look();
                    self.send(Event::Called { name: "keep".into(), text, is_error });
                }
                Ok(Job::Select(section)) => {
                    // Only remembered: the song is already rendered, so this is instant.
                    let _ = self.ctx.session.update(|s| {
                        s.loop_cfg.section = section.clone();
                        Ok(())
                    });
                }
                Ok(Job::Refresh) => {}
                Err(RecvTimeoutError::Timeout) => self.prepare_before(),
            }
            self.look();
        }
    }

    /// Takes back the person's last block removal, discard or move, or their
    /// last change to the song, when nothing has changed since.
    /// Puts back a built-in part the person had replaced with their own take.
    fn put_part(&mut self, section: &str, lane: &str) -> anyhow::Result<()> {
        let dir = self.ctx.session.dir.clone();
        let mut all = replaced_parts(&dir);
        let part = all.remove(&format!("{section}/{lane}")).ok_or_else(|| anyhow::anyhow!("that part is not remembered any more"))?;
        let mut song = song::store::load(&dir)?.ok_or_else(|| anyhow::anyhow!("there is no song"))?;
        let before = song.rev;
        let sec = song.section_mut(section).ok_or_else(|| anyhow::anyhow!("that part of the song is gone"))?;
        if lane == "bass" {
            sec.bass = Some(serde_json::from_value(part)?);
        } else {
            sec.parts.insert(lane.to_string(), serde_json::from_value(part)?);
        }
        let saved = song::store::save(&dir, song, &format!("the human brought the built-in {lane} back in {section}"))?;
        song::draft::after_change(&dir, before, saved.rev, "human")?;
        std::fs::write(replaced_path(&dir), serde_json::to_string_pretty(&all)?)?;
        Ok(())
    }

    /// One part's drums, bass or a note part in every other part of the song, in one song version.
    /// Quiet: softer drums with no crash and few fills, a simpler bass. Big: harder drums with a crash and
    /// fills, a busier bass with octave jumps. Normal is in between. Written-out bass notes are left alone.
    fn energy(&mut self, section: &str, level: u8) -> anyhow::Result<String> {
        let dir = self.ctx.session.dir.clone();
        let mut song = song::store::load(&dir)?.ok_or_else(|| anyhow::anyhow!("there is no song"))?;
        let before = song.rev;
        let name = idea_or_part(section);
        let sec = song.section_mut(section).ok_or_else(|| anyhow::anyhow!("that part is gone"))?;
        let was = energy_of(sec).unwrap_or(1);
        let mut what: Vec<&str> = vec![];
        // Everything else in the part rises or falls with it: 2 dB a step, so a Big chorus lifts as a whole.
        let step = (level.min(2) as f32 - was as f32) * 2.0;
        let mut lifted = false;
        if step != 0.0 {
            for t in sec.takes.iter_mut() {
                t.gain_db = (t.gain_db + step).clamp(-24.0, 12.0);
                lifted = true;
            }
            for p in sec.parts.values_mut() {
                p.level_db = (p.level_db + step).clamp(-24.0, 12.0);
                lifted = true;
            }
        }
        if let Some(d) = sec.drums.as_mut() {
            match level {
                0 => {
                    d.intensity = 0.3;
                    d.crash = false;
                    what.push("softer drums, no crash");
                }
                1 => {
                    d.intensity = 0.55;
                    what.push("the drums as usual");
                }
                _ => {
                    d.intensity = 0.92;
                    d.crash = true;
                    if d.fill == "none" || d.fill.is_empty() {
                        d.fill = "end".into();
                    }
                    what.push("harder drums with a crash and a fill");
                }
            }
        }
        if let Some(b) = sec.bass.as_mut().filter(|b| b.notes.is_empty()) {
            b.simpler = level == 0;
            b.busier = level >= 2;
            b.octave_jumps = level >= 2;
            what.push(match level {
                0 => "a simpler bass",
                1 => "the bass as usual",
                _ => "a busier bass",
            });
        }
        if lifted {
            what.push(if step > 0.0 { "the rest a little louder" } else { "the rest a little quieter" });
        }
        anyhow::ensure!(!what.is_empty(), "this part has no drums or bass style to change");
        let word = ENERGY[level.min(2) as usize];
        let saved = song::store::save(&dir, song, &format!("the human made {section} {}", word.to_lowercase()))?;
        song::draft::after_change(&dir, before, saved.rev, "human")?;
        let said = what.join("; ");
        Ok(format!("{name} is {}: {said}. Undo takes it back.", word.to_lowercase()))
    }

    fn everywhere(&mut self, section: &str, lane: &str) -> anyhow::Result<String> {
        let dir = self.ctx.session.dir.clone();
        let mut song = song::store::load(&dir)?.ok_or_else(|| anyhow::anyhow!("there is no song"))?;
        let before = song.rev;
        let src = song.section(section).ok_or_else(|| anyhow::anyhow!("that part is gone"))?.clone();
        let mut ids: Vec<String> = vec![];
        for id in song.order.iter().chain(song.sections.iter().map(|s| &s.id)) {
            if id != section && !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        let mut done: Vec<String> = vec![];
        let mut skipped: Vec<String> = vec![];
        let sound_only = lane != "drums" && lane != "bass" && src.parts.get(lane).is_some_and(|p| p.comp.is_none());
        for id in &ids {
            let Some(sec) = song.section_mut(id) else { continue };
            let name = idea_or_part(id);
            match lane {
                "drums" => {
                    let d = src.drums.clone().ok_or_else(|| anyhow::anyhow!("this part has no drums"))?;
                    if sec.meter != src.meter {
                        skipped.push(format!("{name} (another meter)"));
                        continue;
                    }
                    if d.tab.is_some() && sec.bars != src.bars {
                        skipped.push(format!("{name} (another length, and these drums were changed by hand)"));
                        continue;
                    }
                    sec.drums = Some(d);
                }
                "bass" => {
                    let mut b = src.bass.clone().ok_or_else(|| anyhow::anyhow!("this part has no bass"))?;
                    anyhow::ensure!(b.style.is_some() || b.follow_kick, "its bass notes are written for this part only; pick how it plays (Plays) first");
                    if sec.chords.trim().is_empty() {
                        skipped.push(format!("{name} (no chords yet)"));
                        continue;
                    }
                    b.notes.clear();
                    sec.bass = Some(b);
                }
                _ => {
                    let p = src.parts.get(lane).cloned().ok_or_else(|| anyhow::anyhow!("this part has no {lane}"))?;
                    if sound_only {
                        // Written notes belong to this part: only the sound goes to parts that have this lane.
                        match sec.parts.get_mut(lane) {
                            Some(q) => q.instrument = p.instrument.clone(),
                            None => {
                                skipped.push(format!("{name} (no {lane} part)"));
                                continue;
                            }
                        }
                    } else {
                        if sec.chords.trim().is_empty() {
                            skipped.push(format!("{name} (no chords yet)"));
                            continue;
                        }
                        let mut p = p;
                        p.notes.clear();
                        sec.parts.insert(lane.to_string(), p);
                    }
                }
            }
            done.push(name);
        }
        anyhow::ensure!(!done.is_empty(), "no other part could take it{}", if skipped.is_empty() { String::new() } else { format!(" ({})", skipped.join(", ")) });
        let saved = song::store::save(&dir, song, &format!("the human put the {lane} of {section} in every part"))?;
        song::draft::after_change(&dir, before, saved.rev, "human")?;
        let what = match lane {
            "drums" => "The same drums".to_string(),
            "bass" => "The same bass".to_string(),
            _ if sound_only => format!("The same {lane} sound"),
            _ => format!("The same {lane}"),
        };
        let follow = if lane == "drums" || sound_only { String::new() } else { " Each follows its own chords.".into() };
        let skip = if skipped.is_empty() { String::new() } else { format!(" Left as they were: {}.", skipped.join(", ")) };
        Ok(format!("{what} now in {} more part{}: {}.{follow}{skip} Undo takes it back.", done.len(), if done.len() == 1 { "" } else { "s" }, done.join(", ")))
    }

    /// Remembers which part is looped (instant: the song is already rendered; no tool call).
    fn set_loop_section(&mut self, section: Option<String>) {
        let section = section.filter(|s| !s.is_empty());
        let _ = self.ctx.session.update(|s| {
            s.loop_cfg.section = section.clone();
            Ok(())
        });
    }

    /// Remembers a step Undo can take back, and tells the window its name.
    /// Puts the Mixer back as it was in a snapshot.
    fn apply_mix(&mut self, m: &MixSnap) -> anyhow::Result<()> {
        self.ctx.session.update(|st| {
            st.gains_db = m.gains_db.clone();
            st.mute = m.mute.clone();
            st.solo = m.solo.clone();
            st.pans = m.pans.clone();
            Ok(())
        })
    }

    fn record(&mut self, label: String, then_loop: Option<String>, step: Step) {
        self.undos.push(Undoable { label: label.clone(), then_loop, step });
        if self.undos.len() > 60 {
            self.undos.remove(0);
        }
        self.send(Event::CanUndo(Some(label)));
    }

    /// Where this opening's undo history is written (for looking into after a problem; it is not
    /// read back when the project is opened again).
    fn history_path(&self) -> PathBuf {
        self.ctx.session.dir.join("undo.json")
    }

    /// Writes the undo history to the project folder when it changed.
    fn save_history(&mut self) {
        let Ok(text) = serde_json::to_string(&json!({ "undos": &self.undos, "redos": &self.redos })) else {
            return;
        };
        if text == self.history_saved {
            return;
        }
        let path = self.history_path();
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, &text).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
            self.history_saved = text;
        }
    }

    /// Undo starts empty each time a project is opened: it takes back only what was done since.
    /// A history kept from an earlier opening took back changes the person did not remember
    /// making (a level set by a script, a part an agent had changed since), so the file the last
    /// opening left behind is dropped rather than read.
    fn load_history(&mut self) {
        let _ = std::fs::remove_file(self.history_path());
        self.tell_undo_redo();
    }

    /// Tells the window what Undo and Redo would do next.
    fn tell_undo_redo(&self) {
        self.send(Event::CanUndo(self.undos.last().map(|u| u.label.clone())));
        self.send(Event::CanRedo(self.redos.last().map(|r| r.label.clone())));
    }

    /// Takes back the newest step; Redo can bring it back.
    fn undo(&mut self, hint: Option<String>) -> anyhow::Result<()> {
        let top = self.undos.pop().ok_or_else(|| anyhow::anyhow!("there is nothing more to undo"))?;
        let then_loop = top.then_loop.clone().or(hint);
        match self.undo_step(top.step, then_loop.clone()) {
            Ok(redo) => {
                self.redos.push(Redoable { label: top.label, then_loop, redo });
                Ok(())
            }
            Err(e) => {
                // Something changed the song or the blocks since: the older steps are not safe either.
                self.undos.clear();
                Err(e)
            }
        }
    }

    fn undo_step(&mut self, step: Step, then_loop: Option<String>) -> anyhow::Result<Redo> {
        let dir = self.ctx.session.dir.clone();
        match step {
            Step::Levels { before, after } => {
                self.apply_mix(&before)?;
                Ok(Redo::Levels { before, after })
            }
            Step::Keep(k) => {
                let human = || Some("human".to_string());
                let now = song::store::load(&dir)?.ok_or_else(|| anyhow::anyhow!("there is no song"))?;
                anyhow::ensure!(now.rev == k.after, "the song has changed since then");
                if k.new_idea.is_some() {
                    // Back to what was looping before the idea took over.
                    self.set_loop_section(k.loop_before.clone());
                }
                if k.before > 0 {
                    let out = sj::tools::call(&mut self.ctx, "undo_song", &json!({}), human());
                    anyhow::ensure!(!out.is_error, "{}", out.text.lines().next().unwrap_or("the song could not be stepped back"));
                } else if let Some(id) = &k.new_idea {
                    let out = sj::tools::call(&mut self.ctx, "remove_from_song", &json!({"section": id}), human());
                    anyhow::ensure!(!out.is_error, "{}", out.text.lines().next().unwrap_or("the idea could not be removed"));
                }
                let ideas_now = jam::load_ideas(&dir);
                jam::save_ideas(&dir, &k.ideas)?;
                let loop_after = self.ctx.session.load().ok().and_then(|s| s.loop_cfg.section);
                Ok(Redo::Keep { ideas: ideas_now, loop_after: k.new_idea.clone().or(loop_after), k })
            }
            Step::Song { before, draft } => {
                let now = song::store::load(&dir)?.ok_or_else(|| anyhow::anyhow!("there is no song"))?;
                anyhow::ensure!(now.parent == before, "the song has changed since then");
                let loop_after = self.ctx.session.load().ok().and_then(|s| s.loop_cfg.section);
                let rev = now.rev;
                let out = sj::tools::call(&mut self.ctx, "undo_song", &json!({}), Some("human".to_string()));
                anyhow::ensure!(!out.is_error, "{}", out.text.lines().next().unwrap_or("the song could not be stepped back"));
                if let Ok(Some(after)) = song::store::load(&dir) {
                    self.follow(&now, &after);
                }
                if let Some(draft) = draft {
                    let p = song::draft::path(&dir);
                    match draft {
                        Some(text) => {
                            let _ = std::fs::write(&p, text);
                        }
                        None => {
                            let _ = std::fs::remove_file(&p);
                        }
                    }
                }
                // Undo leaves the loop and playhead where they are; only a loop on a part that the undo
                // took away moves (to the part the change was about, if it is there).
                let looped = self.ctx.session.load().ok().and_then(|st| st.loop_cfg.section.clone());
                if let Some(cur) = looped {
                    let song = song::store::load(&dir).ok().flatten();
                    let has = |id: &str| song.as_ref().is_some_and(|s| s.section(id).is_some());
                    if !has(&cur) {
                        self.set_loop_section(then_loop.filter(|s| has(s)));
                    }
                }
                Ok(Redo::Song { before, rev, loop_after })
            }
            Step::Chains(saved) => {
                anyhow::ensure!(!saved.is_empty(), "there is nothing to undo");
                let st = self.ctx.session.load()?;
                let after: Vec<(String, Vec<Slot>, Vec<(String, u32)>)> = saved
                    .iter()
                    .map(|(t, before, _)| (t.clone(), st.chains.get(t).cloned().unwrap_or_default(), before.iter().map(|s| (s.block.clone(), s.version)).collect()))
                    .collect();
                self.ctx.session.update(|st| {
                    for (t, _, now) in &saved {
                        let cur: Vec<(String, u32)> = st.chains.get(t).map(|v| v.iter().map(|s| (s.block.clone(), s.version)).collect()).unwrap_or_default();
                        anyhow::ensure!(&cur == now, "the blocks have changed since then");
                    }
                    for (t, slots, _) in &saved {
                        st.chains.insert(t.clone(), slots.clone());
                    }
                    Ok(())
                })?;
                Ok(Redo::Chains(after))
            }
        }
    }

    /// Brings back what Undo just took away, and makes it undoable again.
    fn redo(&mut self) -> anyhow::Result<String> {
        let top = self.redos.pop().ok_or_else(|| anyhow::anyhow!("there is nothing to redo"))?;
        match self.redo_step(top.redo) {
            Ok(step) => {
                self.undos.push(Undoable { label: top.label.clone(), then_loop: top.then_loop, step });
                Ok(top.label)
            }
            Err(e) => {
                self.redos.clear();
                Err(e)
            }
        }
    }

    /// After a Redo the loop stays where the person left it; it moves only when the looped part
    /// is gone (or nothing loops and the redone change made a part to loop).
    /// Ideas and the loop follow sections renamed between two song versions.
    fn follow(&mut self, before: &song::Song, after: &song::Song) {
        let map = jam::follow_renames(&self.ctx.session.dir, before, after);
        self.renames = map.clone();
        if map.is_empty() {
            return;
        }
        let _ = self.ctx.session.update(|st| {
            if let Some(cur) = st.loop_cfg.section.clone() {
                if let Some((_, n)) = map.iter().find(|(o, _)| *o == cur) {
                    st.loop_cfg.section = Some(n.clone());
                }
            }
            Ok(())
        });
    }

    /// A section id as it is called after the last rename that was followed.
    fn renamed_to(&self, id: &str) -> String {
        self.renames.iter().find(|(o, _)| o == id).map(|(_, n)| n.clone()).unwrap_or_else(|| id.to_string())
    }

    fn loop_stays_or(&mut self, fallback: Option<String>) {
        let dir = self.ctx.session.dir.clone();
        let song = song::store::load(&dir).ok().flatten();
        let has = |id: &str| song.as_ref().is_some_and(|s| s.sections.iter().any(|x| x.id == id));
        let now = self.ctx.session.load().ok().and_then(|s| s.loop_cfg.section);
        match now {
            Some(id) if has(&id) => {}
            Some(_) => self.set_loop_section(fallback.filter(|f| has(f))),
            None => {
                if song.as_ref().is_none_or(|s| s.order.len() <= 1) {
                    self.set_loop_section(fallback.filter(|f| has(f)));
                }
            }
        }
    }

    fn redo_step(&mut self, r: Redo) -> anyhow::Result<Step> {
        let dir = self.ctx.session.dir.clone();
        match r {
            Redo::Levels { before, after } => {
                self.apply_mix(&after)?;
                Ok(Step::Levels { before, after })
            }
            Redo::Keep { k, ideas, loop_after } => {
                let now = song::store::load(&dir)?.map(|s| s.rev).unwrap_or(0);
                anyhow::ensure!(now == k.before, "the song has changed since then");
                song::store::restore(&dir, k.after)?;
                let _ = song::draft::after_change(&dir, now, k.after, "human");
                jam::save_ideas(&dir, &ideas)?;
                self.loop_stays_or(loop_after);
                Ok(Step::Keep(k))
            }
            Redo::Song { before, rev, loop_after } => {
                let now = song::store::load(&dir)?.map(|s| s.rev).unwrap_or(0);
                anyhow::ensure!(now == before, "the song has changed since then");
                let was = song::store::load(&dir).ok().flatten();
                song::store::restore(&dir, rev)?;
                let _ = song::draft::after_change(&dir, now, rev, "human");
                if let (Some(was), Ok(Some(after))) = (was, song::store::load(&dir)) {
                    self.follow(&was, &after);
                }
                let loop_after = loop_after.map(|l| self.renamed_to(&l));
                self.loop_stays_or(loop_after);
                Ok(Step::Song { before, draft: None })
            }
            Redo::Chains(after) => {
                let before_now = self.ctx.session.load()?.chains;
                self.ctx.session.update(|st| {
                    for (t, _, expect) in &after {
                        let cur: Vec<(String, u32)> = st.chains.get(t).map(|v| v.iter().map(|s| (s.block.clone(), s.version)).collect()).unwrap_or_default();
                        anyhow::ensure!(&cur == expect, "the blocks have changed since then");
                    }
                    for (t, slots, _) in &after {
                        st.chains.insert(t.clone(), slots.clone());
                    }
                    Ok(())
                })?;
                Ok(Step::Chains(
                    after
                        .into_iter()
                        .map(|(t, slots, _)| {
                            let ids = slots.iter().map(|s| (s.block.clone(), s.version)).collect();
                            (t.clone(), before_now.get(&t).cloned().unwrap_or_default(), ids)
                        })
                        .collect(),
                ))
            }
        }
    }

    /// Reads the session and tells the window what changed.
    fn look(&mut self) {
        self.look_inner();
        if self.working.swap(false, std::sync::atomic::Ordering::Relaxed) {
            (self.wake)();
        }
    }

    /// Runs `look` and sends `answer` as soon as the screen shows the change:
    /// before a long render when one is needed, else after the view is sent.
    fn look_then(&mut self, answer: Event) {
        self.answer = Some(answer);
        self.look();
        if let Some(a) = self.answer.take() {
            self.send(a);
        }
    }

    fn look_inner(&mut self) {
        let t0 = std::time::Instant::now();
        self.activity();
        let mut st = match self.ctx.session.load() {
            Ok(s) => s,
            Err(e) => return self.problem(format!("could not read the session: {e:#}")),
        };
        let dir = self.ctx.session.dir.clone();
        let stamp = (mtime(&song::store::current_path(&dir)), mtime(&dir.join("ideas.json")), mtime(&song::draft::path(&dir)), mtime(&song::draft::kept_path(&dir)));
        if self.rev == Some(st.rev) && stamp == self.stamp {
            return;
        }
        if std::env::var_os("SJ_TRACE").is_some() {
            eprintln!("look: rev {:?} -> {}, stamp changed {}", self.rev, st.rev, stamp != self.stamp);
        }
        // Something changed: say so while the sound is rebuilt (not on every retry of a standing problem).
        if self.said.is_empty() {
            self.working.store(true, std::sync::atomic::Ordering::Relaxed);
            (self.wake)();
        }
        let song = match song::store::load(&dir) {
            Ok(s) => s,
            Err(e) => return self.problem(format!("the song cannot be read: {e:#}")),
        };
        // With a song, the song is what plays, always; a selected section is only a loop range.
        let outside = st.loop_cfg.section.as_ref().is_some_and(|id| song.as_ref().is_some_and(|s| !s.order.contains(id) && s.section(id).is_some()));
        self.whole = song.as_ref().is_some_and(|s| !s.order.is_empty()) && !outside;
        // A song of several parts opens playing through, not stuck in the loop it was left on.
        if self.key.is_empty() && st.loop_cfg.section.is_some() && song.as_ref().is_some_and(|s| s.order.len() > 1) {
            let _ = self.ctx.session.update(|s| {
                s.loop_cfg.section = None;
                Ok(())
            });
            st.loop_cfg.section = None;
        }
        // A solo is for listening closely in the moment; left on, the project would open with
        // most of the band silent and no reason on screen.
        if self.key.is_empty() && st.solo.as_ref().is_some_and(|x| !x.is_empty()) {
            let _ = self.ctx.session.update(|s| {
                s.solo = None;
                Ok(())
            });
            st.solo = None;
        }
        // Undo works across a restart for the song itself: its versions are on disk.
        if self.key.is_empty() && self.undos.is_empty() {
            // Only for a change made recently (within 6 hours): an older one (an example song, last
            // week's work) is not what the person has in mind when they open the project and press Undo.
            let recent = std::fs::metadata(song::store::current_path(&self.ctx.session.dir))
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age.as_secs() < 6 * 3600);
            if let Some((now, parent)) = song.as_ref().map(|s| (s, s.parent)).filter(|&(_, p)| p > 0 && recent) {
                // Say what Undo will take back, read from the version it goes back to.
                let label = match song::store::read_version(&self.ctx.session.dir, parent) {
                    Some(then) => crate::ui::undo_words(&then, now),
                    None => "the last change to the song (from before you opened it)".to_string(),
                };
                // The last change was "Don't keep" of an agent's draft: taking it back makes that draft wait for a
                // decision again (it does not quietly keep the agent's version).
                match rejected_draft(&now.note).filter(|&(draft, _)| draft == parent) {
                    Some((_, accepted)) => {
                        let by = song::draft::load(&self.ctx.session.dir).and_then(|a| a.by);
                        let rec = serde_json::to_string(&song::draft::Accepted { rev: accepted, by }).ok();
                        self.record("your \"Don't keep\" (from before you opened it): the agent's changes wait for you to choose again".to_string(), None, Step::Song { before: parent, draft: Some(rec) });
                    }
                    None => self.record(label, None, Step::Song { before: parent, draft: None }),
                }
            }
        }
        let earlier: Option<song::Song> = if self.before && self.whole {
            match song::draft::pending(&dir) {
                Ok(Some((_, Some(mut old)))) if !old.order.is_empty() => {
                    // Read from its version file: give it the project's folder and played tempos, as a loaded song has.
                    old.dir = Some(dir.to_path_buf());
                    old.fill_played_bpm();
                    Some(old)
                }
                _ => None,
            }
        } else {
            None
        };
        if earlier.is_none() {
            self.before = false;
        }
        // While the earlier song plays, its parts and chords are what the timeline shows.
        self.before_song = earlier.clone();
        let played_rev = earlier.as_ref().or(song.as_ref()).map(|s| s.rev).unwrap_or(0);
        // The song's tracks also read files outside the song (the library, samples, blocks): a change there plays too.
        let played_inputs = earlier.as_ref().or(song.as_ref()).map(song::track_render::inputs_stamp).unwrap_or(0);
        let key = if self.whole { format!("{}|song {} {}", blocks_key(&st), played_rev, played_inputs) } else { structure_key(&st) };
        let same = key == self.key;
        if std::env::var_os("SJ_TRACE").is_some() {
            eprintln!("look: song rev {:?}, same {same}, key {key}", song.as_ref().map(|s| s.rev));
        }
        // Opening a project: show the song at once and let the sound follow.
        if let (true, Some(s), true) = (self.whole, &song, self.key.is_empty()) {
            if !self.whole_loops.iter().any(|w| w.0 == whole_key(s)) {
                if let Some(sv) = self.song_view(s) {
                    let frames = (sv.total_s * render::RATE as f64) as usize;
                    let ph = Arc::new(Loops {
                        rate: render::RATE,
                        frames: 1,
                        bpm: sv.sections.first().map(|x| x.tempo).unwrap_or(120.0),
                        beats: 0.0,
                        tracks: vec![kit::Stem { l: vec![0.0], r: vec![0.0] }; SOURCES.len()],
                        about: String::new(),
                    });
                    if let Ok(mut view) = self.view(&st, &ph, song.as_ref(), "opening") {
                        let r = render::RATE as f64;
                        view.frames = frames;
                        view.preparing = true;
                        view.range = view.section.as_ref().and_then(|id| sv.sections.iter().find(|x| &x.id == id)).map(|x| ((x.start_s * r) as usize, (((x.start_s + x.dur_s) * r) as usize).min(frames)));
                        self.send(Event::Updated { view });
                    }
                    // Something to play while the whole song is made: its saved mix, else its first part.
                    let played = earlier.as_ref().unwrap_or(s).clone();
                    // SJ_OPEN_PLAIN=1: open the old way (the whole song before any sound), to measure against.
                    if std::env::var_os("SJ_OPEN_PLAIN").is_some() {
                    } else if !self.quick_open(&st, &played, song.as_ref()) && !song::track_render::has_kept_pieces(&self.ctx.session.dir) {
                        // Only for a song never made here: with its pieces kept the whole song is ready about as soon.
                        self.part_first(&st, &played, song.as_ref());
                    }
                }
            }
        }
        if let (true, Some(s), false) = (self.whole, &song, self.key.is_empty()) {
            let stale = if self.whole_loops.iter().any(|w| w.0 == whole_key(s)) { None } else { self.whole_loops.first().map(|w| w.1.clone()) };
            if let Some(old) = stale {
                if let Ok(view) = self.view(&st, &old, song.as_ref(), "updating") {
                    self.send(Event::Updated { view });
                    if let Some(a) = self.answer.take() {
                        self.send(a);
                    }
                }
            }
        }
        let t_render = std::time::Instant::now();
        let loops = match (self.whole, &song) {
            (true, Some(s)) => self.whole_song(earlier.as_ref().unwrap_or(s)),
            _ => self.ctx.loops(&st),
        };
        let loops = match loops {
            Ok(l) => l,
            Err(e) => return self.problem(format!("{e:#}")),
        };
        match self.view(&st, &loops, song.as_ref(), &key) {
            Ok(mut view) => {
                view.take_env = self.take_env(&loops, view.song.as_deref());
                if std::env::var_os("SJ_TRACE").is_some() {
                    eprintln!("look: view ok, draft {}, sections {:?}", view.song_draft.is_some(), view.song.as_ref().map(|s| s.sections.len()));
                }
                if same {
                    self.rev = Some(st.rev);
                    self.stamp = stamp;
                    self.send(Event::Updated { view });
                    return;
                }
                let t_mix = std::time::Instant::now();
                let free = self.whole_loops.iter().find(|w| Arc::ptr_eq(&w.1, &loops)).map(|w| w.2.clone());
                let built = self.ctx.setup(&st).and_then(|setup| Mix::new(loops, &setup)).map(|mut m| {
                    if let Some(f) = free {
                        m.set_free(f);
                    }
                    m
                });
                match built {
                    Ok(mix) => {
                        if std::env::var_os("SJ_TRACE").is_some() {
                            let ms = |a: std::time::Instant, b: std::time::Instant| b.duration_since(a).as_millis();
                            let now = std::time::Instant::now();
                            eprintln!("timing: rev {} heard after {} ms (reading {} ms, sound {} ms, mixer {} ms)", st.rev, ms(t0, now), ms(t0, t_render), ms(t_render, t_mix), ms(t_mix, now));
                        }
                        if let (true, Some(s)) = (self.whole, &song) {
                            self.save_mix(&st, earlier.as_ref().unwrap_or(s), &mix.loops);
                        }
                        self.key = key;
                        self.rev = Some(st.rev);
                        self.stamp = stamp;
                        self.said.clear();
                        self.send(Event::Built { view, mix: Box::new(mix) });
                    }
                    Err(e) => self.problem(format!("{e:#}")),
                }
            }
            Err(e) => self.problem(format!("{e:#}")),
        }
    }

    /// The loudness over time of each lane that has a recorded take, from the song's own sound (so a
    /// take shows exactly as it plays: stretched, repeated, cut).
    fn take_env(&mut self, loops: &Arc<Loops>, song: Option<&SongView>) -> Option<Arc<Vec<(String, Vec<f32>)>>> {
        let song = song.filter(|s| !s.takes.is_empty())?;
        let at = Arc::as_ptr(loops) as usize;
        if let Some((p, e)) = &self.env_cache {
            if *p == at {
                return Some(e.clone());
            }
        }
        let rate = loops.rate as f64;
        let step = (rate / ENV_HZ as f64).max(1.0) as usize;
        let mut lanes: Vec<String> = song.takes.iter().map(|t| t.0.clone()).collect();
        lanes.sort();
        lanes.dedup();
        let mut out = Vec::new();
        for lane in lanes {
            let Some(i) = render::sources::source_index(&lane) else { continue };
            let Some(stem) = loops.tracks.get(i) else { continue };
            let n = stem.l.len().min(stem.r.len());
            let env: Vec<f32> = (0..n.div_ceil(step))
                .map(|b| {
                    let (a, z) = (b * step, ((b + 1) * step).min(n));
                    (a..z).fold(0.0f32, |m, k| m.max(stem.l[k].abs().max(stem.r[k].abs())))
                })
                .collect();
            out.push((lane, env));
        }
        let e = Arc::new(out);
        self.env_cache = Some((at, e.clone()));
        Some(e)
    }

    /// Writes the song through its blocks to a sound file, at a steady loudness.
    fn export(&mut self, path: &std::path::Path, everything: bool) -> anyhow::Result<String> {
        let dir = self.ctx.session.dir.clone();
        let mut song = song::store::load(&dir)?.ok_or_else(|| anyhow::anyhow!("there is no song yet: keep an idea first"))?;
        let mut st = self.ctx.session.load()?;
        if everything {
            st.mute.clear();
            st.solo = None;
            // The song's own tracks and groups too: "everything" means every one of them.
            for t in &mut song.tracks {
                t.mute = false;
                t.solo = false;
            }
            for b in &mut song.buses {
                b.mute = false;
            }
        }
        let loops = self.whole_song(&song)?;
        let setup = self.ctx.setup(&st)?;
        let r = render::mix::render(&loops, &setup, None, 1, true)?;
        let (mut x, _gain, _before, _after, _limited) = song::balance::to_loudness(&r.audio, render::RATE, -16.0, -1.0);
        // The last chord rings for at most 3 s, fading out over its last 1.5 s.
        if let Ok(perf) = song::perform(&song) {
            let rate = render::RATE as f64;
            let end = ((perf.end_s + 3.0) * rate) as usize;
            if x.l.len() > end {
                x.l.truncate(end);
                x.r.truncate(end);
                let fade = (1.5 * rate) as usize;
                for k in 0..fade.min(end) {
                    let g = k as f32 / fade as f32;
                    x.l[end - 1 - k] *= g;
                    x.r[end - 1 - k] *= g;
                }
            }
        }
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        render::sources::write_wav(path, &x, render::RATE)?;
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let secs = x.l.len() as f64 / render::RATE as f64;
        let mut text = format!("The song is saved as \"{name}\" ({}:{:02}), in the project's exports folder (File > Show in Finder).", (secs / 60.0) as u32, (secs % 60.0) as u32);
        // The file runs on past the last bar while the final notes ring out: say so, or the length looks wrong.
        if let Ok(perf) = song::perform(&song) {
            let tail = secs - perf.end_s;
            if song.ending == "fade" {
                text.push_str(" It fades out at the end, as you set.");
            } else if tail >= 1.5 {
                text.push_str(" (The last chord rings out a little after the end.)");
            }
        }
        // Say when not everything is in the file.
        if let Some(solo) = st.solo.as_ref().filter(|s| !s.is_empty()) {
            text.push_str(&format!(" Only the {} is in it, because it is soloed.", crate::widgets::target_title(solo).to_lowercase()));
        } else {
            let muted: Vec<String> = st.mute.iter().map(|t| crate::widgets::target_title(t).to_lowercase()).collect();
            if !muted.is_empty() {
                text.push_str(&format!(" Left out because muted: {}.", muted.join(", ")));
            }
        }
        Ok(text)
    }

    /// Every part of the whole song, ready to play through the blocks.
    /// Each instrument at a usual level against the drums (a band mix: bass just under the kit, guitar close,
    /// keys further back, a lead or a voice on top). Parts that make no sound are left alone.
    fn balance(&mut self) -> anyhow::Result<String> {
        const TARGET: [(&str, f32, &str); 5] = [("bass", -5.0, "bass"), ("guitar", 0.0, "guitar"), ("keys", -6.0, "keys"), ("lead", 1.0, "lead"), ("voice", 2.0, "voice")];
        let dir = self.ctx.session.dir.clone();
        let st = self.ctx.session.load()?;
        let saved = song::store::load(&dir)?;
        // Lanes that hold the person's own playing: those lead the mix.
        let own: std::collections::BTreeSet<String> = saved.as_ref().map(|s| s.sections.iter().flat_map(|x| x.takes.iter().map(|t| t.lane.clone())).collect()).unwrap_or_default();
        let loops = match &saved {
            Some(song) if !song.order.is_empty() => self.whole_song(song)?,
            _ => self.ctx.loops(&st)?,
        };
        let rate = loops.rate;
        let gain = |s: &str| st.gains_db.get(s).copied().unwrap_or_else(|| render::sources::default_gain_db(s));
        let at = |s: &str| render::sources::SOURCES.iter().position(|x| *x == s);
        // The kit as heard: every drum mic at its level, then the Drums fader.
        let mut kit = kit::Stem { l: vec![0.0; loops.frames], r: vec![0.0; loops.frames] };
        for (i, s) in render::sources::SOURCES.iter().enumerate() {
            if !render::sources::is_drum_bus(s) {
                continue;
            }
            let g = pedal::db_to_lin(gain(s));
            let t = &loops.tracks[i];
            for (k, (l, r)) in t.l.iter().zip(&t.r).enumerate().take(loops.frames) {
                kit.l[k] += l * g;
                kit.r[k] += r * g;
            }
        }
        let drums = render::measure::lufs(&kit, rate) + st.gains_db.get("drums").copied().unwrap_or(0.0);
        let mut level = vec![];
        for (s, t, _) in TARGET {
            let Some(i) = at(s) else { continue };
            let raw = render::measure::lufs(&loops.tracks[i], rate);
            if raw.is_finite() && raw > -60.0 {
                let t = if own.contains(s) { t.max(1.5) } else { t };
                level.push((s, t, raw, gain(s)));
            }
        }
        anyhow::ensure!(!level.is_empty(), "nothing but the drums plays yet");
        // Against the drums; with no drums, against the loudest part.
        let anchor = if drums.is_finite() && drums > -60.0 { drums } else { level.iter().map(|(_, t, raw, g)| raw + g - t).fold(f32::MIN, f32::max) };
        let before = mix_snap(&st);
        let mut louder = vec![];
        let mut quieter = vec![];
        let mut right = vec![];
        let mut new_gains = st.gains_db.clone();
        // One press moves a part by 6 dB at most: a nudge toward a band balance, not a new mix.
        let mut wants: Vec<f32> = level.iter().map(|(_, t, raw, g)| (anchor + t - raw).clamp(g - 6.0, g + 6.0).clamp(-24.0, 6.0)).collect();
        // The person's own playing ends up at least 1 LU above every other part.
        for i in 0..level.len() {
            if !own.contains(level[i].0) {
                continue;
            }
            let top = (0..level.len()).filter(|&j| !own.contains(level[j].0)).map(|j| level[j].2 + wants[j]).fold(f32::MIN, f32::max);
            let need = top + 1.0 - level[i].2;
            if need > wants[i] {
                wants[i] = need.clamp(level[i].3 - 6.0, level[i].3 + 6.0).clamp(-24.0, 6.0);
            }
        }
        let mut moved = false;
        for (k, (s, _t, _raw, g)) in level.iter().enumerate() {
            let want = wants[k];
            let name = crate::widgets::target_title(s).to_lowercase();
            if (want - g).abs() < 0.75 {
                if !own.contains(*s) {
                    right.push(name);
                }
                continue;
            }
            moved = true;
            // His own playing is named once, below, by where it ends up (on top), not by which way its fader moved.
            if !own.contains(*s) {
                if want > *g { louder.push(name) } else { quieter.push(name) }
            }
            new_gains.insert(s.to_string(), (want * 10.0).round() / 10.0);
        }
        if !moved {
            return Ok("The parts already sit well against the drums, so nothing changed.".into());
        }
        self.ctx.session.update(|st| {
            st.gains_db = new_gains.clone();
            Ok(())
        })?;
        let after = mix_snap(&self.ctx.session.load()?);
        self.record("balancing the parts".into(), None, Step::Levels { before, after });
        let list = |v: &Vec<String>| match v.len() {
            0 => String::new(),
            1 => v[0].clone(),
            _ => format!("{} and {}", v[..v.len() - 1].join(", "), v[v.len() - 1]),
        };
        let mut parts = vec![];
        if !louder.is_empty() {
            parts.push(format!("the {} came up", list(&louder)));
        }
        if !quieter.is_empty() {
            parts.push(format!("the {} went down", list(&quieter)));
        }
        let heard: Vec<String> = level.iter().filter(|l| own.contains(l.0)).map(|l| crate::widgets::target_title(l.0).to_lowercase()).collect();
        let mut text = if parts.is_empty() { "Balanced against the drums.".to_string() } else { format!("Balanced against the drums: {}.", parts.join(" and ")) };
        if !heard.is_empty() {
            text.push_str(&format!(" Your {} stays on top.", list(&heard)));
        }
        text.push_str(" Undo puts the levels back.");
        Ok(text)
    }

    fn whole_song(&mut self, song: &song::Song) -> anyhow::Result<Arc<Loops>> {
        let wk = whole_key(song);
        if let Some(i) = self.whole_loops.iter().position(|w| w.0 == wk) {
            let w = self.whole_loops.remove(i);
            let l = w.1.clone();
            self.whole_loops.insert(0, w);
            return Ok(l);
        }
        // Already being made on its own thread ("Before the changes" pressed early): wait for that one.
        let w = match self.prebuild.take() {
            Some((k, rx)) if k == wk => rx.recv().map_err(|_| anyhow::anyhow!("the earlier version could not be made")).and_then(|r| r),
            other => {
                self.prebuild = other;
                make_whole(song, &mut self.stems, &self.ctx.session.dir)
            }
        }?;
        let l = w.1.clone();
        self.whole_loops.insert(0, w);
        self.whole_loops.truncate(self.whole_keep());
        Ok(l)
    }

    /// The key of the song's saved mix with the mixer as it is now.
    fn mix_key(&mut self, st: &State, song: &song::Song) -> Option<u64> {
        let setup = self.ctx.setup(st).ok()?;
        Some(song::saved_mix::key(song, &setup, &sj::song_tools::mix_extra(st)))
    }

    /// Opening a song with a saved mix: plays that at once (Play works, nothing else does until the tracks
    /// are made). Returns whether there was one.
    fn quick_open(&mut self, st: &State, song: &song::Song, shown: Option<&song::Song>) -> bool {
        let Some(k) = self.mix_key(st, song) else { return false };
        let t0 = std::time::Instant::now();
        let kinds = [song::saved_mix::Kind::Window, song::saved_mix::Kind::Song];
        let Some((kind, mix)) = song::saved_mix::load(&self.ctx.session.dir, &kinds, k, render::RATE) else { return false };
        let loops = quick_loops(song, mix);
        let Ok(mut m) = Mix::new(loops.clone(), &render::mix::Setup::default()) else { return false };
        m.fixed = true;
        m.limit = false;
        let Ok(mut view) = self.view(st, &loops, shown, "saved mix") else { return false };
        view.quick = true;
        if std::env::var_os("SJ_TIMES").is_some() {
            eprintln!("[open] saved mix ({kind:?}) ready to play in {} ms", t0.elapsed().as_millis());
        }
        self.send(Event::Built { view, mix: Box::new(m) });
        true
    }

    /// Opening a song with no saved mix: makes the part the playhead is in (and those before it) first and
    /// plays that while the whole song is made.
    fn part_first(&mut self, st: &State, song: &song::Song, shown: Option<&song::Song>) {
        let Some(first) = part_first_order(song, None) else { return };
        let t0 = std::time::Instant::now();
        let mut part = song.clone();
        part.order = first;
        let Ok(perf) = song::perform(song) else { return };
        let Some(end) = perf.placed.get(part.order.len() - 1).map(|p| p.start_s + p.len_s) else { return };
        let Ok(w) = make_whole(&part, &mut self.stems, &self.ctx.session.dir) else { return };
        let frames = (perf.total_s * render::RATE as f64).ceil() as usize;
        let ready = ((end * render::RATE as f64) as usize).min(w.1.frames).min(frames);
        let (rate, bpm, about) = (w.1.rate, w.1.bpm, w.1.about.clone());
        let tracks = Arc::try_unwrap(w.1).map(|l| l.tracks).unwrap_or_else(|l| l.tracks.clone());
        let loops = Arc::new(Loops { rate, frames, bpm, beats: perf.placed.iter().map(|p| p.len_s * p.tempo / 60.0).sum(), tracks, about });
        let Ok(setup) = self.ctx.setup(st) else { return };
        let Ok(mut m) = Mix::new_partial(loops.clone(), &setup, ready) else { return };
        m.set_free(w.2);
        let Ok(mut view) = self.view(st, &loops, shown, "first part") else { return };
        view.ready = Some(ready);
        if std::env::var_os("SJ_TIMES").is_some() {
            eprintln!("[open] first {} of {} parts ready to play in {} ms", part.order.len(), song.order.len(), t0.elapsed().as_millis());
        }
        self.send(Event::Built { view, mix: Box::new(m) });
    }

    /// After a whole song is made: saves its mix (on its own thread) so it plays at once next time.
    fn save_mix(&mut self, st: &State, song: &song::Song, loops: &Arc<Loops>) {
        if std::env::var_os("SJ_OPEN_PLAIN").is_some() {
            return;
        }
        let (Ok(setup), Some(k)) = (self.ctx.setup(st), self.mix_key(st, song)) else { return };
        let dir = self.ctx.session.dir.clone();
        if song::saved_mix::exists(&dir, &[song::saved_mix::Kind::Window], k) {
            return;
        }
        let loops = loops.clone();
        std::thread::spawn(move || {
            let t0 = std::time::Instant::now();
            // A block at a time, straight to 16 bits: no second whole-song copy at full precision.
            if let Ok(mut m) = Mix::new(loops.clone(), &setup) {
                m.set_offline();
                m.limit = true;
                let _ = song::saved_mix::save_made(&dir, song::saved_mix::Kind::Window, k, loops.rate, loops.frames, |l, r| m.process(l, r, None, None));
            }
            if std::env::var_os("SJ_TIMES").is_some() {
                eprintln!("[open] mix saved for next time in {} ms", t0.elapsed().as_millis());
            }
        });
    }

    /// How many whole-song sounds to hold: two while an agent's song draft waits (so the person can switch
    /// between it and the version before it at once) and the window uses under a third of the Mac's memory (the
    /// share at which an `sj` process stops itself), else one.
    fn whole_keep(&self) -> usize {
        let waiting = song::draft::path(&self.ctx.session.dir).exists();
        if waiting && song::guard::footprint() < song::guard::physical() / 3 { 2 } else { 1 }
    }

    /// While nothing else is happening and an agent's song draft waits: make the version before it on its own
    /// thread, so that "Before the changes" only swaps the two. A finished one is put in place here too.
    fn prepare_before(&mut self) {
        if let Some((k, rx)) = self.prebuild.take() {
            match rx.try_recv() {
                Ok(Ok(w)) => {
                    if self.want_before == Some(k) {
                        // The person asked for it while it was being made: play it now.
                        self.want_before = None;
                        if !self.whole_loops.iter().any(|x| x.0 == k) {
                            self.whole_loops.insert(0, w);
                            self.whole_loops.truncate(self.whole_keep().max(1));
                        }
                        self.before = true;
                        self.rev = None;
                        self.look();
                        let (text, is_error) = if self.before { ("Now playing the song as it was before your agent's changes.", false) } else { ("There is no earlier version to compare with: the song as it is now is the only one.", true) };
                        self.send(Event::Called { name: "before".into(), text: text.into(), is_error });
                    } else if self.whole_keep() > 1 && !self.whole_loops.iter().any(|x| x.0 == k) {
                        self.whole_loops.truncate(1);
                        self.whole_loops.push(w);
                    }
                }
                Ok(Err(e)) => {
                    eprintln!("the version before the agent's changes could not be made ahead: {e:#}");
                    if self.want_before.take() == Some(k) {
                        self.send(Event::Called { name: "before".into(), text: format!("The song as it was before your agent's changes could not be made: {e:#}"), is_error: true });
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => self.prebuild = Some((k, rx)),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
            }
            return;
        }
        if !self.whole || self.before || self.whole_keep() < 2 {
            return;
        }
        let Some(old) = self.earlier_song() else { return };
        let wk = whole_key(&old);
        if self.prebuilt_for == Some(wk) || self.whole_loops.iter().any(|w| w.0 == wk) {
            return;
        }
        self.start_prebuild(old, wk);
    }

    /// The song as it was before the agent's waiting draft, ready to play, when there is one with parts in order.
    fn earlier_song(&self) -> Option<song::Song> {
        let dir = self.ctx.session.dir.clone();
        let Ok(Some((_, Some(mut old)))) = song::draft::pending(&dir) else { return None };
        if old.order.is_empty() {
            return None;
        }
        old.dir = Some(dir);
        old.fill_played_bpm();
        Some(old)
    }

    /// Makes `old`'s whole-song sound on its own thread (with its own stem cache); `prepare_before` collects it.
    fn start_prebuild(&mut self, old: song::Song, wk: u64) {
        let dir = self.ctx.session.dir.clone();
        self.prebuilt_for = Some(wk);
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().name("before-the-changes".into()).spawn(move || {
            let mut stems = song::render::StemCache::default();
            let _ = tx.send(make_whole(&old, &mut stems, &dir));
        });
        if spawned.is_ok() {
            self.prebuild = Some((wk, rx));
        }
    }

    /// The song laid out in time. Worked out once per song version.
    fn song_view(&mut self, song: &song::Song) -> Option<Arc<SongView>> {
        if let Some((rev, v)) = &self.song_view {
            if *rev == song.rev {
                return Some(v.clone());
            }
        }
        // The earlier song (heard with "Before") is read from its own version file.
        let args = if self.before_song.as_ref().is_some_and(|b| b.rev == song.rev) { json!({ "version": song.rev }) } else { json!({}) };
        let out = sj::tools::call(&mut self.ctx, "get_song_events", &args, Some("window".to_string()));
        let bad = out.is_error;
        let Some(d) = out.data.filter(|_| !bad) else {
            // The notes could not be worked out. Still draw the parts, and say why.
            let why = out.text.lines().next().unwrap_or("").trim().to_string();
            return Some(Arc::new(Self::bare_song_view(song, why)));
        };
        let f = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
        let mut v = SongView { rev: song.rev, title: song.title.clone(), key: song.key.clone(), key_set: song.key_set, total_s: f(&d, "end_s").max(0.1), order: song.order.clone(), all: song.sections.iter().map(|s| s.id.clone()).collect(), ..Default::default() };
        for p in d.get("sections").and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[]) {
            let id = p.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let model = song.section(&id);
            let chords = model.map(|s| s.chords.clone()).unwrap_or_default();
            let bass = model.and_then(|s| s.bass.as_ref()).map(|b| b.style.clone().unwrap_or_default());
            let drums = model.is_some_and(|s| s.drums.is_some());
            v.sections.push(SecView { start_s: f(p, "start_s"), dur_s: f(p, "dur_s"), bars: f(p, "bars") as u32, tempo: f(p, "tempo"), chords, bass, drums, beats: model.map(|s| s.meter[0]).unwrap_or(4), parts: model.map(note_parts).unwrap_or_default(), bar_q: model.map(bar_q).unwrap_or(4.0), play: model.map(lane_play).unwrap_or_default(), energy: model.and_then(energy_of), id });
        }
        for lane in ["kick", "snare", "hats", "cymbals", "toms", "bass", "guitar", "keys", "lead", "voice"] {
            let ev: Vec<[f32; 4]> = d
                .get("lanes")
                .and_then(|l| l.get(lane))
                .and_then(|x| x.as_array())
                .map(|a| a.iter().map(|e| [f(e, "t_s") as f32, f(e, "dur_s") as f32, f(e, "key") as f32, f(e, "vel") as f32]).collect())
                .unwrap_or_default();
            v.lanes.push((lane.to_string(), ev));
        }
        for t in d.get("takes").and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[]) {
            let s = |k: &str| t.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            // A take is drawn only inside its own part: past the part's end it is not heard.
            let (start, mut dur) = (f(t, "start_s"), f(t, "dur_s"));
            if let Some(p) = v.sections.iter().find(|p| p.id == s("section") && start >= p.start_s - 0.01 && start < p.start_s + p.dur_s) {
                dur = dur.min(p.start_s + p.dur_s - start);
            }
            v.takes.push((s("lane"), start as f32, dur as f32, s("name")));
            v.take_ids.push((s("section"), s("id")));
            v.take_loops.push(t.get("looped").and_then(|x| x.as_bool()).unwrap_or(false));
        }
        v.ending = song.ending.clone();
        let v = Arc::new(v);
        self.song_view = Some((song.rev, v.clone()));
        Some(v)
    }

    /// The song's parts laid end to end from the model alone, with no notes.
    fn bare_song_view(song: &song::Song, why: String) -> SongView {
        let ids: Vec<String> = if song.order.is_empty() { song.sections.iter().map(|x| x.id.clone()).collect() } else { song.order.clone() };
        let mut v = SongView { rev: song.rev, title: song.title.clone(), key: song.key.clone(), key_set: song.key_set, order: song.order.clone(), all: song.sections.iter().map(|x| x.id.clone()).collect(), ..Default::default() };
        let mut at = 0.0;
        for id in ids {
            let Some(sec) = song.section(&id) else { continue };
            let beats = sec.bars as f64 * sec.meter[0] as f64 * 4.0 / (sec.meter[1].max(1) as f64);
            let dur = beats * 60.0 / sec.tempo.max(20.0);
            let bass = sec.bass.as_ref().map(|b| b.style.clone().unwrap_or_default());
            v.sections.push(SecView { start_s: at, dur_s: dur, bars: sec.bars, tempo: sec.tempo, chords: sec.chords.clone(), bass, drums: sec.drums.is_some(), beats: sec.meter[0], parts: note_parts(sec), bar_q: bar_q(sec), play: lane_play(sec), energy: energy_of(sec), id });
            at += dur;
        }
        v.total_s = at.max(0.1);
        v.ending = song.ending.clone();
        v.note = Some(if why.is_empty() { "The notes of this song could not be worked out.".to_string() } else { why });
        v
    }

    /// Makes a bass part out of a kept guitar take (the owner has no bass).
    fn to_bass(dir: &std::path::Path, take: &mut jam::Take) -> anyhow::Result<String> {
        let x = render::sources::load_wav_mono(&dir.join(&take.file), render::RATE)?;
        let made = bass::from_take(&x, render::RATE, &bass::Options::default())?;
        let replay = take.single_line && !made.bass_notes.is_empty() && made.replayed.l.iter().any(|v| v.abs() > 1e-4);
        let file = format!("takes/{}-bass.wav", take.id);
        let mut stem = if replay { made.replayed.clone() } else { made.shifted.clone() };
        stem.l.resize(x.len(), 0.0);
        stem.r.resize(x.len(), 0.0);
        render::sources::write_wav(&dir.join(&file), &stem, render::RATE)?;
        take.file = file;
        Ok(if replay {
            format!("Played again on the sampled bass ({} notes read).", made.bass_notes.len())
        } else {
            "Moved down an octave and shaped like a bass.".to_string()
        })
    }

    fn keep(&mut self, job: KeepJob) -> anyhow::Result<(String, String, (f64, f64))> {
        let dir = self.ctx.session.dir.clone();
        let genre = job.genre.clone();
        // Played alone (no bar line) with an idea selected: read freely first; only a melody takes the
        // idea's tempo, chords keep their own.
        let alone = job.lead_if_line && job.bar_line.is_none();
        // The tempos of the person's other ideas: a free reading that could go several ways takes theirs.
        let hint_bpm: Vec<f64> = jam::load_ideas(&dir).iter().map(|i| i.take.bpm).filter(|b| *b > 0.0).collect();
        let opts = jam::Options { genre: genre.clone(), known_bpm: if alone { None } else { job.known_bpm }, tighten: job.tighten, bar_line: job.bar_line, hint_bpm: hint_bpm.clone(), ..Default::default() };
        // The check that the playing really was at the drummer's tempo needs only the audio: read it on
        // another thread while the keep runs, so a keep over a loop costs about the same as one without.
        let hints_for_check = hint_bpm.clone();
        let tempo_read = job.known_bpm.map(|known| {
            let rate = render::RATE as f64;
            let a = ((job.rough.0 - 0.3).max(0.0) * rate) as usize;
            let b = (((job.rough.1 + 0.3) * rate) as usize).min(job.audio.len());
            let clip: Vec<f32> = if b > a { job.audio[a..b].to_vec() } else { Vec::new() };
            std::thread::spawn(move || -> Option<f64> {
                if clip.len() <= render::RATE as usize * 2 {
                    return None;
                }
                let read = analyze::analyze(&clip, render::RATE, &analyze::AnalyzeOptions::default());
                let grid = read.grid?;
                let fits = |bpm: f64| [0.5, 2.0 / 3.0, 1.0, 1.5, 2.0].iter().any(|r| (bpm / known / r - 1.0).abs() < 0.045);
                let top: Vec<f64> = grid.candidates.iter().take(3).map(|c| c.bpm).collect();
                if std::env::var_os("SJ_TRACE").is_some() {
                    eprintln!("keep: tempo check against {known}: top {top:?}");
                }
                // Judged by the best reading only: a third guess at 3/4 of the loop's tempo is no proof
                // that the playing was at the loop's tempo (a strum at 110 over 130 reads 110, 150, 99).
                // The tempo of the person's other ideas settles a reading that could go several ways.
                let cands: Vec<(f64, f32)> = grid.candidates.iter().map(|c| (c.bpm, c.score)).collect();
                let best = jam::hinted_tempo(grid.bpm, &cands, &hints_for_check).or(top.first().copied());
                best.filter(|c| !fits(*c)).map(|c| c.round())
            })
        });
        let mut take = jam::keep(&job.audio, render::RATE, job.rough, &opts, &dir)?;
        let mut job = job;
        let mut as_lead = false;
        if std::env::var_os("SJ_TRACE").is_some() {
            eprintln!("keep: lead_if_line {} single_line {} bars {} bpm {} onto {:?} known {:?} bar_line {:?}", job.lead_if_line, take.single_line, take.bars, take.bpm, job.onto, job.known_bpm, job.bar_line);
        }
        if job.lead_if_line {
            if take.single_line {
                job.lane = "lead".into();
                as_lead = true;
                if alone {
                    let at_idea = jam::Options { known_bpm: job.known_bpm, ..opts.clone() };
                    take = jam::keep(&job.audio, render::RATE, job.rough, &at_idea, &dir)?;
                }
            } else {
                job.onto = None;
                job.loop_at = None;
                if alone {
                    job.known_bpm = None;
                }
            }
        }
        let span = (take.from_s, take.to_s);
        let lane = job.lane.clone();
        // A take played over a loop may have started at any of its bars; turn
        // it so that it sits where it was played.
        if let (Some(_), Some((at, len)), Some(bpm)) = (&job.onto, job.loop_at, job.known_bpm) {
            let rate = render::RATE as f64;
            let bar = rate * 60.0 / bpm * 4.0;
            let pos = (at + (take.from_s - job.round_trip) * rate).rem_euclid(len.max(1.0));
            let bars_in_loop = (len / bar).round().max(1.0) as i64;
            let first = ((pos / bar).round() as i64).rem_euclid(bars_in_loop);
            jam::rotate(&dir, &take, first as u32)?;
        }
        let mut more = String::new();
        if lane == "bass" {
            more = Self::to_bass(&dir, &mut take)?;
        }
        // Kept at the drummer's tempo: check that the playing really was at that tempo.
        let read_own = tempo_read.and_then(|h| h.join().ok()).flatten();
        let mut own_tempo: Option<f64> = if job.known_bpm.is_some() { read_own } else { None };
        // A new idea played at its own tempo, not the drummer's: keep it at the tempo it was played
        // (squeezing it into the drummer's smears the chords over the bar lines), and let the
        // practice drummer follow it.
        let mut own_kept: Option<(f64, f64)> = None;
        let mut own_practice = false;
        if let (Some(_), Some(known), None) = (own_tempo, job.known_bpm, job.onto.as_ref()) {
            // Read it freely (the full reading, with its bar checks), not just the first tempo guess.
            let again = jam::Options { genre: genre.clone(), known_bpm: None, tighten: job.tighten, bar_line: None, hint_bpm: hint_bpm.clone(), ..Default::default() };
            let fits_known = |bpm: f64| [0.5, 2.0 / 3.0, 1.0, 1.5, 2.0].iter().any(|r| (bpm / known / r - 1.0).abs() < 0.045);
            let free = jam::keep(&job.audio, render::RATE, job.rough, &again, &dir).ok();
            if std::env::var_os("SJ_TRACE").is_some() {
                eprintln!("keep: free reading {:?}", free.as_ref().map(|t| (t.bpm, t.bars)));
            }
            if let Some(t) = free.filter(|t| !fits_known(t.bpm)) {
                let own = t.bpm.round();
                take = t;
                if lane == "bass" {
                    more = Self::to_bass(&dir, &mut take)?;
                }
                own_kept = Some((own, known));
                own_tempo = None;
                let practice = song::store::load(&dir).ok().flatten().map(|s| s.sections.is_empty()).unwrap_or(true);
                own_practice = practice;
                if practice {
                    let _ = self.ctx.session.update(|st| {
                        st.loop_cfg.bpm = Some(own);
                        Ok(())
                    });
                }
            }
        }
        if take.tightened && take.moved_ms.0 > 28.0 && job.known_bpm.is_some() && own_tempo.is_none() && own_kept.is_none() {
            more = format!("The timing was loose; another go may sound better. {more}");
        }
        let cur = song::store::load(&dir)?;
        let mut ideas = jam::load_ideas(&dir);
        let ideas_before = ideas.clone();
        let loop_before = self.ctx.session.load().ok().and_then(|st| st.loop_cfg.section.clone());
        let onto = job.onto.as_ref().filter(|id| cur.as_ref().map(|s| s.section(id).is_some()).unwrap_or(false)).cloned();
        let (section, mut text) = match onto {
            Some(id) => {
                let mut song = cur.context("the song is gone")?;
                let sec = song.sections.iter_mut().find(|s| s.id == id).context("that idea is gone")?;
                let had = sec.bars;
                // An idea came from the person's own playing; anything else is a part somebody wrote.
                let is_idea = ideas.iter().any(|i| i.section == id);
                let word = if is_idea { "idea" } else { "part" };
                if let Some(own) = own_tempo {
                    more = format!("It sounded like you played at about {own:.0} bpm, but the {word} is at {:.0}: it was fitted to that. {more}", sec.tempo);
                }
                jam::layer(sec, &take, &lane)?;
                // Played again to replace an earlier take: that one comes off (Undo brings it back).
                let mut replaced = false;
                if let Some(old) = job.replace.as_ref().filter(|o| **o != take.id) {
                    let n = sec.takes.len();
                    sec.takes.retain(|t| t.id != *old);
                    replaced = sec.takes.len() < n;
                }
                let mut new_key = None;
                if sec.chords.trim().is_empty() && lane == "guitar" && !take.single_line && !take.chords.trim().is_empty() {
                    sec.chords = refit_chords(&take.chords, take.bars.max(1), sec.bars.max(1), sec.meter[0].max(1) as u32);
                    let style = ideas.iter().find(|i| i.section == id).and_then(|i| i.band.bass.first()).map(|b| b.name.clone());
                    if let (None, Some(style)) = (&sec.bass, style) {
                        sec.bass = serde_json::from_value(json!({ "style": style, "follow_kick": false })).ok();
                    }
                    more = format!("The chords were read from it ({}), and a bass player joined. {more}", sec.chords);
                    new_key = Some((take.key.clone(), take.key_sure));
                }
                // Say what happened to a take that is not the idea's length.
                let bars = |n: u32| format!("{n} bar{}", if n == 1 { "" } else { "s" });
                // A last note ringing over the bar line is not an extra bar.
                let past = take.onsets.iter().filter(|o| o.0 >= (had * take.beats_per_bar) as f64 + 0.5).count();
                // Nor is one landing note or chord on the next "one".
                // And playing along with a loop, spilling into the next time round by
                // up to a bar is how everybody ends a phrase: not worth three sentences.
                let _ = past;
                let tail_only = sec.bars == had && take.bars > had && (past == 0 || take.bars == had + 1);
                if tail_only {
                } else if take.bars > had && sec.bars == had {
                    more = format!("Only its first {} are used (the {word} is {} long). {more}", bars(had), bars(had));
                } else if take.bars > had {
                    more = format!("The {word} is now {} long to fit it. {more}", bars(take.bars));
                } else if take.bars < had {
                    more = format!("It repeats under the {word}'s {}. {more}", bars(had));
                }
                if replaced {
                    more = format!("It replaces your earlier take (Undo brings that one back). {more}");
                }
                if let Some((n, of)) = take.pass {
                    let nth = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth"].get(n.saturating_sub(1) as usize).copied().unwrap_or("last");
                    more = format!("Your {nth} try of {of} was the cleanest, so that one is used. {more}");
                }
                let before = song.rev;
                let saved = song::store::save(&dir, song, &format!("the human added a {lane} take to {id}"))?;
                // The person's own change: not a draft waiting for the person.
                song::draft::after_change(&dir, before, saved.rev, "human")?;
                self.kept_undo = Some(KeepUndo { before, after: saved.rev, ideas: ideas_before.clone(), new_idea: None, loop_before: None });
                if let Some(i) = ideas.iter_mut().find(|i| i.section == id) {
                    i.layers.push(take.clone());
                    // The idea's key is the one its chords were read in.
                    if let Some((key, sure)) = new_key {
                        i.take.key = key;
                        i.take.key_sure = sure;
                    }
                }
                jam::save_ideas(&dir, &ideas)?;
                let shown = if tail_only { had } else { take.bars };
                let said = if replaced {
                    let place = { let _ = is_idea; part_title(&id) };
                    more = more.replace("It replaces your earlier take (Undo brings that one back). ", "");
                    format!("Recorded your {lane} in {place} again: {}. Undo brings the old take back.", bars(shown))
                } else if as_lead && is_idea {
                    format!("Your melody went on top of {} as a lead: {}.", idea_or_part(&id), bars(shown))
                } else if is_idea {
                    format!("Added on top of idea {}: {} of {lane}.", id.to_uppercase(), bars(shown))
                } else {
                    format!("Kept your {lane} take on {}: {}.", part_title(&id), bars(shown))
                };
                (id.clone(), said)
            }
            None => {
                let band = jam::band_for(&take, genre.as_deref(), 4)?;
                let id = {
                    // A letter once used (even by a discarded idea) is not used again.
                    let used = jam::load_ideas(&dir);
                    let taken = |id: &str| cur.as_ref().map(|s| s.sections.iter().any(|x| x.id == id)).unwrap_or(false) || used.iter().any(|i| i.section == id || i.letter.as_deref() == Some(id));
                    ('a'..='z').map(|c| c.to_string()).find(|id| !taken(id)).unwrap_or_else(|| jam::next_idea_id(cur.as_ref()))
                };
                // A sung or single-note line does not say what the chords are, and a guess
                // gives the bass wrong notes: the idea starts with the drummer only.
                let melody_only = lane == "voice" || (lane == "lead" && take.single_line);
                let bass_style = if lane == "bass" || melody_only { None } else { band.bass.first().map(|b| b.name.clone()) };
                let mut sec = jam::section(&id, &take, &lane, band.grooves.first(), bass_style.as_deref(), genre.as_deref())?;
                if melody_only {
                    sec.chords = String::new();
                    sec.bass = None;
                }
                // A single-note riff gives root notes, not major or minor: a guessed third
                // would put wrong notes in the bass, so only the roots are kept.
                let roots = (!melody_only && take.single_line && lane != "bass").then(|| bar_roots(&sec.chords));
                if let Some(r) = &roots {
                    sec.chords = r.clone();
                }
                let before = cur.as_ref().map(|s| s.rev).unwrap_or(0);
                let shaped = cur.as_ref().is_some_and(song_shaped);
                let mut song = jam::into_song(cur, sec, &take, genre.as_deref().unwrap_or("rock"));
                if shaped {
                    song.order.retain(|x| x != &id);
                }
                let saved = song::store::save(&dir, song, &format!("the human kept idea {id}"))?;
                song::draft::after_change(&dir, before, saved.rev, "human")?;
                self.kept_undo = Some(KeepUndo { before, after: saved.rev, ideas: ideas_before.clone(), new_idea: Some(id.clone()), loop_before: loop_before.clone() });
                let mut says = take.says();
                if melody_only {
                    says = says.replacen(&format!(": {}.", take.chords), ". No chords yet, so only the drummer plays along: play chords on top and they are read from that, or type them on the card.", 1);
                }
                if roots.is_some() {
                    says = says.replacen(&format!(": {}.", take.chords), ". It is a single-note line, so the band follows its root notes.", 1);
                }
                // The status line stays short: the chords, timing details and other tempos are on the card.
                says = says.replacen(&format!(": {}.", take.chords), ".", 1);
                says = says.split(". ").filter(|s| !s.starts_with("Timing tightened") && !s.starts_with("If the tempo is wrong")).collect::<Vec<_>>().join(". ");
                if !says.ends_with('.') {
                    says.push('.');
                }
                says = says.replacen("Kept ", &format!("New idea {}: kept ", id.to_uppercase()), 1);
                if shaped {
                    says.push_str(" It is not in the song (the song already has its shape): \"Put it in the song\" on its card adds it.");
                }
                // Fast single notes are often read at twice the speed they were played.
                if take.single_line && job.known_bpm.is_none() && take.bpm > 125.0 {
                    if let Some(half) = take.other_tempos.iter().find(|t| (**t * 2.0 - take.bpm).abs() < take.bpm * 0.04) {
                        says.push_str(&format!(" If that is twice as fast as you played, click \"{half:.0} bpm\" on its card."));
                    }
                }
                if let Some((own, known)) = own_kept {
                    says = if own_practice {
                        format!("{says} You played at about {own:.0} bpm, not the drummer's {known:.0}, so it was kept at your tempo and the drummer follows it.")
                    } else {
                        format!("{says} That is your own tempo (the loop is {known:.0}).")
                    };
                    // First, so the card offers the drummer's tempo as a one-click fix.
                    take.other_tempos.retain(|t| (t - known).abs() >= 1.5);
                    take.other_tempos.insert(0, known);
                    if !own_practice {
                        take.loop_bpm = Some(known);
                    }
                }
                if let Some(own) = own_tempo {
                    if !take.other_tempos.iter().any(|t| (t - own).abs() < 1.5) {
                        take.other_tempos.insert(0, own);
                    }
                    says = format!("{says} It sounded like you played at about {own:.0} bpm, not the drummer's {:.0}: it was kept at the drummer's tempo. If it sounds wrong, set it right with \"Tempo wrong?\" on the card.", job.known_bpm.unwrap_or(0.0));
                }
                take.with_drummer = (job.known_bpm.is_some() && own_kept.is_none() && own_tempo.is_none()) || (own_kept.is_some() && own_practice);
                // A different key from the other ideas: said once, when it matters (the card shows it too).
                {
                    // Every part is judged by its chords (written parts too), so this agrees with the Song tab.
                    let mine = idea_key(&take.chords, &take.key);
                    let mut keys: Vec<String> = song_keys(Some(&*saved_song_or_none(&self.ctx.session.dir)), &id);
                    if keys.is_empty() {
                        keys = ideas.iter().filter(|i| i.section != id).map(|i| idea_key(&i.take.chords, &i.take.key)).collect();
                    }
                    keys.sort();
                    if let Some(k) = keys.chunk_by(|a, b| a == b).max_by_key(|c| c.len()).map(|c| c[0].clone()).filter(|k| key_sig(&mine).is_some() && !sits_with(&take.chords, &mine, k)) {
                        says.push_str(&format!(" It is in {mine}; the rest of the song is in {k}, so the key changes where they meet."));
                    }
                }
                // A long recording (a dropped file, a long jam) makes one long part: say so, and how to shorten it.
                let longest_other = ideas.iter().filter(|i| i.section != id).map(|i| i.take.bars).max().unwrap_or(0);
                if take.bars > 16 && longest_other > 0 && take.bars > longest_other * 2 {
                    says.push_str(&format!(
                        " It is {} bars long, much longer than your other ideas; Length in its own tab (double-click its name on the Song tab) shortens it.",
                        take.bars
                    ));
                }
                let first = ideas.is_empty();
                ideas.retain(|i| i.section != id);
                ideas.push(jam::Idea { section: id.clone(), take, lane, genre, band, layers: vec![], letter: Some(id.clone()) });
                jam::save_ideas(&dir, &ideas)?;
                // The first idea becomes the loop, so the groove goes on with the band behind it.
                // Later ones wait: what plays does not change under the person's hands.
                if first {
                    self.set_loop_section(Some(id.clone()));
                } else {
                    says.push_str(" Press Loop on its card to hear it with the band.");
                }
                (id, says)
            }
        };
        if !more.trim().is_empty() {
            text.push(' ');
            text.push_str(more.trim());
        }
        self.rev = None;
        Ok((section, text, span))
    }

    fn rekeep(&mut self, section: &str, bpm: Option<f64>, best_pass: bool) -> anyhow::Result<String> {
        let dir = self.ctx.session.dir.clone();
        let mut ideas = jam::load_ideas(&dir);
        let ideas_before = ideas.clone();
        let i = ideas.iter().position(|i| i.section == section).context("that idea is gone")?;
        let idea = ideas[i].clone();
        let played = render::sources::load_wav_mono(&dir.join(&idea.take.played_file), render::RATE)?;
        // Quiet before and after, as on the tape.
        let lead = render::RATE as usize / 2;
        let mut audio = vec![0.0f32; lead];
        audio.extend_from_slice(&played);
        audio.extend(std::iter::repeat(0.0).take(render::RATE as usize));
        let opts = jam::Options { genre: idea.genre.clone(), known_bpm: bpm, tighten: idea.take.tightened, best_pass, ..Default::default() };
        let mut take = jam::keep(&audio, render::RATE, (0.0, audio.len() as f64 / render::RATE as f64), &opts, &dir)?;
        if idea.lane == "bass" {
            Self::to_bass(&dir, &mut take)?;
        }
        if bpm.is_some() {
            take.with_drummer = true;
        }
        let mut band = jam::band_for(&take, idea.genre.as_deref(), 4)?;
        let bass_style = if idea.lane == "bass" { None } else { band.bass.first().map(|b| b.name.clone()) };
        let mut new = jam::section(section, &take, &idea.lane, band.grooves.first(), bass_style.as_deref(), idea.genre.as_deref())?;
        if idea.lane == "guitar" && take.single_line {
            // As when it was first kept: a single-note line gives the band its root notes.
            new.chords = bar_roots(&new.chords);
        }
        let mut song = song::store::load(&dir)?.context("the song is gone")?;
        let sec = song.sections.iter_mut().find(|s| s.id == section).context("that idea is no longer in the song")?;
        // What the person set by hand stays: only the reading of the playing changes.
        let mut stays = Vec::new();
        let read_chords = |c: &str| c.trim() == idea.take.chords.trim() || c.trim() == roots_only(&idea.take.chords).trim() || c.trim() == bar_roots(&idea.take.chords).trim();
        if !read_chords(&sec.chords) && !sec.chords.trim().is_empty() {
            new.chords = refit_chords(&sec.chords, sec.bars.max(1), new.bars.max(1), sec.meter[0].max(1) as u32);
            stays.push("chords");
        }
        let groove_of = |d: &Option<song::DrumPart>| d.as_ref().and_then(|d| d.groove.clone()).filter(|g| !g.is_empty());
        if sec.drums.is_none() != idea.band.grooves.is_empty() || groove_of(&sec.drums) != idea.band.grooves.first().map(|g| g.id.clone()) {
            new.drums = sec.drums.clone();
            if let Some(g) = groove_of(&sec.drums).and_then(|id| idea.band.grooves.iter().find(|g| g.id == id).cloned()) {
                // The drummer the person chose stays first, where its chip was.
                band.grooves.retain(|x| x.id != g.id);
                band.grooves.insert(0, g);
            }
            stays.push("drummer");
        }
        let style_of = |b: &Option<song::BassPart>| b.as_ref().and_then(|b| b.style.clone()).filter(|g| !g.is_empty());
        if idea.lane != "bass" && (sec.bass.is_none() != idea.band.bass.is_empty() || style_of(&sec.bass) != idea.band.bass.first().map(|b| b.name.clone())) {
            new.bass = sec.bass.clone();
            if let Some(b) = style_of(&sec.bass).and_then(|n| idea.band.bass.iter().find(|b| b.name == n).cloned()) {
                band.bass.retain(|x| x.name != b.name);
                band.bass.insert(0, b);
            }
            stays.push("bass");
        }
        *sec = new;
        let before = song.rev;
        let saved = song::store::save(&dir, song, &format!("the human kept idea {section} again"))?;
        song::draft::after_change(&dir, before, saved.rev, "human")?;
        // Short, and the card shows the chords as they now are.
        let mut says = format!("Idea {}: read again at {:.0} bpm, {} in {}.", section.to_uppercase(), take.bpm, if take.bars == 1 { "1 bar".to_string() } else { format!("{} bars", take.bars) }, take.key);
        if !stays.is_empty() {
            says.push_str(&format!(" Your {} stayed as you set {}.", list_words(&stays), if stays.len() == 1 && stays[0] != "chords" { "it" } else { "them" }));
        }
        ideas[i] = jam::Idea { take, band, layers: vec![], ..idea };
        jam::save_ideas(&dir, &ideas)?;
        // The new reading is written to new files, so the old version of the song still fits
        // the old ones: Undo puts the idea back as it was.
        self.kept_undo = Some(KeepUndo { before, after: saved.rev, ideas: ideas_before, new_idea: None, loop_before: None });
        self.rev = None;
        Ok(says)
    }

    fn problem(&mut self, text: String) {
        if std::env::var_os("SJ_TRACE").is_some() {
            eprintln!("problem: {text}");
        }
        if text != self.said {
            self.said = text.clone();
            self.send(Event::Problem(text));
        }
    }

    fn view(&mut self, st: &State, loops: &Arc<Loops>, song: Option<&song::Song>, key: &str) -> anyhow::Result<View> {
        let loop_key = key.to_string();
        if self.overview.as_ref().map(|o| o.0 != loop_key).unwrap_or(true) {
            let (o, silent) = overview(loops, 1600);
            self.overview = Some((loop_key, Arc::new(o), silent));
        }
        let mut ideas = Vec::new();
        if let Some(song) = song {
            for idea in jam::load_ideas(&self.ctx.session.dir) {
                let Some(sec) = song.section(&idea.section) else { continue };
                ideas.push(IdeaView {
                    bars: sec.bars,
                    tempo: sec.tempo,
                    chords: sec.chords.clone(),
                    groove: sec.drums.as_ref().and_then(|d| d.groove.clone()).filter(|g| !g.is_empty()),
                    bass: sec.bass.as_ref().and_then(|b| b.style.clone()).filter(|g| !g.is_empty()),
                    own_drums: sec.drums.as_ref().map(|d| d.groove.as_deref().unwrap_or("").is_empty()).unwrap_or(false),
                    own_bass: sec.bass.as_ref().map(|b| b.style.as_deref().unwrap_or("").is_empty()).unwrap_or(false),
                    takes: sec.takes.iter().map(|t| (t.lane.clone(), t.id.clone(), t.len_bars.unwrap_or(sec.bars as f64))).collect(),
                    groove_words: groove_words(&idea.band.grooves),
                    idea,
                });
            }
        }
        let shown: Option<song::Song> = if self.before { self.before_song.clone() } else { None };
        let song_view = shown.as_ref().or(song).and_then(|s| self.song_view(s));
        // The selected section, where it first plays in the song.
        let sel: Option<SecView> = match (&song_view, &st.loop_cfg.section) {
            (Some(sv), Some(id)) if self.whole => sv.sections.iter().find(|x| &x.id == id).cloned(),
            _ => None,
        };
        let (_, ov, silent) = self.overview.clone().unwrap();
        let mut chains = Vec::new();
        for t in TARGETS {
            let mut blocks = Vec::new();
            for s in st.chains.get(t).map(|v| v.as_slice()).unwrap_or(&[]) {
                let def = self.ctx.def(&s.block, s.version)?;
                let m = &def.manifest;
                let options = m
                    .options
                    .iter()
                    .map(|o| {
                        let (min, max) = if o.choices.is_empty() { (o.min.unwrap_or(0.0), o.max.unwrap_or(1.0)) } else { (0.0, o.choices.len().saturating_sub(1) as f32) };
                        let value = s.options.get(&o.id).copied().or(o.default).unwrap_or(min).clamp(min, max);
                        OptView { spec: o.clone(), value, min, max }
                    })
                    .collect();
                blocks.push(BlockView {
                    id: s.block.clone(),
                    name: m.name.clone(),
                    description: m.description.clone(),
                    version: s.version,
                    accepted: s.accepted,
                    draft: s.is_draft(),
                    by: s.by.clone(),
                    slider: s.slider,
                    spec: m.slider.clone(),
                    options,
                });
            }
            chains.push(ChainView { target: t, blocks });
        }
        let setup = render::mix::Setup { gains_db: st.gains_db.clone(), ..Default::default() };
        let ideas_of: Vec<String> = jam::load_ideas(&self.ctx.session.dir).iter().map(|i| i.section.clone()).collect();
        let song_draft = match (song, song::draft::pending(&self.ctx.session.dir)) {
            (Some(cur), Ok(Some((d, old)))) => Some(DraftView {
                by: d["by"].as_str().unwrap_or("your agent").to_string(),
                changes: draft_words(old.as_ref(), cur, &ideas_of),
                sections: old.as_ref().map(|o| song::draft::changed_sections(o, cur)).unwrap_or_else(|| cur.sections.iter().map(|s| s.id.clone()).collect()),
                can_go_back: d["accepted_rev"].as_u64().unwrap_or(0) != 0,
                can_compare: old.as_ref().is_some_and(|o| !o.order.is_empty()),
                kept_theirs: song::draft::kept_notes(&self.ctx.session.dir).filter(|k| k.rev == cur.rev).map(|k| k.paths).unwrap_or_default(),
                left_out_again: song::draft::kept_notes(&self.ctx.session.dir).filter(|k| k.rev == cur.rev).map(|k| k.left_out).unwrap_or_default(),
                clash: old.as_ref().and_then(|o| {
                    cur.sections.iter().find_map(|s| {
                        let before = o.sections.iter().find(|x| x.id == s.id)?;
                        if before.chords == s.chords {
                            return None;
                        }
                        let t = s.takes.iter().find(|t| t.lane != "voice" && t.lane != "lead")?;
                        Some((s.id.clone(), t.id.clone(), t.lane.clone()))
                    })
                }),
            }),
            _ => None,
        };
        Ok(View {
            rev: st.rev,
            chains,
            gains_db: SOURCES.iter().map(|s| setup.gain_db(s)).collect(),
            group_db: [st.gains_db.get("drums").copied().unwrap_or(0.0), st.gains_db.get("master").copied().unwrap_or(0.0)],
            mute: SOURCES.iter().map(|s| st.mute.contains(*s)).collect(),
            solo: st.solo.clone(),
            pans: SOURCES.iter().map(|s| st.pans.get(*s).copied().unwrap_or(0.0)).collect(),
            drums_pan: st.pans.get("drums").copied().unwrap_or(0.0),
            bpm: sel.as_ref().map(|s| s.tempo).unwrap_or(loops.bpm),
            beats: loops.beats,
            frames: loops.frames,
            rate: loops.rate,
            about: loops.about.clone(),
            overview: ov,
            silent,
            ideas,
            section: sel.as_ref().map(|s| s.id.clone()),
            range: sel.as_ref().map(|s| ((s.start_s * loops.rate as f64) as usize, (((s.start_s + s.dur_s) * loops.rate as f64) as usize).min(loops.frames))),
            song: song_view,
            whole: self.whole,
            preparing: false,
            quick: false,
            ready: None,
            take_env: None,
            practice_style: st.loop_cfg.style.clone(),
            tracks: crate::ui::tracks::view_for(&mut self.ctx, song, song_draft.is_some()),
            song_draft,
            track_notes: self.whole_loops.first().map(|w| w.3.clone()).unwrap_or_default(),
            hearing_before: self.before,
            // The selected part's drums, else the first part in the order that has a drummer.
            drums: crate::ui::drums::view_for(
                song,
                sel.as_ref().map(|s| s.id.as_str()).or_else(|| {
                    song.and_then(|s| s.order.iter().find(|id| s.section(id).is_some_and(|x| x.drums.is_some())).or(s.order.first())).map(|s| s.as_str())
                }),
            ),
        })
    }

    /// Sends the tail of the session's log when it has grown.
    fn activity(&mut self) {
        let path = self.ctx.session.dir.join("log.jsonl");
        let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if len == self.log_len {
            return;
        }
        self.log_len = len;
        let Ok(text) = std::fs::read_to_string(&path) else { return };
        let mut names: std::collections::BTreeMap<String, String> = self.ctx.session.load().map(|s| s.blocks.iter().map(|(k, e)| (k.clone(), e.name.clone())).collect()).unwrap_or_default();
        // A band lane the person renamed ("Low end") is named that way in the lines too.
        if let Ok(Some(song)) = song::store::load(&self.ctx.session.dir) {
            for lane in song::model::BAND_LANES {
                if song.lane_name(lane) != lane {
                    names.insert(format!("lane:{lane}"), song.lane_name(lane));
                }
            }
        }
        // Newest first; what an agent did several times in a row is one line.
        let mut lines: Vec<LogLine> = Vec::new();
        let mut counts: Vec<u32> = Vec::new();
        // Parts renamed since: a line names a part by what it is called now.
        let mut renamed: Vec<(String, String)> = Vec::new();
        for raw in text.lines() {
            let Ok(v) = serde_json::from_str::<Value>(raw) else { continue };
            if let (Some("set_section"), Some(false), Some(old), Some(new)) = (v["call"].as_str(), v["error"].as_bool(), v["section"].as_str(), v["rename"].as_str()) {
                renamed.push((old.to_string(), new.to_string()));
            }
        }
        let now_called = |id: &str, from: usize| {
            let mut id = id.to_string();
            for (o, n) in renamed.iter().skip(from) {
                if *o == id {
                    id = n.clone();
                }
            }
            id
        };
        let mut seen_renames = renamed.len();
        for raw in text.lines().rev().take(1500) {
            let Ok(mut v) = serde_json::from_str::<Value>(raw) else { continue };
            // Renames at or after this line apply to it (counted from the end).
            let is_rename = v["call"].as_str() == Some("set_section") && v["error"].as_bool() == Some(false) && v["rename"].as_str().is_some();
            if is_rename {
                seen_renames = seen_renames.saturating_sub(1);
                let by = v["by"].as_str().unwrap_or("agent").to_string();
                if by != "human" && by != "window" {
                    let old = v["section"].as_str().unwrap_or_default();
                    let new = v["rename"].as_str().unwrap_or_default();
                    let l = LogLine { t_ms: v["t"].as_u64().unwrap_or(0) as u128, by, text: format!("renamed {} to {}", part_title(old), part_title(new)), bad: false };
                    lines.push(l);
                    counts.push(1);
                }
                continue;
            }
            if let Some(sec) = v["section"].as_str().map(|s| now_called(s, seen_renames)) {
                v["section"] = Value::String(sec);
            }
            if let Some(l) = log_line(&v, &names) {
                match lines.last() {
                    Some(prev) if prev.by == l.by && prev.text == l.text => *counts.last_mut().unwrap() += 1,
                    _ => {
                        if lines.len() >= 60 {
                            break;
                        }
                        lines.push(l);
                        counts.push(1);
                    }
                }
            }
        }
        for (l, n) in lines.iter_mut().zip(&counts) {
            if *n > 1 {
                l.text = format!("{} ({n} times)", l.text);
            }
        }
        self.send(Event::Activity(lines));
    }
}

/// Two states with the same key can share a mixer.
/// A section's note parts and the instrument each plays.
fn note_parts(sec: &song::Section) -> Vec<(String, String)> {
    sec.parts.iter().map(|(lane, p)| (lane.clone(), p.instrument.clone())).collect()
}

/// The blocks in every chain: a new mixer is needed when they change.
fn blocks_key(st: &State) -> String {
    let mut k = String::new();
    for (t, slots) in &st.chains {
        for s in slots {
            k.push_str(&format!("|{t}:{}@{}", s.block, s.version));
        }
    }
    k
}

fn structure_key(st: &State) -> String {
    let mut k = serde_json::to_string(&st.loop_cfg).unwrap_or_default();
    for (t, slots) in &st.chains {
        for s in slots {
            k.push_str(&format!("|{t}:{}@{}", s.block, s.version));
        }
    }
    k
}

fn overview(loops: &render::sources::Loops, cols: usize) -> (Vec<[f32; 2]>, Vec<bool>) {
    let n = loops.frames.max(1);
    let mut out = vec![[0.0f32; 2]; cols];
    let mut silent = Vec::new();
    for (i, t) in loops.tracks.iter().enumerate() {
        let g = SOURCES.get(i).map(|s| pedal::db_to_lin(render::sources::default_gain_db(s))).unwrap_or(1.0);
        if t.l.len() < n || t.r.len() < n {
            // A part with no sound stored (a song made of its own tracks leaves the band's parts empty).
            silent.push(true);
            continue;
        }
        let mut any = false;
        for (c, o) in out.iter_mut().enumerate() {
            let (a, b) = (c * n / cols, ((c + 1) * n / cols).min(n));
            let (mut lo, mut hi) = (0.0f32, 0.0f32);
            for k in a..b {
                let v = 0.5 * (t.l[k] + t.r[k]) * g;
                lo = lo.min(v);
                hi = hi.max(v);
            }
            any |= hi - lo > 1e-4;
            o[0] += lo;
            o[1] += hi;
        }
        silent.push(!any);
    }
    (out, silent)
}

/// One line of the session log as a sentence, or `None` for lines that only
/// repeat another (every build is also logged as a call).
/// The made sound a log line is about, as " \"Warm pad\"" (its name, or its id made readable).
fn sound_name(v: &Value) -> String {
    match v["query"].as_str().filter(|q| !q.is_empty()) {
        Some(q) => {
            let q = q.strip_prefix("custom:").unwrap_or(q).replace('-', " ");
            let mut c = q.chars();
            let q = match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => q };
            format!(" \"{q}\"")
        }
        None => String::new(),
    }
}

fn log_line(v: &Value, names: &std::collections::BTreeMap<String, String>) -> Option<LogLine> {
    let t_ms = v["t"].as_u64().unwrap_or(0) as u128;
    let by = v["by"].as_str().unwrap_or("agent").to_string();
    // The panel is about agents: what the person clicked and what the window
    // read for its own pictures are not news.
    if by == "human" || by == "window" {
        return None;
    }
    // What an agent did to the window itself (Play, Stop, the playhead), in the tool's own words.
    if let Some(w) = v["window"].as_str() {
        return Some(LogLine { t_ms, by, text: w.to_string(), bad: false });
    }
    let named = |id: &str| names.get(id).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| id.to_string());
    // Ideas are named by one letter; written parts by a word.
    let sec_name = v["section"].as_str().map(part_title);
    let sec = sec_name.as_ref().map(|s| format!(" of {s}")).unwrap_or_default();
    let blk = v["block"].as_str().map(|s| format!(" \"{}\"", named(s))).unwrap_or_default();
    if let Some(tool) = v["tool"].as_str() {
        let block = v["block"].as_str().map(named).unwrap_or_else(|| "a block".to_string());
        let ver = v["version"].as_u64().unwrap_or(1);
        let ok = v["ok"].as_bool().unwrap_or(false);
        let what = if tool == "revise_block" { "revised" } else { "made" };
        let text = if ok {
            let target = v["target"].as_str().unwrap_or("?");
            let target = names.get(&format!("lane:{target}")).cloned().unwrap_or_else(|| format!("the {target}"));
            format!("{what} \"{block}\" for {target}{}", if ver > 1 { format!(" (version {ver})") } else { String::new() })
        } else {
            let stage = v["stage"].as_str().unwrap_or("build");
            let why = match stage {
                "compile" => "the code had a mistake",
                "check" => "it did not pass the sound check",
                "manifest" => "its description did not match its code",
                _ => "it did not work",
            };
            format!("tried \"{block}\": {why}, so nothing was added")
        };
        return Some(LogLine { t_ms, by, text, bad: !ok });
    }
    let call = v["call"].as_str()?;
    let bad = v["error"].as_bool().unwrap_or(false);
    let why = if bad { failed_why(v) } else { None };
    let text = match call {
        "create_block" | "revise_block" | "get_state" | "get_song" | "get_song_events" | "get_song_options" | "part_for_playing" | "transport" => return None,
        "render_and_measure" => "measured the sound".to_string(),
        "probe_block" => "tested a block with test tones".to_string(),
        "search_library" => match v["query"].as_str() {
            Some(q) => format!("searched the library for \"{q}\""),
            None => "searched the library".to_string(),
        },
        "get_faust_doc" => "read the manual".to_string(),
        "get_guide" => "read the guide".to_string(),
        "set_slider" if blk.trim().is_empty() => "moved a block's slider".to_string(),
        "set_slider" => format!("moved the slider of{blk}"),
        "set_option" if blk.trim().is_empty() => "changed a block's setting".to_string(),
        "set_option" => format!("changed a setting of{blk}"),
        "move_block" => format!("reordered the blocks ({})", blk.trim()),
        "remove_block" => format!("removed the block{blk}"),
        "set_mix" => "changed the mix".to_string(),
        "set_loop" => "changed the loop".to_string(),
        "accept" => format!("kept the draft{blk}"),
        "reject" => format!("discarded the draft{blk}"),
        "export_wav" | "export_song_wav" => "exported a sound file".to_string(),
        "set_song" => "set up the song".to_string(),
        "set_section" => match &sec_name {
            Some(s) => format!("wrote the section {s}"),
            None => "wrote a section".to_string(),
        },
        "find_grooves" => "looked through the drummers' grooves".to_string(),
        "set_drums" => format!("changed the drums{sec}"),
        "set_bass" => format!("changed the bass{sec}"),
        "set_part" => format!("wrote a part{}", sec.replace(" of ", " for ")),
        "set_take" => format!("placed a recording{}", sec.replace(" of ", " in ")),
        "remove_from_song" => format!("removed something{}", sec.replace(" of ", " from ")),
        "undo_song" => "stepped the song back".to_string(),
        "render_song" => "listened to the song by its measurements".to_string(),
        "set_song_loop" => match &sec_name {
            Some(s) => format!("made {s} the loop"),
            None => "changed what loops".to_string(),
        },
        "accept_song" => "kept the song changes".to_string(),
        "reject_song" => "undid the song changes".to_string(),
        "set_tempo" => "changed the tempo".to_string(),
        "set_key" => "moved a part to another key".to_string(),
        "create_instrument" => format!("made a new sound{}: pick it at the top of a part's Sound list to try it, then keep it", sound_name(v)),
        "revise_instrument" => format!("changed the sound{}", sound_name(v)),
        "accept_instrument" => format!("kept the sound{}", sound_name(v)),
        "reject_instrument" => format!("discarded the sound{}", sound_name(v)),
        "audition_instrument" => format!("tried out the sound{}", sound_name(v)),
        "list_instruments" => "looked through the sounds".to_string(),
        "read_recording" => "read a recording".to_string(),
        "keep_phrase" => "kept a phrase from a recording".to_string(),
        "bass_from_take" => "made a bass part from a guitar take".to_string(),
        "get_tracks" | "review_draft" => return None,
        "list_sounds" => "looked through the sounds".to_string(),
        "add_track" => "added a track".to_string(),
        "set_track" => "changed a track".to_string(),
        "remove_track" => "took out a track".to_string(),
        "set_band_lane" => "renamed or emptied one of the band's rows".to_string(),
        "band_to_track" => "made one of the band's rows a track".to_string(),
        "split" => format!("cut some playing in two{}", sec.replace(" of ", " in ")),
        "set_clip" => format!("wrote notes{}", sec.replace(" of ", " in ")),
        "remove_clip" => format!("took out notes{}", sec.replace(" of ", " from ")),
        "set_curve" => format!("made a setting move{}", sec.replace(" of ", " in ")),
        "add_bus" => "added a shared effect".to_string(),
        "set_bus" => "changed a shared effect".to_string(),
        "remove_bus" => "took out a shared effect".to_string(),
        "apply_song_change" => "changed the song".to_string(),
        "add_lineup" => "added a lineup of tracks".to_string(),
        "keep_draft" => "kept some of the song changes".to_string(),
        other if bad && why.is_none() => format!("tried \"{}\", which is not something SuperJam can do", other.replace('_', " ")),
        other => other.replace('_', " "),
    };
    if bad && text.starts_with("tried \"") {
        return Some(LogLine { t_ms, by, text, bad });
    }
    let text = match (bad, why) {
        (true, Some(w)) => format!("{text}, but it did not work: {w}"),
        (true, None) => format!("{text} (failed)"),
        _ => text,
    };
    Some(LogLine { t_ms, by, text, bad })
}

/// The tool's own reason for refusing a call, in words for the screen: no tool names, no stray ids. `None`
/// when there is no reason or the tool does not exist at all.
fn failed_why(v: &Value) -> Option<String> {
    let w = v["why"].as_str()?.trim();
    if w.is_empty() || w.starts_with("no tool named") {
        return None;
    }
    let w = w.trim_start_matches("Error:").trim().trim_end_matches('.');
    // snake_case words are tool or field names: say them as words.
    let words: Vec<String> = w.split(' ').map(|x| if x.contains('_') && x.chars().all(|c| c.is_ascii_alphanumeric() || "_:.,()'".contains(c)) { x.replace('_', " ") } else { x.to_string() }).collect();
    let mut s = words.join(" ");
    if let Some(f) = s.chars().next() {
        if f.is_uppercase() && s.chars().nth(1).is_some_and(|c| c.is_lowercase()) {
            s = f.to_lowercase().collect::<String>() + &s[f.len_utf8()..];
        }
    }
    Some(s)
}

/// What an agent changed in the song, in words a guitarist would use.
/// ", in Bb major, away from the rest of the song (G major): Move it on the Song tab" when a part's chords sit
/// in a key far from the other parts'; "" when they fit or cannot be read.
fn far_key(song: &song::Song, s: &song::Section) -> String {
    let Some(mine) = song::theory::key_of_chords(&s.chords) else { return String::new() };
    let mut keys = song_keys(Some(song), &s.id);
    if keys.is_empty() {
        return String::new();
    }
    keys.sort();
    let Some(main) = keys.chunk_by(|a, b| a == b).max_by_key(|c| c.len()).map(|c| c[0].clone()) else { return String::new() };
    if sits_with(&s.chords, &mine, &main) {
        return String::new();
    }
    let movable = s.takes.is_empty() && key_fit(&s.chords, &main).is_some_and(|f| f.shift != 0 && f.outside.len() <= 1);
    if movable {
        format!(", and its chords are in {mine}, away from the rest of the song ({main}); \"Move\" on the Song tab puts it in {main}")
    } else {
        format!(", and its chords are in {mine}, away from the rest of the song ({main})")
    }
}

pub fn draft_words(old: Option<&song::Song>, new: &song::Song, ideas: &[String]) -> Vec<String> {
    let name = |id: &str| { let _ = ideas; part_title(id) };
    let mut out = vec![];
    let Some(old) = old else {
        let mut plays = vec![];
        if new.sections.iter().any(|s| s.drums.is_some()) {
            plays.push("drums");
        }
        if new.sections.iter().any(|s| s.bass.is_some()) {
            plays.push("bass");
        }
        out.push(format!("wrote a song with {} part{}{}", new.sections.len(), if new.sections.len() == 1 { "" } else { "s" }, if plays.is_empty() { String::new() } else { format!(" ({})", plays.join(" and ")) }));
        return out;
    };
    let same = |a: &serde_json::Value, b: &serde_json::Value| a == b;
    let v = |x: &dyn erased::Json| x.json();
    if old.ending != new.ending {
        out.push(match new.ending.as_str() {
            "fade" => "the song now fades out at the end".to_string(),
            "ring" => "the song now ends on a ringing last chord".to_string(),
            other => format!("the ending is now '{other}'"),
        });
    }
    // A part that only got a new name is a rename, not one part taken out and another put in.
    let body = |x: &song::Section| {
        let mut j = serde_json::to_value(x).unwrap_or_default();
        if let Some(m) = j.as_object_mut() {
            m.remove("id");
        }
        j
    };
    let mut renames: Vec<(String, String)> = Vec::new();
    for s in new.sections.iter().filter(|s| !old.sections.iter().any(|o| o.id == s.id)) {
        if let Some(o) = old.sections.iter().find(|o| !new.sections.iter().any(|n| n.id == o.id) && !renames.iter().any(|(r, _)| *r == o.id) && body(o) == body(s)) {
            renames.push((o.id.clone(), s.id.clone()));
        }
    }
    for (o, n) in &renames {
        out.push(format!("{} renamed to {}", name(o), name(n)));
    }
    for s in &new.sections {
        if renames.iter().any(|(_, n)| *n == s.id) {
            continue;
        }
        let Some(o) = old.sections.iter().find(|o| o.id == s.id) else {
            let mut with: Vec<String> = vec![];
            if s.drums.is_some() {
                with.push("drums".into());
            }
            if s.bass.is_some() {
                with.push("bass".into());
            }
            with.extend(s.parts.keys().cloned());
            let mut mine: Vec<String> = s.takes.iter().map(|t| if t.lane == "voice" { "your singing".to_string() } else { format!("your {}", t.lane) }).collect();
            mine.dedup();
            with.extend(mine);
            let mut lacks: Vec<&str> = vec![];
            if s.drums.is_none() {
                lacks.push("drums");
            }
            if s.bass.is_none() {
                lacks.push("bass");
            }
            if s.chords.trim().is_empty() {
                lacks.push("chords");
            }
            let nothing = with.is_empty();
            let with = if nothing { " with nothing playing in it yet".to_string() } else { format!(" with {}", list_words(&with.iter().map(|w| w.as_str()).collect::<Vec<_>>())) };
            let lacks = if nothing || lacks.is_empty() { String::new() } else { format!(", but no {}", lacks.join(" or ")) };
            // Chords that nothing plays are a hole a person can only hear: say so.
            let chordless = !nothing && !s.chords.trim().is_empty() && !["guitar", "keys", "lead"].iter().any(|l| s.parts.contains_key(*l)) && !s.takes.iter().any(|t| t.lane != "voice");
            let lacks = if chordless { format!("{lacks}; nobody plays its chords yet (ask for a guitar or keys part, or play it yourself)") } else { lacks };
            out.push(format!("new part {}: {} bars at {:.0} bpm{with}{lacks}{}", name(&s.id), s.bars, s.tempo, far_key(new, s)));
            continue;
        };
        let mut what: Vec<String> = vec![];
        if o.bars != s.bars || o.meter != s.meter {
            what.push(format!("now {} bars", s.bars));
        }
        if o.tempo != s.tempo {
            what.push(format!("now {:.0} bpm", s.tempo));
        }
        if o.chords != s.chords {
            match s.takes.iter().find(|t| t.lane != "voice" && t.lane != "lead") {
                Some(t) => what.push(format!("new chords under your recorded {}", if t.lane == "bass" { "bass" } else { t.lane.as_str() })),
                None => what.push("new chords".into()),
            }
            let far = far_key(new, s);
            if !far.is_empty() {
                what.push(far.trim_start_matches(", ").to_string());
            }
        }
        if !same(&v(&o.drums), &v(&s.drums)) {
            what.push(if s.drums.is_none() { "drums taken out".into() } else if o.drums.is_none() { "drums added".into() } else { "different drums".into() });
        }
        if !same(&v(&o.bass), &v(&s.bass)) {
            what.push(if s.bass.is_none() { "bass taken out".into() } else if o.bass.is_none() { "bass added".into() } else { "different bass".into() });
        }
        for k in o.parts.keys().chain(s.parts.keys().filter(|k| !o.parts.contains_key(*k))) {
            match (o.parts.get(k), s.parts.get(k)) {
                (Some(a), Some(b)) if !same(&v(a), &v(b)) => what.push(format!("different {k}")),
                (Some(_), None) => what.push(format!("{k} taken out")),
                (None, Some(_)) => what.push(format!("{k} added")),
                _ => {}
            }
        }
        if !same(&v(&o.takes), &v(&s.takes)) {
            what.push("your recordings moved or changed".into());
        }
        if !what.is_empty() {
            out.push(format!("{}: {}", name(&s.id), what.join(", ")));
        }
    }
    for o in &old.sections {
        if !new.sections.iter().any(|s| s.id == o.id) && !renames.iter().any(|(r, _)| *r == o.id) {
            out.push(format!("{} taken out", name(&o.id)));
        }
    }
    let old_order: Vec<String> = old.order.iter().map(|id| renames.iter().find(|(o, _)| o == id).map(|(_, n)| n.clone()).unwrap_or_else(|| id.clone())).collect();
    if old_order != new.order {
        out.push(format!("the parts now play in this order: {}", new.order.iter().map(|id| name(id).replace('"', "")).collect::<Vec<_>>().join(", ")));
    }
    if old.title != new.title && !new.title.is_empty() {
        out.push(format!("the song is now called \"{}\"", new.title));
    }
    if old.key != new.key {
        out.push(format!("the key is now {}", new.key));
    }
    if out.is_empty() {
        out.push("small changes to the song".into());
    }
    out
}

mod erased {
    /// Anything that can be turned into JSON, to compare two values of the same kind.
    pub trait Json {
        fn json(&self) -> serde_json::Value;
    }
    impl<T: serde::Serialize> Json for T {
        fn json(&self) -> serde_json::Value {
            serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
        }
    }
}

/// "idea A" for an idea kept under a letter; a named one (renamed to verse, say) by its name in quotes.
pub fn idea_or_part(id: &str) -> String {
    part_title(id)
}

/// The one name a part goes by everywhere: "Idea A" for a kept idea's letter, else its own name with a capital
/// and spaces ("trumpet-solo" is "Trumpet solo").
pub fn part_title(id: &str) -> String {
    if id.chars().count() == 1 && id.chars().all(|c| c.is_ascii_lowercase()) {
        return format!("Idea {}", id.to_uppercase());
    }
    let mut words = id.replace(['-', '_'], " ");
    // Ids written as one word by whoever made the song ("drumsin", "bassout"): an instrument followed by "in" or
    // "out" reads as two words.
    for inst in ["drums", "drum", "bass", "keys", "guitar", "guitars", "lead", "voice", "vocals", "vox", "horns", "strings", "synth", "piano", "pad", "beat", "kick", "band"] {
        for end in ["in", "out"] {
            if words == format!("{inst}{end}") {
                words = format!("{inst} {end}");
            }
        }
    }
    let mut c = words.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// A key's signature (0 to 11 sharps around the circle, as a pitch class of its major): E minor and G major are one.
/// Two keys sound fine side by side when they are the same notes (E minor and G major) or one step apart on
/// the circle of fifths (G major and D major share six of their seven notes). Unknown keys count as close.
pub fn keys_close(a: &str, b: &str) -> bool {
    match (key_sig(a), key_sig(b)) {
        (Some(x), Some(y)) => matches!((x as i32 - y as i32).rem_euclid(12), 0 | 5 | 7),
        _ => true,
    }
}

/// How an idea's chords sit in another key.
pub struct KeyFit {
    /// They sit in it well enough that going from one to the other is no key change to the ear.
    pub fits: bool,
    /// Semitones to move the idea by so its chords sit best (0: moving does not help).
    pub shift: i32,
    /// Chords that still have notes outside the key after that move ("F#" in G major).
    pub outside: Vec<String>,
}

/// The share of a chord list's notes (each bar's chords counted) that are in a major scale on `sig`,
/// with the chords moved by `shift` semitones.
fn chords_in_scale(chords: &[song::theory::Chord], sig: u8, shift: i32) -> f32 {
    let scale = [0, 2, 4, 5, 7, 9, 11];
    let (mut inn, mut all) = (0usize, 0usize);
    for c in chords {
        for pc in c.pcs() {
            let p = (pc as i32 + shift).rem_euclid(12);
            all += 1;
            if scale.contains(&((p - sig as i32).rem_euclid(12))) {
                inn += 1;
            }
        }
    }
    if all == 0 { 1.0 } else { inn as f32 / all as f32 }
}

/// Whether `chords` sit in `key`, and if not, how far to move them. None when either cannot be read.
pub fn key_fit(chords: &str, key: &str) -> Option<KeyFit> {
    let sig = key_sig(key)?;
    let list: Vec<song::theory::Chord> =
        chords.split(|c: char| c.is_whitespace() || c == '|').filter(|w| !matches!(*w, "" | "%" | "." | "-" | "/")).filter_map(|w| song::theory::parse_chord(w).ok()).collect();
    if list.is_empty() {
        return None;
    }
    let here = chords_in_scale(&list, sig, 0);
    // Most of the notes in the key (a borrowed chord or two is ordinary): no key change to the ear.
    if here >= 0.85 {
        return Some(KeyFit { fits: true, shift: 0, outside: vec![] });
    }
    let mut best = (here, 0i32);
    for s in [1, -1, 2, -2, 3, -3, 4, -4, 5, -5, 6] {
        let f = chords_in_scale(&list, sig, s);
        if f > best.0 + 0.04 {
            best = (f, s);
        }
    }
    let flats = song::theory::sig_flats(sig);
    let outside = list
        .iter()
        .filter(|c| c.pcs().iter().any(|pc| ![0, 2, 4, 5, 7, 9, 11].contains(&((*pc as i32 + best.1 - sig as i32).rem_euclid(12)))))
        .map(|c| song::theory::move_name(&c.name, best.1, flats))
        .fold(Vec::<String>::new(), |mut v, n| {
            if !v.contains(&n) {
                v.push(n);
            }
            v
        });
    Some(KeyFit { fits: false, shift: best.1, outside })
}

/// " (The E chord still stands out.)" / "" when every chord sits in the key.
pub fn outside_words(outside: &[String]) -> String {
    match outside {
        [] => String::new(),
        [one] => format!(" (The {one} chord still stands out.)"),
        more => format!(" (The {} chords still stand out.)", more.join(", ")),
    }
}

/// "moved 2 semitones down" / "moved a semitone up".
/// A song that has been given a shape (a named part, an intro or outro, a part played twice): a new idea no longer
/// goes into it by itself.
pub fn song_shaped(s: &song::Song) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    s.order.iter().any(|id| !seen.insert(id.clone()) || !(id.len() == 1 && id.chars().all(|c| c.is_ascii_lowercase())))
}

pub fn shift_words(s: i32) -> String {
    if s > 0 { "moved up".to_string() } else { "moved down".to_string() }
}

/// The keys of a song's parts other than `but`, read from their chords (one entry per part that has chords).
pub fn song_keys(song: Option<&song::Song>, but: &str) -> Vec<String> {
    song.map(|s| s.sections.iter().filter(|x| x.id != but && !x.chords.trim().is_empty()).filter_map(|x| song::theory::key_of_chords(&x.chords)).collect()).unwrap_or_default()
}

/// The song as saved in a project folder, or an empty one.
fn saved_song_or_none(dir: &std::path::Path) -> Box<song::Song> {
    Box::new(song::store::load(dir).ok().flatten().unwrap_or_default())
}

/// An idea's key as its chords read ("E minor"), or the key heard in its playing when no chord can be read.
pub fn idea_key(chords: &str, heard: &str) -> String {
    song::theory::key_of_chords(chords).unwrap_or_else(|| heard.to_string())
}

/// Whether two ideas sound like they are in one key: their keys are close, or the chords of one sit in the other's key.
pub fn sits_with(chords: &str, key: &str, other_key: &str) -> bool {
    keys_close(key, other_key) || key_fit(chords, other_key).is_some_and(|f| f.fits)
}

pub fn key_sig(key: &str) -> Option<u8> {
    let mut w = key.split_whitespace();
    let note = w.next()?;
    let minor = w.next().is_some_and(|m| m.starts_with("min"));
    let mut ch = note.chars();
    let base: i32 = match ch.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let acc: i32 = ch.map(|c| match c {
        '#' => 1,
        'b' => -1,
        _ => 0,
    }).sum();
    Some((base + acc + if minor { 3 } else { 0 }).rem_euclid(12) as u8)
}

#[cfg(test)]
mod failed_call_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_refused_call_says_why() {
        let names = std::collections::BTreeMap::new();
        let v = json!({"call": "set_track", "by": "agent", "error": true, "t": 1, "why": "track Pad: duck depth must be 0 to 1."});
        let l = log_line(&v, &names).unwrap();
        assert_eq!(l.text, "changed a track, but it did not work: track Pad: duck depth must be 0 to 1");
        assert!(l.bad);
        let v = json!({"call": "set_clip", "by": "agent", "error": true, "t": 1, "why": "Pick a sound first with list_sounds"});
        assert_eq!(log_line(&v, &names).unwrap().text, "wrote notes, but it did not work: pick a sound first with list sounds");
        let v = json!({"call": "frobnicate", "by": "agent", "error": true, "t": 1, "why": "no tool named 'frobnicate'. Tools: a, b"});
        assert!(log_line(&v, &names).unwrap().text.contains("not something SuperJam can do"));
        let v = json!({"call": "set_bass", "by": "agent", "error": true, "t": 1});
        assert!(log_line(&v, &names).unwrap().text.ends_with("(failed)"));
    }
}

/// What the whole song's sound is made from: its version, and for a song with tracks the files those read
/// (the library, samples, blocks), so editing one of them makes the sound again.
/// A whole song's sound: (its whole_key, the loops, the song's own tracks and buses one by one).
type Whole = (u64, Arc<Loops>, Arc<Vec<render::mix::FreeStem>>, Arc<Vec<String>>);

/// Renders the whole song: the band through `stems` (the window's cache of band parts), the song's own tracks
/// through the shared piece caches.
fn make_whole(song: &song::Song, stems: &mut song::render::StemCache, dir: &std::path::Path) -> anyhow::Result<Whole> {
    let wk = whole_key(song);
    let t0 = std::time::Instant::now();
    let perf = song::perform(song)?;
    let t1 = std::time::Instant::now();
    let mut tracks = song::render::stems_cached_in(song, &perf, render::RATE, stems, Some(dir))?;
    // The song's own tracks, mixed to one stereo stem the mixer adds to the master (none for a song without).
    let d = dir.to_path_buf();
    let resolve = move |id: &str| sj::song_tools::track_block(&d, id);
    let (mut free, mut notes) = (Vec::new(), Vec::new());
    match song::render::add_tracks_live(song, &perf, &mut tracks, Some(&resolve)) {
        Ok(Some(f)) => {
            notes = f.notes;
            free = f.live;
        }
        Ok(None) => {}
        Err(e) => {
            eprintln!("the song's tracks could not be rendered: {e:#}");
            notes.push(format!("the song's tracks could not be played: {e:#}"));
            tracks.truncate(render::sources::SOURCES.len());
        }
    }
    if std::env::var_os("SJ_TRACE").is_some() {
        eprintln!("timing: whole song: perform {} ms, band and tracks {} ms", t1.duration_since(t0).as_millis(), t1.elapsed().as_millis());
    }
    let first = perf.placed.first().context("the song has no sections in its order")?;
    let beats: f64 = perf.placed.iter().map(|p| p.len_s * p.tempo / 60.0).sum();
    let l = Arc::new(Loops { rate: render::RATE, frames: tracks.iter().map(|t| t.l.len()).max().unwrap_or(0), bpm: first.tempo, beats, tracks, about: format!("the whole song '{}'", song.title) });
    Ok((wk, l, Arc::new(free), Arc::new(notes)))
}

fn whole_key(song: &song::Song) -> u64 {
    match song::track_render::inputs_stamp(song) {
        0 => song.rev,
        stamp => {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (song.rev, stamp).hash(&mut h);
            h.finish()
        }
    }
}

#[cfg(test)]
mod name_tests {
    use super::*;

    #[test]
    fn glued_instrument_ids_read_as_two_words() {
        assert_eq!(part_title("drumsin"), "Drums in");
        assert_eq!(part_title("bassout"), "Bass out");
        assert_eq!(part_title("breakdown"), "Breakdown");
        assert_eq!(part_title("verse-2"), "Verse 2");
        assert_eq!(part_title("b"), "Idea B");
    }

    #[test]
    fn the_note_of_a_dont_keep_gives_both_versions() {
        assert_eq!(rejected_draft("rejected the draft (version 12), back to the accepted version 9"), Some((12, 9)));
        assert_eq!(rejected_draft("set the tempo"), None);
    }
}

/// A saved mix as loops: nothing in the band's places, the mix where the song's own tracks go (added to the
/// master as it is).
fn quick_loops(song: &song::Song, mix: kit::Stem) -> Arc<Loops> {
    let frames = mix.l.len();
    let mut tracks = vec![kit::Stem::default(); SOURCES.len()];
    tracks.push(mix);
    let (bpm, beats) = match song::perform(song) {
        Ok(p) => (p.placed.first().map(|x| x.tempo).unwrap_or(120.0), p.placed.iter().map(|x| x.len_s * x.tempo / 60.0).sum()),
        Err(_) => (120.0, 0.0),
    };
    Arc::new(Loops { rate: render::RATE, frames, bpm, beats, tracks, about: format!("the saved mix of '{}'", song.title) })
}

/// The order to make first when a song opens with nothing saved: the parts up to and including the one at
/// `at` (a place in the order; the first when None). None when that is the whole song anyway.
fn part_first_order(song: &song::Song, at: Option<usize>) -> Option<Vec<String>> {
    let k = at.unwrap_or(0);
    if song.order.len() < 2 || k + 1 >= song.order.len() {
        return None;
    }
    Some(song.order[..=k].to_vec())
}

#[cfg(test)]
mod open_tests {
    use super::*;

    #[test]
    fn the_part_under_the_playhead_is_made_first() {
        let s = song::Song { order: vec!["intro".into(), "verse".into(), "chorus".into()], ..Default::default() };
        assert_eq!(part_first_order(&s, None), Some(vec!["intro".to_string()]));
        assert_eq!(part_first_order(&s, Some(1)), Some(vec!["intro".to_string(), "verse".to_string()]));
        // The last part, or a song of one part: nothing to gain, the whole song is made at once.
        assert_eq!(part_first_order(&s, Some(2)), None);
        assert_eq!(part_first_order(&song::Song { order: vec!["a".into()], ..Default::default() }, None), None);
    }
}
