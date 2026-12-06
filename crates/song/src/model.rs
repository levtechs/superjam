//! The song as data. Time is in whole ticks, 960 per quarter note.

use crate::theory::{Chord, key_name, parse_chord, parse_key};
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const TPQ: u64 = 960;

/// The note parts besides drums and bass, by the mixer source they play into.
pub const NOTE_PARTS: [&str; 3] = ["guitar", "keys", "lead"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Song {
    pub title: String,
    /// "E", "Am", "F# minor": the home chord; the ending lands on it.
    pub key: String,
    /// True once a person (or their agent) chose the key; until then it is a guess from the first idea, and parts
    /// in other keys are judged against the key most ideas share.
    #[serde(default)]
    pub key_set: bool,
    /// A style word ("rock", "jazz", "bossa", "funk", ...): the drummer's feel.
    pub style: String,
    pub seed: u64,
    pub sections: Vec<Section>,
    /// Section ids in playing order; repeats allowed.
    pub order: Vec<String>,
    /// "ring" (a last hit on the home chord that rings out), "stop" (stop at
    /// the end of the last bar) or "fade".
    #[serde(default = "ring")]
    pub ending: String,
    /// Version number; every saved change makes a new one.
    #[serde(default)]
    pub rev: u64,
    #[serde(default)]
    pub parent: u64,
    /// What the change that made this version did.
    #[serde(default)]
    pub note: String,
    /// The session folder the song was loaded from; recorded takes are found
    /// relative to it. Not saved.
    #[serde(skip)]
    pub dir: Option<std::path::PathBuf>,
    /// Free tracks, played on top of the band lanes (see `tracks.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<crate::tracks::Track>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buses: Vec<crate::tracks::Bus>,
    /// Names the person or an agent gave the band lanes ("drums" -> "Beat"); a lane not here keeps its own name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lane_names: BTreeMap<String, String>,
    /// How this song was written (`FORMAT` now; 0 for songs from before formats were counted). `upgrade` brings an
    /// older song up to date when it is read.
    #[serde(default)]
    pub format: u32,
}

/// Format 2: a track's or bus's `level` curve is dB up or down from its own level (0 = as set). Before, it was the
/// level itself in absolute dB.
pub const FORMAT: u32 = 2;

/// The band lanes, in the order the Song panel draws them.
pub const BAND_LANES: [&str; 6] = ["drums", "bass", "guitar", "keys", "lead", "voice"];

impl Song {
    /// What a band lane is called in this song: the name given to it, or the lane itself ("drums").
    pub fn lane_name(&self, lane: &str) -> String {
        self.lane_names.get(lane).filter(|n| !n.trim().is_empty()).cloned().unwrap_or_else(|| lane.to_string())
    }
}

fn ring() -> String {
    "ring".into()
}

impl Default for Song {
    fn default() -> Self {
        Song { title: "untitled".into(), key: "E".into(), key_set: false, style: "rock".into(), seed: 1, sections: vec![], order: vec![], ending: ring(), rev: 0, parent: 0, note: String::new(), dir: None, tracks: vec![], buses: vec![], lane_names: Default::default(), format: FORMAT }
    }
}

impl Song {
    /// Brings a song written by an older SuperJam up to date, so it sounds the same: level curves become dB from
    /// the track's (or bus's) own level.
    pub fn upgrade(&mut self) {
        if self.format >= FORMAT {
            return;
        }
        fn rel(curves: &mut BTreeMap<String, Vec<crate::tracks::Curve>>, level_db: f32) {
            for c in curves.values_mut().flatten().filter(|c| c.param == "level") {
                c.points.iter_mut().for_each(|p| p.value -= level_db);
                for l in c.lfos.iter_mut() {
                    l.lo -= level_db;
                    l.hi -= level_db;
                }
            }
        }
        for t in &mut self.tracks {
            rel(&mut t.curves, t.level_db);
        }
        for b in &mut self.buses {
            rel(&mut b.curves, b.level_db);
        }
        self.format = FORMAT;
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Section {
    pub id: String,
    pub bars: u32,
    /// Quarter notes per minute.
    pub tempo: f64,
    /// [beats per bar, beat unit], e.g. [4, 4], [3, 4], [6, 8].
    pub meter: [u8; 2],
    /// Chords by bar: "E | A | C#m B | %": bars split by |, chords in a bar
    /// share it evenly, "." holds the previous chord for one slot, "%" repeats
    /// the previous bar. Shorter than the section: it repeats.
    #[serde(default)]
    pub chords: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drums: Option<DrumPart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bass: Option<BassPart>,
    /// guitar, keys, lead.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, NotePart>,
    /// Recorded audio placed in this section (a guitar take, a sung line, ...).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<Take>,
}

/// A recorded take: a WAV file played into one lane from a bar of the section.
/// It plays time-stretched (pitch kept) when the section's tempo is not the one it was played at.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Take {
    pub id: String,
    /// The mixer lane it plays into: guitar, lead, bass, keys or voice.
    pub lane: String,
    /// The WAV file, relative to the session folder (e.g. takes/t3.wav) or absolute.
    /// Mono or stereo, any rate; it is resampled.
    pub file: String,
    /// Where it starts, in bars from the section's start (0 = the first downbeat; 1.5 = bar 2, half way).
    #[serde(default)]
    pub at_bar: f64,
    /// Where in the file to start playing, seconds.
    #[serde(default)]
    pub src_start_s: f64,
    /// How many bars it plays (default: to the end of the file, or of the section when looped).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub len_bars: Option<f64>,
    /// Repeat it: the file (from src_start_s) is taken as a whole number of bars and looped.
    #[serde(default)]
    pub looped: bool,
    /// With `looped`: how long one turn of the loop is, in bars (any length, e.g. 1.5 after trimming its end).
    /// None takes the file's length rounded to whole bars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_bars: Option<f64>,
    #[serde(default)]
    pub gain_db: f32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The tempo it was played at. When the section's tempo differs, the take is stretched
    /// from the original file to fit (pitch kept); at this tempo the file plays as recorded.
    /// Missing in older songs: it is then the section's tempo (filled in on load).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played_bpm: Option<f64>,
    /// How far the take is moved from how it was played, in semitones (2 = a whole step up).
    /// The take is pitch-shifted from the original file (tempo kept); 0 plays it as recorded.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub semitones: f32,
}

pub const TAKE_LANES: [&str; 5] = ["guitar", "lead", "bass", "keys", "voice"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct DrumPart {
    /// Groove id from the library (a real drummer's recording), played as recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groove: Option<String>,
    /// The words the groove was found by, kept to explain it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// Bar of the recording to start from (default: the groove's main pattern).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_bar: Option<u32>,
    /// Or a drum tab (band tab text); humanized when it sits on the grid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<String>,
    /// One-step edits in order: "half time", "double time", "ride", "simpler", "busier", "swing", "softer".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<String>,
    /// "end" (a fill into the next, different section; the default), "none",
    /// "every 4" / "every 8" (also every N bars), "end+every 4".
    #[serde(default = "fill_end")]
    pub fill: String,
    /// Crash on the first beat when the section starts after a different one.
    #[serde(default = "yes")]
    pub crash: bool,
    /// 0 quiet .. 1 all out; 0.6 is as recorded.
    #[serde(default = "intensity")]
    pub intensity: f32,
    /// Feel controls; set any of them to re-play the groove with the feel model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tightness: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamics: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feel: Option<f32>,
    /// Level of the whole kit in this section, in dB (0 = as played).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level_db: f32,
}

pub(crate) fn is_zero(x: &f32) -> bool {
    *x == 0.0
}

fn fill_end() -> String {
    "end".into()
}
fn yes() -> bool {
    true
}
fn intensity() -> f32 {
    0.6
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BassPart {
    /// A bass style (root8, root5, walking, bossa, funk16, onedrop, halftime, waltz) ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// ... or written notes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<WNote>,
    /// Lock to the kick drum (default on).
    #[serde(default = "yes")]
    pub follow_kick: bool,
    #[serde(default)]
    pub busier: bool,
    #[serde(default)]
    pub simpler: bool,
    #[serde(default)]
    pub octave_jumps: bool,
    /// How hard the strings are played, 1..127 (90 = normal). Written notes are scaled by vel/90.
    #[serde(default = "vel")]
    pub vel: u8,
    /// Level of the part in this section, in dB (0 = as played).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level_db: f32,
    /// Octaves up (1) or down (-1) from where the style plays (styles sit around E1 to E3).
    #[serde(default, skip_serializing_if = "is_zero_i8")]
    pub octave: i8,
}

pub(crate) fn is_zero_i8(v: &i8) -> bool {
    *v == 0
}

impl Default for BassPart {
    fn default() -> Self {
        BassPart { style: Some("root8".into()), notes: vec![], follow_kick: true, busier: false, simpler: false, octave_jumps: false, vel: vel(), level_db: 0.0, octave: 0 }
    }
}

fn vel() -> u8 {
    90
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NotePart {
    /// Instrument from `inst::list()`; default by part (guitar, keys, lead).
    pub instrument: String,
    /// A comping pattern over the chords (see `COMPS`) ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comp: Option<String>,
    /// ... or written notes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<WNote>,
    /// How hard it is played, 1..127 (90 = normal). Written notes are scaled by vel/90.
    #[serde(default = "vel")]
    pub vel: u8,
    /// Move the comping voicing up or down by octaves.
    #[serde(default)]
    pub octave: i8,
    /// Level of the part in this section, in dB (0 = as played).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level_db: f32,
}

/// A written note: start from the section start and length in ticks.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct WNote {
    pub at: u64,
    pub len: u64,
    pub key: u8,
    pub vel: u8,
}

pub const COMPS: [(&str, &str); 12] = [
    ("strum8", "eighth-note strums, down on the beat and up in between; the rock rhythm-guitar default"),
    ("ballad", "D-DU-UDU strumming: a lighter, open pattern for verses"),
    ("power8", "palm-muted power chords in down-stroked eighths; for driving rock"),
    ("held", "one chord held at each chord change (pads, organ, a verse that breathes)"),
    ("halves", "a chord on beats 1 and 3, left to ring"),
    ("stabs", "short chords on 2 and 4"),
    ("offbeat", "short chords on every 'and' (ska, reggae, a pushing chorus)"),
    ("pump8", "keyboard chords on every eighth, slightly detached"),
    ("arp8", "the chord's notes one after another in eighths, ringing"),
    ("arp16", "the chord's notes in sixteenths"),
    ("bossa", "the two-bar bossa nova comping rhythm"),
    ("charleston", "jazz comping: beat 1 and the 'and' of 2"),
];

impl Section {
    pub fn new(id: &str) -> Self {
        Section { id: id.into(), bars: 8, tempo: 120.0, meter: [4, 4], chords: String::new(), drums: None, bass: None, parts: BTreeMap::new(), takes: vec![] }
    }
    /// Ticks in one beat of the meter (a quarter in 4/4, an eighth in 6/8).
    pub fn beat_ticks(&self) -> u64 {
        TPQ * 4 / self.meter[1].max(1) as u64
    }
    pub fn bar_ticks(&self) -> u64 {
        self.beat_ticks() * self.meter[0].max(1) as u64
    }
    pub fn ticks(&self) -> u64 {
        self.bar_ticks() * self.bars as u64
    }
    /// Quarter notes per bar (what the band crate calls beats).
    pub fn quarters_per_bar(&self) -> f64 {
        self.bar_ticks() as f64 / TPQ as f64
    }
    pub fn tick_s(&self) -> f64 {
        60.0 / self.tempo / TPQ as f64
    }
    pub fn seconds(&self) -> f64 {
        self.ticks() as f64 * self.tick_s()
    }
    /// Chord changes over the whole section, the written bars repeated.
    pub fn chord_track(&self) -> Result<Vec<(u64, Chord)>> {
        let bars = parse_chord_bars(&self.chords)?;
        let mut out: Vec<(u64, Chord)> = Vec::new();
        if bars.is_empty() {
            return Ok(out);
        }
        let bt = self.bar_ticks();
        for b in 0..self.bars as usize {
            let slots = &bars[b % bars.len()];
            let n = slots.len() as u64;
            for (i, c) in slots.iter().enumerate() {
                if let Some(c) = c {
                    let at = b as u64 * bt + bt * i as u64 / n;
                    if out.last().map(|(_, l)| l.name != c.name || i == 0).unwrap_or(true) {
                        out.push((at, c.clone()));
                    }
                }
            }
        }
        Ok(out)
    }
    pub fn check(&self) -> Result<()> {
        if self.id.trim().is_empty() || self.id.contains(char::is_whitespace) {
            bail!("a section id is one word, like verse, chorus, bridge, intro, verse2");
        }
        if !(1..=128).contains(&self.bars) {
            bail!("section '{}': bars must be 1 to 128", self.id);
        }
        if !(30.0..=300.0).contains(&self.tempo) {
            bail!("section '{}': tempo must be 30 to 300 quarter notes per minute", self.id);
        }
        if !(1..=15).contains(&self.meter[0]) || ![2, 4, 8, 16].contains(&self.meter[1]) {
            bail!("section '{}': meter like [4,4], [3,4], [6,8], [7,8]", self.id);
        }
        self.chord_track()?;
        let mut ids = std::collections::BTreeSet::new();
        for t in &self.takes {
            if !TAKE_LANES.contains(&t.lane.as_str()) {
                bail!("section '{}': take '{}' plays into lane '{}'; lanes are guitar, lead, bass, keys, voice", self.id, t.id, t.lane);
            }
            if t.played_bpm.is_some_and(|b| !(20.0..=400.0).contains(&b)) {
                bail!("section '{}': take '{}' was played at {:?} bpm; give a tempo from 20 to 400", self.id, t.id, t.played_bpm);
            }
            if !t.semitones.is_finite() || t.semitones.abs() > 24.0 {
                bail!("section '{}': take '{}' is moved {} semitones; at most 24 up or down", self.id, t.id, t.semitones);
            }
            if !ids.insert(&t.id) {
                bail!("section '{}': two takes are called '{}'", self.id, t.id);
            }
        }
        Ok(())
    }
    /// Moves the section by `semis` semitones: its chords (spelled with flats when `flats`, else
    /// sharps), the written notes of the bass and the note parts, and every recorded take (pitch-
    /// shifted when played, from the original file). Drums do not change. Nothing changes when a
    /// written note or a take would go out of range.
    pub fn move_key(&mut self, semis: i32, flats: bool) -> Result<()> {
        if semis == 0 {
            return Ok(());
        }
        let mv = |n: &WNote| -> Result<WNote> {
            let k = n.key as i32 + semis;
            if !(0..=127).contains(&k) {
                bail!("section '{}': the written note {} would go out of range", self.id, key_name(n.key));
            }
            Ok(WNote { key: k as u8, ..*n })
        };
        let bass: Option<Vec<WNote>> = self.bass.as_ref().map(|b| b.notes.iter().map(mv).collect()).transpose()?;
        let mut parts: BTreeMap<String, Vec<WNote>> = BTreeMap::new();
        for (k, p) in &self.parts {
            parts.insert(k.clone(), p.notes.iter().map(mv).collect::<Result<_>>()?);
        }
        let mut takes = vec![];
        for t in &self.takes {
            // Added in whole steps of the scale, so moving back gives back exactly 0.
            let s = (t.semitones as f64 + semis as f64) as f32;
            if s.abs() > 24.0 {
                bail!("section '{}': the take '{}' would be moved more than 24 semitones from how it was played", self.id, t.id);
            }
            takes.push(s);
        }
        let chords = crate::theory::move_chords(&self.chords, semis, flats);
        self.chords = chords;
        if let (Some(b), Some(n)) = (self.bass.as_mut(), bass) {
            b.notes = n;
        }
        for (k, n) in parts {
            if let Some(p) = self.parts.get_mut(&k) {
                p.notes = n;
            }
        }
        for (t, s) in self.takes.iter_mut().zip(takes) {
            t.semitones = s;
        }
        Ok(())
    }
}

/// Bars of chord slots; None continues the chord before.
pub fn parse_chord_bars(text: &str) -> Result<Vec<Vec<Option<Chord>>>> {
    let mut out: Vec<Vec<Option<Chord>>> = Vec::new();
    for bar in text.split('|') {
        let bar = bar.trim();
        if bar.is_empty() {
            continue;
        }
        if bar == "%" {
            match out.last() {
                Some(b) => out.push(b.clone()),
                None => bail!("'%' repeats the bar before, so it cannot come first"),
            }
            continue;
        }
        let mut slots = Vec::new();
        for w in bar.split_whitespace() {
            if w == "." || w == "-" || w == "/" {
                slots.push(None);
            } else {
                slots.push(Some(parse_chord(w)?));
            }
        }
        out.push(slots);
    }
    Ok(out)
}

/// Chord at a tick.
pub fn chord_at(track: &[(u64, Chord)], tick: u64) -> Option<&Chord> {
    track.iter().rev().find(|(t, _)| *t <= tick).or(track.first()).map(|(_, c)| c)
}

/// Written notes: "BAR.BEAT[.SIXTEENTH] KEY LENGTH [VELOCITY]", separated by
/// commas or new lines. BAR and BEAT count from 1; KEY is a name like E4 or
/// C#3, or several joined by + for a chord (C4+E4+G4); LENGTH is a fraction
/// of a whole note (1/4, 1/8, 3/8, 1/2, 1, 1/8t for a triplet, 1/4. dotted).
pub fn parse_notes(text: &str, sec: &Section) -> Result<Vec<WNote>> {
    let mut out = Vec::new();
    for item in text.split(|c| c == ',' || c == ';' || c == '\n') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let w: Vec<&str> = item.split_whitespace().collect();
        if w.len() < 2 || w.len() > 4 {
            bail!("'{item}': a note is 'BAR.BEAT[.16TH] KEY [LENGTH [VELOCITY]]' (a quarter note when no length is given), like '1.1 E4 1/4 90' or '3.2.3 G4+B4 1/8'");
        }
        let pos: Vec<&str> = w[0].split('.').collect();
        let num = |s: &str, what: &str| -> Result<u64> { s.parse::<u64>().map_err(|_| anyhow::anyhow!("'{item}': {what} '{s}' is not a whole number")) };
        if pos.len() < 2 || pos.len() > 3 {
            bail!("'{item}': the position is BAR.BEAT or BAR.BEAT.16TH, like 2.3 or 2.3.3");
        }
        let bar = num(pos[0], "bar")?;
        let beat = num(pos[1], "beat")?;
        let six = if pos.len() == 3 { num(pos[2], "sixteenth")? } else { 1 };
        if bar < 1 || bar > sec.bars as u64 || beat < 1 || beat > sec.meter[0] as u64 || six < 1 || (six - 1) * TPQ / 4 >= sec.beat_ticks() {
            bail!("'{item}': position out of the section (it has {} bars of {} beats; sixteenths 1-{})", sec.bars, sec.meter[0], sec.beat_ticks() / (TPQ / 4));
        }
        let at = (bar - 1) * sec.bar_ticks() + (beat - 1) * sec.beat_ticks() + (six - 1) * (TPQ / 4);
        let len = match w.get(2) {
            Some(l) => parse_len(l).ok_or_else(|| anyhow::anyhow!("'{item}': length '{l}' should be like 1/4, 1/8, 3/8, 1/2, 1, 1/8t, 1/4."))?,
            None => TPQ,
        };
        let vel = if w.len() == 4 { w[3].parse::<u8>().map_err(|_| anyhow::anyhow!("'{item}': velocity is 1 to 127"))?.clamp(1, 127) } else { 90 };
        for k in w[1].split('+') {
            out.push(WNote { at, len, key: parse_key(k)?, vel });
        }
    }
    out.sort_by_key(|n| (n.at, n.key));
    Ok(out)
}

fn parse_len(s: &str) -> Option<u64> {
    let (s, mul_n, mul_d) = if let Some(x) = s.strip_suffix('.') {
        (x, 3, 2)
    } else if let Some(x) = s.strip_suffix('t') {
        (x, 2, 3)
    } else {
        (s, 1, 1)
    };
    let whole = TPQ * 4;
    let v = match s.split_once('/') {
        Some((a, b)) => whole * a.parse::<u64>().ok()? / b.parse::<u64>().ok().filter(|d| *d > 0)?,
        None => whole * s.parse::<u64>().ok()?,
    };
    (v > 0).then_some(v * mul_n / mul_d)
}

/// Written notes back as text.
pub fn notes_text(notes: &[WNote], sec: &Section) -> String {
    let mut groups: Vec<(u64, u64, u8, Vec<u8>)> = Vec::new();
    for n in notes {
        match groups.last_mut() {
            Some(g) if g.0 == n.at && g.1 == n.len && g.2 == n.vel => g.3.push(n.key),
            _ => groups.push((n.at, n.len, n.vel, vec![n.key])),
        }
    }
    groups
        .iter()
        .map(|(at, len, vel, keys)| {
            let keys: Vec<String> = keys.iter().map(|k| key_name(*k)).collect();
            format!("{} {} {} {}", pos_text(*at, sec), keys.join("+"), len_text(*len), vel)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn pos_text(at: u64, sec: &Section) -> String {
    let bar = at / sec.bar_ticks() + 1;
    let r = at % sec.bar_ticks();
    let beat = r / sec.beat_ticks() + 1;
    let r = r % sec.beat_ticks();
    let six = r / (TPQ / 4) + 1;
    let rest = r % (TPQ / 4);
    if rest != 0 { format!("{bar}.{beat}.{six}+{rest}tk") } else if six == 1 { format!("{bar}.{beat}") } else { format!("{bar}.{beat}.{six}") }
}

fn len_text(t: u64) -> String {
    let whole = TPQ * 4;
    for d in [1u64, 2, 4, 8, 16, 32] {
        if (t * d) % whole == 0 {
            let n = t * d / whole;
            return if d == 1 { format!("{n}") } else { format!("{n}/{d}") };
        }
    }
    if (t * 3 / 2 * 8) % whole == 0 {
        return format!("{}t", len_text(t * 3 / 2));
    }
    format!("{t}tk")
}

impl Song {
    pub fn section(&self, id: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.id == id)
    }
    pub fn section_mut(&mut self, id: &str) -> Option<&mut Section> {
        self.sections.iter_mut().find(|s| s.id == id)
    }
    pub fn check(&self) -> Result<()> {
        for s in &self.sections {
            s.check()?;
        }
        for o in &self.order {
            if self.section(o).is_none() {
                bail!("the order names '{o}', which is not a section. Sections: {}", self.sections.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(", "));
            }
        }
        if !["ring", "stop", "fade"].contains(&self.ending.as_str()) {
            bail!("ending is ring, stop or fade");
        }
        Ok(())
    }
    /// Takes without a played tempo were played at their section's tempo (older songs).
    pub fn fill_played_bpm(&mut self) {
        for sec in &mut self.sections {
            for t in &mut sec.takes {
                t.played_bpm.get_or_insert(sec.tempo);
            }
        }
    }
    /// The section a whole-song tempo is named by: the first one in the order (or the first made).
    pub fn lead_section(&self) -> Option<&Section> {
        self.order.iter().find_map(|o| self.section(o)).or(self.sections.first())
    }
    /// Changes the tempo. With `section`, only that one; without, the whole song is scaled so the
    /// first section in the order gets `bpm` and the others keep their ratio to it. Takes keep
    /// the tempo they were played at (they are stretched to fit when played). Returns the
    /// sections changed, as (id, old, new).
    ///
    /// Scaling back gives back exactly the tempos there were: a tempo that lands within 1e-9 of a
    /// millionth of a bpm is put on it, which removes the rounding of the multiply and divide.
    pub fn set_tempo(&mut self, bpm: f64, section: Option<&str>) -> Result<Vec<(String, f64, f64)>> {
        if !(40.0..=260.0).contains(&bpm) || !bpm.is_finite() {
            bail!("tempo must be 40 to 260 quarter notes per minute");
        }
        self.fill_played_bpm();
        let bpm = snap_tempo(bpm);
        let mut did = vec![];
        match section {
            Some(id) => {
                let Some(sec) = self.section_mut(id) else { bail!("there is no section '{id}'") };
                if sec.tempo != bpm {
                    did.push((sec.id.clone(), sec.tempo, bpm));
                    sec.tempo = bpm;
                }
            }
            None => {
                let Some(lead) = self.lead_section() else { bail!("the song has no sections yet") };
                let (lid, from) = (lead.id.clone(), lead.tempo);
                let mut new: Vec<f64> = vec![];
                for sec in &self.sections {
                    let t = if sec.id == lid { bpm } else { snap_tempo(sec.tempo * bpm / from) };
                    if !(40.0..=260.0).contains(&t) {
                        bail!("section '{}' would go to {t:.1} bpm, outside 40 to 260; change it on its own first", sec.id);
                    }
                    new.push(t);
                }
                for (sec, t) in self.sections.iter_mut().zip(new) {
                    if sec.tempo != t {
                        did.push((sec.id.clone(), sec.tempo, t));
                        sec.tempo = t;
                    }
                }
            }
        }
        Ok(did)
    }
    /// Seconds of the whole order (without the ending).
    pub fn seconds(&self) -> f64 {
        self.order.iter().filter_map(|o| self.section(o)).map(|s| s.seconds()).sum()
    }
}

/// A tempo within 1e-9 of a millionth of a bpm is put on it (see `Song::set_tempo`).
pub fn snap_tempo(t: f64) -> f64 {
    let g = (t * 1e6).round() / 1e6;
    if (t - g).abs() < 1e-9 { g } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chords_and_notes() {
        let mut s = Section::new("v");
        s.bars = 4;
        s.chords = "E | A B | % | C#m . . B".into();
        let t = s.chord_track().unwrap();
        let names: Vec<(u64, &str)> = t.iter().map(|(a, c)| (*a, c.name.as_str())).collect();
        assert_eq!(names, vec![(0, "E"), (3840, "A"), (5760, "B"), (7680, "A"), (9600, "B"), (11520, "C#m"), (14400, "B")]);
        let n = parse_notes("1.1 E4 1/4 90, 2.3.3 G4+B4 1/8, 4.4 E5 1/8t", &s).unwrap();
        assert_eq!(n[0], WNote { at: 0, len: 960, key: 64, vel: 90 });
        assert_eq!(n[1].at, 3840 + 1920 + 480);
        assert_eq!(n[3].len, 320);
        let back = notes_text(&n, &s);
        assert_eq!(parse_notes(&back, &s).unwrap(), n);
        s.meter = [6, 8];
        assert_eq!(s.bar_ticks(), 2880);
    }

    #[test]
    fn tempo_round_trips() {
        let mut song = Song::default();
        for (id, t) in [("intro", 120.0), ("verse", 100.0), ("bridge", 97.3), ("out", 143.0)] {
            let mut s = Section::new(id);
            s.tempo = t;
            song.sections.push(s);
        }
        song.order = vec!["intro".into(), "verse".into(), "bridge".into(), "out".into()];
        let orig: Vec<f64> = song.sections.iter().map(|s| s.tempo).collect();
        for steps in [vec![125.0, 120.0], vec![115.0, 120.0], vec![125.0, 131.0, 97.0, 120.0], vec![60.5, 120.0]] {
            for b in steps {
                song.set_tempo(b, None).unwrap();
                assert_eq!(song.sections[0].tempo, b);
            }
            let now: Vec<f64> = song.sections.iter().map(|s| s.tempo).collect();
            assert_eq!(now, orig, "bit for bit");
        }
        song.set_tempo(125.0, None).unwrap();
        assert!((song.sections[1].tempo - 100.0 * 125.0 / 120.0).abs() < 1e-9);
    }
}
