//! Free tracks: any number, any name, each holding note clips and audio clips per section, curves that move its
//! settings over time, its own blocks, sends to buses and ducking under another track. They live beside the band
//! lanes (`Section.drums/bass/parts/takes`) and play on top of them. See `docs/song-v2.md`.
//!
//! Times are ticks (`TPQ` per quarter note) from the start of the section the clip or curve belongs to. A note may
//! start up to one bar before 0 (a pickup) and ring past the section's end.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The roles a track can carry; generators, the key check and Balance read them.
pub const ROLES: [&str; 7] = ["drums", "bass", "guitar", "keys", "lead", "voice", "fx"];

fn master() -> String {
    "master".into()
}
fn is_master(s: &String) -> bool {
    s == "master"
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}
fn is_zero64(v: &f64) -> bool {
    *v == 0.0
}
fn one() -> f32 {
    1.0
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Track {
    /// Stable id made by SuperJam ("t1", "t2", ...); names can change, ids don't.
    pub id: String,
    /// Free text, unique in the song.
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub role: String,
    /// What plays the notes: a built-in instrument name, `custom:<id>`, `kit:<id>` or `sampler:<id>`. Empty for a
    /// track with only audio clips.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sound: String,
    /// "master" or a bus name.
    #[serde(default = "master", skip_serializing_if = "is_master")]
    pub out: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level_db: f32,
    /// -1 (left) to 1 (right).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pan: f32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mute: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub solo: bool,
    /// Bus name -> send level in dB (after the track's blocks and fader).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sends: BTreeMap<String, f32>,
    /// The track's blocks, in playing order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fx: Vec<Fx>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duck: Option<Duck>,
    /// Section id -> the clips in it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, Vec<Clip>>,
    /// Section id -> the curves in it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub curves: BTreeMap<String, Vec<Curve>>,
    /// "#rrggbb"; empty picks one from the name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color: String,
    /// For `kit:naked-drums` only: each microphone's level in dB (kick, snare, hats, toms, overheads, room), on
    /// top of the kit's own balance. band_to_track copies the band mixer's drum levels here.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mics: BTreeMap<String, f32>,
}

/// A group or a return: tracks `out` into it or send to it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Bus {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fx: Vec<Fx>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level_db: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pan: f32,
    #[serde(default = "master", skip_serializing_if = "is_master")]
    pub out: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mute: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duck: Option<Duck>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub curves: BTreeMap<String, Vec<Curve>>,
}

/// One block on a track or bus: a library block (`sj` recipes or the project's own) with its slider and options.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Fx {
    pub block: String,
    /// How curves name it (`fx:<name>`); empty means the block's id. Two of the same block need different names.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slider: Option<f32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, f32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bypass: bool,
}

impl Fx {
    pub fn label(&self) -> &str {
        if self.name.is_empty() {
            &self.block
        } else {
            &self.name
        }
    }
}

