//! Pitched instruments: a sampled electric bass and synthesised electric piano,
//! organ, clean guitar and a singing lead. Every instrument takes notes in
//! seconds and gives one dry stereo stem; each adds a small human spread of
//! timing and loudness that is the same for the same seed.

pub mod acoustic;
pub mod bass;
pub mod faust;
pub mod guitar;
pub mod keys;
pub mod lead;
pub mod organ;
pub mod sampled;
pub mod sax;
pub mod synths;
pub mod trumpet;
pub mod voice;
mod util;

use anyhow::{Result, bail};
use std::path::PathBuf;

pub use util::Rng;

/// One note: start and length in seconds, MIDI key (60 = middle C, real
/// sounding pitch, so a bass low E is 28) and velocity 1..127.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub start_s: f64,
    pub dur_s: f64,
    pub key: u8,
    pub vel: u8,
}

pub trait Instrument: Send + Sync {
    fn name(&self) -> &str;
    /// Lowest and highest key it plays (real pitch).
    fn range(&self) -> (u8, u8);
    /// Renders the notes into a stem `total_s` seconds long at `rate`.
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem;
    /// The controls a curve can move while the notes play (`sound:<control>` in a song). Empty for most.
    fn controls(&self) -> Vec<Control> {
        Vec::new()
    }
    /// Renders with some controls moving over time. Fails on a control the instrument does not have.
    fn render_moving(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64, moves: &[Move]) -> Result<kit::Stem> {
        if let Some(m) = moves.first() {
            bail!("{} has no control called '{}': only Faust instruments have controls a curve can move", self.name(), m.control);
        }
        Ok(self.render(notes, rate, total_s, seed))
    }
}

/// A control of an instrument that a curve can move, in its own unit (cutoff in Hz, rate in Hz, others 0..1).
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub name: String,
    pub min: f32,
    pub max: f32,
    pub init: f32,
}

/// One control moving over time: `(seconds, value)` points, straight lines between them, the first value
/// before the first point and the last after the last. Values are clamped to the control's range.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Move {
    pub control: String,
    pub points: Vec<(f64, f32)>,
}

impl Move {
    /// The value at `t` seconds (None with no points).
    pub fn at(&self, t: f64) -> Option<f32> {
        let p = &self.points;
        let first = p.first()?;
        if t <= first.0 {
            return Some(first.1);
        }
        let i = p.partition_point(|x| x.0 <= t);
        if i >= p.len() {
            return Some(p[p.len() - 1].1);
        }
        let (a, b) = (p[i - 1], p[i]);
        let span = b.0 - a.0;
        if span <= 0.0 {
            return Some(b.1);
        }
        Some(a.1 + (b.1 - a.1) * ((t - a.0) / span) as f32)
    }
}

const LIST: [(&str, &str); 11] = [
    ("bass", "sampled electric bass (Karoryfer Growlybass, a Squier Jazz Bass played with fingers, release noises included); falls back to a synth bass if the samples are missing"),
    ("synth-bass", "a plucked synth bass used when the sampled one is missing"),
    ("keys", "electric piano (two-operator FM with a tine), dry"),
    ("organ", "drawbar organ (8', 4', 2 2/3' and a little percussion and key click), dry, no rotary speaker"),
    ("guitar", "clean electric guitar straight from the pickup (plucked strings); notes that start together are strummed, alternating down and up strokes"),
    ("lead", "a singing monophonic lead for melodies: breathy saw-and-pulse voice with delayed vibrato and glide between overlapping notes"),
    ("acoustic-guitar", "steel-string acoustic guitar (plucked strings through a wooden body, two microphones); strums like the guitar"),
    ("nylon-guitar", "nylon-string classical guitar, rounder and softer than the steel one; for bossa and ballads"),
    ("voice", "a soft voice-like lead for melodies: formants that open from 'oo' toward 'ah', breathy onsets, vibrato; range C3 to C6"),
    ("trumpet", "a bright jazz trumpet for melodies and solos: soft notes dark and round, loud ones brassy, scoops and delayed vibrato; range E3 to D6 ('flugelhorn' is a softer, darker setting)"),
    ("sax", "a tenor saxophone for melodies and solos: warm and breathy reed tone, a hint of growl when loud, scoops and delayed vibrato; range Ab2 to E5 ('alto-sax' is brighter and higher, Db3 to Ab5)"),
];