/// Duck under another track's hits (sidechain): the level drops by `depth` (0 to 1) at each of that track's notes
/// and comes back over `release` beats.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Duck {
    pub by: String,
    #[serde(default = "default_depth")]
    pub depth: f32,
    /// Beats to come back to full level.
    #[serde(default = "default_release")]
    pub release: f32,
}
fn default_depth() -> f32 {
    0.7
}
fn default_release() -> f32 {
    0.5
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Clip {
    Notes(NoteClip),
    Audio(AudioClip),
}

impl Clip {
    pub fn id(&self) -> &str {
        match self {
            Clip::Notes(c) => &c.id,
            Clip::Audio(c) => &c.id,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct NoteClip {
    pub id: String,
    pub notes: Vec<Note>,
    /// Plays these notes with another sound than the track's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sound: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gain_db: f32,
}

/// A piece of a recording, re-cut from its file whenever it plays, so every setting can change later.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct AudioClip {
    pub id: String,
    /// Absolute, or relative to the project folder.
    pub file: String,
    /// Ticks from the section start; may be negative (a pickup).
    #[serde(default)]
    pub at: i64,
    #[serde(default, skip_serializing_if = "is_zero64")]
    pub src_start_s: f64,
    /// Seconds of the source to play; none plays to the file's end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub len_s: Option<f64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gain_db: f32,
    /// Fades in seconds; none uses a 5 ms click guard, 0 means no fade at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_in_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_out_s: Option<f64>,
    /// Pitch shift that keeps the length.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub semitones: f32,
    /// The tempo the recording was played at; it is stretched to the section's tempo. None plays it as is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played_bpm: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reverse: bool,
    /// Playback speed from start to end, like a turntable: [1, 0] is a tape stop, [0.5, 1] a spin-up. Pitch moves
    /// with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<[f32; 2]>,
    /// Repeat the cut to fill `loop_bars` bars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_bars: Option<f64>,
    /// Gain in dB over the clip: [tick from the clip's start, dB] points joined by straight lines.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gain_points: Vec<[f64; 2]>,
    /// How the file was made, so it can be made again ("work/build.py --part horns").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub made_by: String,
}

/// A key on a track: a MIDI note number (pitched sounds) or a named row of a kit ("kick").
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    Pitch(u8),
    Row(String),
}

impl Key {
    pub fn label(&self) -> String {
        match self {
            Key::Pitch(p) => crate::theory::key_name(*p),
            Key::Row(r) => r.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// Ticks from the section start; down to minus one bar.
    pub at: i64,
    pub len: i64,
    pub key: Key,
    /// 1 to 127.
    pub vel: u8,
    /// Ticks to slide from the previous note's pitch (mono synths).
    pub glide: i64,
}

impl Serialize for Note {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let n = if self.glide != 0 { 5 } else { 4 };
        let mut q = s.serialize_seq(Some(n))?;
        q.serialize_element(&self.at)?;
        q.serialize_element(&self.len)?;
        match &self.key {
            Key::Pitch(p) => q.serialize_element(p)?,
            Key::Row(r) => q.serialize_element(r)?,
        }
        q.serialize_element(&self.vel)?;
        if self.glide != 0 {
            q.serialize_element(&serde_json::json!({"glide": self.glide}))?;
        }
        q.end()
    }
}

impl<'de> Deserialize<'de> for Note {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v: Vec<serde_json::Value> = Vec::deserialize(d)?;
        if v.len() < 4 || v.len() > 5 {
            return Err(D::Error::custom("a note is [at, len, key, vel] or [at, len, key, vel, {\"glide\": ticks}]"));
        }
        let int = |x: &serde_json::Value, what: &str| -> Result<i64, D::Error> {
            x.as_f64().map(|f| f.round() as i64).ok_or_else(|| D::Error::custom(format!("a note's {what} is a number of ticks, not {x}")))
        };
        let key = match &v[2] {
            serde_json::Value::Number(n) => {
                let k = n.as_f64().unwrap_or(-1.0);
                if !(0.0..=127.0).contains(&k) {
                    return Err(D::Error::custom(format!("key {k} is outside 0-127")));
                }
                Key::Pitch(k as u8)
            }
            serde_json::Value::String(s) => match crate::theory::parse_key(s) {
                Ok(p) if s.chars().next().is_some_and(|c| c.is_ascii_uppercase()) => Key::Pitch(p),
                _ => Key::Row(s.clone()),
            },
            x => return Err(D::Error::custom(format!("a note's key is a MIDI number, a note name like \"C4\" or a kit row like \"kick\", not {x}"))),
        };
        let vel = int(&v[3], "velocity")?.clamp(1, 127) as u8;
        let glide = v.get(4).and_then(|e| e.get("glide")).and_then(|g| g.as_f64()).unwrap_or(0.0).round() as i64;
        Ok(Note { at: int(&v[0], "start")?, len: int(&v[1], "length")?.max(1), key, vel, glide })
    }
}

/// How a curve moves from one point to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// Jump at the next point.
    Step,
    /// A straight line.
    #[default]
    Lin,
    /// Even steps in ratio (for frequencies and gains in linear units).
    Exp,
}

/// One setting moving over a section: `level` (dB), `pan` (-1..1), `send:<bus>` (dB), `fx:<name>` (the block's
/// slider), `fx:<name>.<option>` (an option in its own unit) or `sound:<control>` (a control of the track's Faust
/// instrument).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Curve {
    pub param: String,
    #[serde(default)]
    pub points: Vec<Point>,
    /// Wobbles in time with the song; inside an lfo's stretch it wins over the points.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lfos: Vec<Lfo>,
}