/// The instruments: (name, one-line description).
pub fn list() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = LIST.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    v.extend(synths::SYNTHS.iter().map(|s| (s.name.to_string(), s.about.to_string())));
    v
}

pub use faust::{cache_key, project, set_project};

/// The built-in instruments and the project's kept ones, for a Sound picker:
/// ("custom:<id>", "<name>: <description>") after the built-in (name, description).
/// A project instrument shows with the name and words of its last kept version.
pub fn list_for(project: &std::path::Path) -> Vec<(String, String)> {
    let mut v = list();
    for e in faust::entries(project) {
        if let Some(m) = e.kept_manifest(project) {
            let about = if m.description.trim().is_empty() { m.name.clone() } else { format!("{}: {}", m.name, m.description) };
            v.push((format!("{}{}", faust::PREFIX, m.id), about));
        }
    }
    v
}

/// Where the sampled instruments live.
pub fn instruments_dir() -> PathBuf {
    if let Ok(d) = std::env::var("SJ_DATA") {
        return PathBuf::from(d).join("instruments");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("Library/Application Support/superjam/instruments")
}

/// An instrument by name. "bass" is the sampled bass, or the synth bass when
/// the samples cannot be read (its `name()` then says "synth-bass"). "guitar"
/// and "nylon-guitar" are sampled when their FreePats folders are installed
/// and synthesized otherwise, under the same name.
pub fn load(name: &str) -> Result<Box<dyn Instrument>> {
    if let Some(id) = name.trim().to_lowercase().strip_prefix(faust::PREFIX) {
        return Ok(Box::new(faust::load_named(id.trim())?));
    }
    if let Some(s) = synths::load(name) {
        return Ok(Box::new(s?));
    }
    Ok(match name.trim().to_lowercase().as_str() {
        "bass" | "electric-bass" | "growlybass" => match bass::Sampled::open(&instruments_dir().join("growlybass")) {
            Ok(b) => Box::new(b),
            Err(_) => Box::new(bass::Synth),
        },
        "synth-bass" => Box::new(bass::Synth),
        "keys" | "epiano" | "electric-piano" | "rhodes" => Box::new(keys::Keys),
        "organ" => Box::new(organ::Organ),
        "guitar" | "clean-guitar" => match sampled::Guitar::electric(&instruments_dir()) {
            Ok(g) => Box::new(g),
            Err(_) => Box::new(guitar::Guitar),
        },
        "lead" => Box::new(lead::Lead),
        "acoustic-guitar" | "acoustic" | "steel-guitar" => Box::new(acoustic::Acoustic { nylon: false }),
        "nylon-guitar" | "nylon" | "classical-guitar" => match sampled::Guitar::nylon(&instruments_dir()) {
            Ok(g) => Box::new(g),
            Err(_) => Box::new(acoustic::Acoustic { nylon: true }),
        },
        "voice" | "vocal" | "oo" => Box::new(voice::Voice),
        "trumpet" => Box::new(trumpet::Trumpet::trumpet()),
        "flugelhorn" | "horn" => Box::new(trumpet::Trumpet::flugelhorn()),
        "sax" | "tenor-sax" | "saxophone" | "tenor" => Box::new(sax::Sax::tenor()),
        "alto-sax" | "alto" => Box::new(sax::Sax::alto()),
        other => bail!(
            "no instrument called '{other}'. Instruments: {}",
            LIST.iter().map(|x| x.0).chain(synths::SYNTHS.iter().map(|s| s.name)).collect::<Vec<_>>().join(", ")
        ),
    })
}

/// Hz of a MIDI key.
pub fn midi_hz(k: f64) -> f64 {
    440.0 * 2f64.powf((k - 69.0) / 12.0)
}