/// A setting going up and down in time with the song from `from` to `to` (ticks in the section, like points),
/// one cycle every `every` ticks (`TPQ / 2` is an eighth note), between `lo` and `hi`. Cycles count from the
/// section's start, so they stay on the beat; `phase` (0..1) moves where in the cycle the section starts.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Lfo {
    pub from: i64,
    pub to: i64,
    pub every: i64,
    #[serde(default)]
    pub shape: LfoShape,
    pub lo: f32,
    pub hi: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub phase: f32,
}

/// How an lfo moves through one cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LfoShape {
    /// Smooth, starting at `lo`, at `hi` half way.
    Sine,
    /// Straight up from `lo` to `hi` half way, straight back down.
    #[default]
    Tri,
    /// Falls: jumps to `hi`, slides down to `lo`.
    Saw,
    /// Rises: slides up from `lo`, drops back.
    Ramp,
    /// `hi` for the first half, `lo` for the second.
    Square,
}

impl Lfo {
    /// The value at `tick` (in the section), whether or not it is inside the lfo's stretch.
    pub fn value_at(&self, tick: f64) -> f32 {
        let x = (tick / self.every.max(1) as f64 + self.phase as f64).rem_euclid(1.0);
        let u = match self.shape {
            LfoShape::Sine => 0.5 - 0.5 * (std::f64::consts::TAU * x).cos(),
            LfoShape::Tri => 1.0 - (2.0 * x - 1.0).abs(),
            LfoShape::Saw => 1.0 - x,
            LfoShape::Ramp => x,
            LfoShape::Square => {
                if x < 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
        };
        self.lo + (self.hi - self.lo) * u as f32
    }

    pub fn covers(&self, tick: f64) -> bool {
        tick >= self.from as f64 && tick < self.to as f64
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: i64,
    pub value: f32,
    pub shape: Shape,
}

impl Serialize for Point {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        (self.at, self.value, self.shape).serialize(s)
    }
}

impl<'de> Deserialize<'de> for Point {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v: Vec<serde_json::Value> = Vec::deserialize(d)?;
        if v.len() < 2 || v.len() > 3 {
            return Err(D::Error::custom("a curve point is [tick, value] or [tick, value, \"step\"|\"lin\"|\"exp\"]"));
        }
        let at = v[0].as_f64().ok_or_else(|| D::Error::custom("a curve point's tick is a number"))?.round() as i64;
        let value = v[1].as_f64().ok_or_else(|| D::Error::custom("a curve point's value is a number"))? as f32;
        let shape = match v.get(2) {
            None => Shape::Lin,
            Some(x) => serde_json::from_value(x.clone()).map_err(|_| D::Error::custom(format!("a curve shape is step, lin or exp, not {x}")))?,
        };
        Ok(Point { at, value, shape })
    }
}

impl Curve {
    /// The value at `tick`; before the first point it holds the first value, after the last the last.
    /// Inside an lfo's stretch the lfo gives the value. A curve with only lfos has no value outside them.
    pub fn value_at(&self, tick: f64) -> Option<f32> {
        if let Some(l) = self.lfos.iter().rev().find(|l| l.covers(tick)) {
            return Some(l.value_at(tick));
        }
        let p = &self.points;
        let first = p.first()?;
        if tick <= first.at as f64 {
            return Some(first.value);
        }
        for w in p.windows(2) {
            let (a, b) = (w[0], w[1]);
            if tick < b.at as f64 {
                let span = (b.at - a.at).max(1) as f64;
                let t = ((tick - a.at as f64) / span).clamp(0.0, 1.0) as f32;
                return Some(match a.shape {
                    Shape::Step => a.value,
                    Shape::Lin => a.value + (b.value - a.value) * t,
                    Shape::Exp => {
                        if a.value > 0.0 && b.value > 0.0 {
                            a.value * (b.value / a.value).powf(t)
                        } else {
                            a.value + (b.value - a.value) * t
                        }
                    }
                });
            }
        }
        Some(p.last()?.value)
    }
}

// ---- the project's sound library: kits and samplers built from audio files ----

/// A kit: named rows, each one sound played as recorded (not moved in pitch by the key).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct KitDef {
    pub id: String,
    pub rows: BTreeMap<String, KitRow>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct KitRow {
    pub file: String,
    /// Round robins: other files played in turn on repeated hits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alt: Vec<String>,
    /// A cut of the file (slices of one recording).
    #[serde(default, skip_serializing_if = "is_zero64")]
    pub start_s: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub len_s: Option<f64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gain_db: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pan: f32,
    /// A fixed pitch shift for this row.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub semitones: f32,
    /// Rows in the same group cut each other off (open and closed hat).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub choke: String,
    /// How much velocity changes the level: 1 is full (vel 127 = 0 dB, vel 64 = about -6 dB), 0 ignores velocity.
    #[serde(default = "one")]
    pub vel_amount: f32,
}

/// A sampler: zones of keys, each a recording moved in pitch from its root.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SamplerDef {
    pub id: String,
    pub zones: Vec<Zone>,
    /// Seconds to fade out after a note ends.
    #[serde(default = "default_sampler_release")]
    pub release_s: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub attack_s: f32,
    /// Notes ring to the sample's end instead of stopping with the note.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub oneshot: bool,
}
fn default_sampler_release() -> f32 {
    0.08
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Zone {
    pub file: String,
    pub root: u8,
    #[serde(default)]
    pub lo: u8,
    #[serde(default = "top")]
    pub hi: u8,
    #[serde(default = "one_u8")]
    pub vel_lo: u8,
    #[serde(default = "top")]
    pub vel_hi: u8,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gain_db: f32,
    #[serde(default, skip_serializing_if = "is_zero64")]
    pub start_s: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub len_s: Option<f64>,
}
fn top() -> u8 {
    127
}
fn one_u8() -> u8 {
    1
}

/// The project's own kits and samplers, kept beside the song (`library.json`), outside versions: adding one is not
/// a change to the song, using it is.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Library {
    #[serde(default)]
    pub kits: BTreeMap<String, KitDef>,
    #[serde(default)]
    pub samplers: BTreeMap<String, SamplerDef>,
}

impl Library {
    pub fn path(dir: &Path) -> PathBuf {
        dir.join("library.json")
    }
    pub fn load(dir: &Path) -> Library {
        std::fs::read(Self::path(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, dir: &Path) -> anyhow::Result<()> {
        let p = Self::path(dir);
        let tmp = p.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, p)?;
        Ok(())
    }
}

/// A file named in a clip, kit or sampler: `store:<hash>.<ext>` (the sound library's store), absolute, or relative
/// to the project folder. A WAV that was stored as FLAC since ("sounds/x.wav" kept as "sounds/x.flac") resolves to
/// the FLAC; a project file `sj library adopt` moved into the store resolves there (`adopted.json`).
pub fn resolve_file(dir: Option<&Path>, file: &str) -> PathBuf {
    if let Some(p) = crate::library::store_file_path(file) {
        return p;
    }
    let found = resolve_plain(dir, file);
    if !found.is_file()
        && let Some(d) = dir
        && let Some(s) = crate::library::adopted(d, file)
    {
        return s;
    }
    found
}

fn resolve_plain(dir: Option<&Path>, file: &str) -> PathBuf {
    let p = Path::new(file);
    let p = if p.is_absolute() {
        p.to_path_buf()
    } else if let Some(d) = dir {
        d.join(p)
    } else {
        p.to_path_buf()
    };
    kit::sound_file::find(&p)
}

/// Next free track id ("t1", "t2", ...).
pub fn next_track_id(tracks: &[Track]) -> String {
    let n = tracks.iter().filter_map(|t| t.id.strip_prefix('t').and_then(|n| n.parse::<u32>().ok())).max().unwrap_or(0);
    format!("t{}", n + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lfos_wobble_in_time_and_win_over_points() {
        let cv: Curve = serde_json::from_str(
            r#"{"param":"fx:filter.cutoff","points":[[0,100]],"lfos":[{"from":960,"to":2880,"every":480,"shape":"tri","lo":200,"hi":1000}]}"#,
        )
        .unwrap();
        assert_eq!(cv.value_at(0.0), Some(100.0));
        assert_eq!(cv.value_at(2880.0), Some(100.0));
        // Cycles count from the section's start: tick 960 is the start of a cycle.
        assert_eq!(cv.value_at(960.0), Some(200.0));
        assert_eq!(cv.value_at(960.0 + 240.0), Some(1000.0));
        assert_eq!(cv.value_at(960.0 + 120.0), Some(600.0));
        assert_eq!(cv.value_at(1440.0), Some(200.0));
        let back: Curve = serde_json::from_str(&serde_json::to_string(&cv).unwrap()).unwrap();
        assert_eq!(back, cv);
        assert!(!serde_json::to_string(&Curve { param: "pan".into(), points: vec![], lfos: vec![] }).unwrap().contains("lfos"));

        let l = |shape, phase| Lfo { from: 0, to: 9600, every: 960, shape, lo: 0.0, hi: 1.0, phase };
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        assert!(near(l(LfoShape::Sine, 0.0).value_at(0.0), 0.0) && near(l(LfoShape::Sine, 0.0).value_at(480.0), 1.0) && near(l(LfoShape::Sine, 0.0).value_at(240.0), 0.5));
        assert!(near(l(LfoShape::Saw, 0.0).value_at(0.0), 1.0) && near(l(LfoShape::Saw, 0.0).value_at(720.0), 0.25));
        assert!(near(l(LfoShape::Ramp, 0.0).value_at(0.0), 0.0) && near(l(LfoShape::Ramp, 0.0).value_at(720.0), 0.75));
        assert!(near(l(LfoShape::Square, 0.0).value_at(100.0), 1.0) && near(l(LfoShape::Square, 0.0).value_at(500.0), 0.0));
        assert!(near(l(LfoShape::Ramp, 0.25).value_at(0.0), 0.25) && near(l(LfoShape::Ramp, 0.0).value_at(-240.0), 0.75));
        // A curve with only a wobble has no value outside it.
        let only = Curve { param: "pan".into(), points: vec![], lfos: vec![Lfo { from: 0, to: 960, every: 480, shape: LfoShape::Sine, lo: -1.0, hi: 1.0, phase: 0.0 }] };
        assert_eq!(only.value_at(960.0), None);
        assert!(serde_json::from_str::<Curve>(r#"{"param":"pan","lfos":[{"from":0,"to":960,"every":480,"shape":"wiggle","lo":0,"hi":1}]}"#).unwrap_err().to_string().contains("sine"));
    }

    #[test]
    fn notes_and_points_read_and_write_as_arrays() {
        let c: Clip = serde_json::from_str(r#"{"kind":"notes","id":"main","notes":[[0,240,"kick",110],[-480,240,"C4",90,{"glide":60}],[960,240,64,80]]}"#).unwrap();
        let Clip::Notes(n) = &c else { panic!() };
        assert_eq!(n.notes[0].key, Key::Row("kick".into()));
        assert_eq!(n.notes[1].key, Key::Pitch(60));
        assert_eq!(n.notes[1].glide, 60);
        assert_eq!(n.notes[1].at, -480);
        let back: Clip = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
        let cv: Curve = serde_json::from_str(r#"{"param":"fx:filter.cutoff","points":[[0,200,"exp"],[3840,8000]]}"#).unwrap();
        assert_eq!(cv.value_at(1920.0).unwrap().round(), (200f32 * 40f32.sqrt()).round());
        assert_eq!(cv.value_at(9999.0), Some(8000.0));
    }
}
