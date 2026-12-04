//! Blocks aimed at a song's own free tracks and buses (`create_block` with `target: "Piano"`), and the band lanes
//! that play nothing in a song made of free tracks.

use anyhow::{anyhow, Result};
use kit::Stem;
use song::tracks::Fx;
use song::Song;
use std::collections::BTreeSet;
use std::path::Path;

/// A track or bus of the song a block goes on.
#[derive(Clone, Debug)]
pub struct Spot {
    /// Its name as the song has it.
    pub name: String,
    /// A bus (a group or a return), not a track.
    pub bus: bool,
    /// The blocks already on it.
    pub fx: Vec<Fx>,
}

impl Spot {
    pub fn what(&self) -> &'static str {
        if self.bus {
            "bus"
        } else {
            "track"
        }
    }
}

/// The track or bus `target` names (its name or id, any case).
pub fn find(song: &Song, target: &str) -> Option<Spot> {
    let t = target.trim();
    let same = |a: &str| a.eq_ignore_ascii_case(t);
    if let Some(x) = song.tracks.iter().find(|x| x.name == t).or_else(|| song.tracks.iter().find(|x| same(&x.name) || same(&x.id))) {
        return Some(Spot { name: x.name.clone(), bus: false, fx: x.fx.clone() });
    }
    song.buses.iter().find(|b| b.name == t || same(&b.name)).map(|b| Spot { name: b.name.clone(), bus: true, fx: b.fx.clone() })
}

/// The track or bus whose blocks use the block `id`.
pub fn holding(song: &Song, id: &str) -> Option<Spot> {
    if let Some(x) = song.tracks.iter().find(|x| x.fx.iter().any(|f| f.block == id)) {
        return Some(Spot { name: x.name.clone(), bus: false, fx: x.fx.clone() });
    }
    song.buses.iter().find(|b| b.fx.iter().any(|f| f.block == id)).map(|b| Spot { name: b.name.clone(), bus: true, fx: b.fx.clone() })
}

/// Whether the band lane behind `target` plays anywhere in the song's order: a band part or a take.
pub fn band_plays(song: &Song, target: &str) -> bool {
    let lane = match target {
        "kick" | "snare" | "hats" | "toms" | "overheads" | "room" | "drums" => "drums",
        "master" => return true,
        x => x,
    };
    song.order.iter().filter_map(|id| song.sections.iter().find(|s| &s.id == id)).any(|s| {
        s.takes.iter().any(|t| t.lane == lane)
            || match lane {
                "drums" => s.drums.is_some(),
                "bass" => s.bass.is_some(),
                l => s.parts.contains_key(l),
            }
    })
}

/// Tracks a block meant for the band lane `target` probably belongs on: by role, then by name.
pub fn suggest(song: &Song, target: &str) -> Vec<String> {
    let (role, words): (&str, &[&str]) = match target {
        "kick" => ("drums", &["kick", "bd"]),
        "snare" => ("drums", &["snare", "clap", "sd"]),
        "hats" => ("drums", &["hat", "hh", "shaker"]),
        "toms" => ("drums", &["tom"]),
        "overheads" | "room" | "drums" => ("drums", &["drum", "kit", "perc"]),
        "bass" => ("bass", &["bass", "808", "sub"]),
        "guitar" => ("guitar", &["guitar", "gtr"]),
        "keys" => ("keys", &["key", "piano", "rhodes", "organ", "pad", "chord", "synth"]),
        "lead" => ("lead", &["lead", "sax", "trumpet", "horn", "solo", "melody", "flute"]),
        "voice" => ("voice", &["vox", "vocal", "voice", "sing", "chop"]),
        _ => ("", &[]),
    };
    let named = |n: &str| {
        let n = n.to_lowercase();
        words.iter().any(|w| n.contains(w))
    };
    let mut out: Vec<String> = Vec::new();
    // Name matches first when the lane is one drum (kick, snare): a drums role alone says little.
    let narrow = matches!(target, "kick" | "snare" | "hats" | "toms");
    for t in &song.tracks {
        if named(&t.name) && (!narrow || t.role == role || t.role.is_empty()) {
            out.push(t.name.clone());
        }
    }
    if !narrow {
        for t in &song.tracks {
            if t.role == role && !out.contains(&t.name) {
                out.push(t.name.clone());
            }
        }
    }
    out.truncate(4);
    out
}

/// The refusal for a band lane that plays nothing in a song of free tracks.
pub fn silent_lane(song: &Song, target: &str) -> String {
    let what = match target {
        "keys" => "the keys are",
        "lead" => "the lead is",
        "voice" => "the voice is",
        "bass" => "the bass is",
        "guitar" => "the guitar is",
        _ => "that part is",
    };
    let names = suggest(song, target);
    match names.as_slice() {
        [] => format!(
            "{target} plays nothing in this song: its music is on the tracks {}. Put the block on the track or bus you want to change (target: a track's name, a bus's name, or \"master\")",
            song.tracks.iter().take(8).map(|t| format!("'{}'", t.name)).collect::<Vec<_>>().join(", ")
        ),
        [one] => format!("{target} plays nothing in this song; the {} is the track '{one}'. Put the block there (target: \"{one}\")", one.to_lowercase()),
        many => format!(
            "{target} plays nothing in this song; {what} on the tracks {}. Put the block on one of them (target: \"{}\")",
            many.iter().map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", "),
            many[0]
        ),
    }
}

/// Where a track or bus is measured: the section that is looping if it plays there, else the first section in the
/// order where it plays (for a bus: where a track that reaches it plays).
fn section_for(song: &Song, spot: &Spot, looping: Option<&str>) -> Option<String> {
    let mut players: BTreeSet<&str> = BTreeSet::new();
    if spot.bus {
        // Tracks that play into this bus, through other buses too, or send to it.
        let mut reach: BTreeSet<String> = [spot.name.clone()].into();
        loop {
            let more: Vec<String> = song.buses.iter().filter(|b| reach.contains(&b.out) && !reach.contains(&b.name)).map(|b| b.name.clone()).collect();
            if more.is_empty() {
                break;
            }
            reach.extend(more);
        }
        for t in &song.tracks {
            if reach.contains(&t.out) || t.sends.keys().any(|k| reach.contains(k)) {
                players.insert(t.name.as_str());
            }
        }
    } else {
        players.insert(spot.name.as_str());
    }
    let plays = |sec: &str| song.tracks.iter().any(|t| players.contains(t.name.as_str()) && t.parts.get(sec).is_some_and(|c| !c.is_empty()));
    if let Some(l) = looping {
        if song.order.iter().any(|x| x == l) && plays(l) {
            return Some(l.to_string());
        }
    }
    song.order.iter().find(|s| plays(s)).cloned()
}

/// The track's or bus's own sound in one section, as it reaches its output (after the blocks it has, at its level 0
/// and in the middle), at most `max_s` long from where it first sounds. Also says which section.
/// `without`: a block left out (the one being revised).
pub fn audio(project: &Path, song: &Song, spot: &Spot, without: &str, looping: Option<&str>, rate: u32, max_s: f64) -> Result<(Stem, String)> {
    let sec = section_for(song, spot, looping).ok_or_else(|| {
        anyhow!("the {} '{}' plays in no section of the song yet, so a block on it cannot be checked. Give it notes or a clip first", spot.what(), spot.name)
    })?;
    let mut part = song.clone();
    part.order = vec![sec.clone()];
    part.ending = "stop".into();
    if spot.bus {
        if let Some(b) = part.buses.iter_mut().find(|b| b.name == spot.name) {
            b.level_db = 0.0;
            b.pan = 0.0;
            b.mute = false;
            b.out = "master".into();
            b.curves.retain(|k, _| k != "level" && k != "pan");
            b.fx.retain(|f| f.block != without);
        }
        for t in part.tracks.iter_mut() {
            t.solo = false;
        }
    } else {
        // The track, and the tracks it ducks under (ducking follows their notes).
        let mut keep: BTreeSet<String> = [spot.name.clone()].into();
        loop {
            let more: Vec<String> = part
                .tracks
                .iter()
                .filter(|t| keep.contains(&t.name))
                .filter_map(|t| t.duck.as_ref())
                .filter_map(|d| part.tracks.iter().find(|x| x.name == d.by || x.id == d.by))
                .map(|x| x.name.clone())
                .filter(|n| !keep.contains(n))
                .collect();
            if more.is_empty() {
                break;
            }
            keep.extend(more);
        }
        part.tracks.retain(|t| keep.contains(&t.name));
        for t in part.tracks.iter_mut() {
            t.solo = false;
            if t.name == spot.name {
                t.level_db = 0.0;
                t.pan = 0.0;
                t.mute = false;
                t.out = "master".into();
                t.sends.clear();
                t.curves.retain(|k, _| k != "level" && k != "pan");
                t.fx.retain(|f| f.block != without);
            }
        }
    }
    let perf = song::perform(&part)?;
    let dir = project.to_path_buf();
    let resolve = move |id: &str| crate::song_tools::track_block(&dir, id);
    let got: std::sync::Mutex<Option<Stem>> = Default::default();
    let name = spot.name.clone();
    let each = |t: &song::tracks::Track, st: &Stem, _w: &[(usize, usize)]| {
        if t.name == name {
            *got.lock().unwrap() = Some(st.clone());
        }
    };
    let each_bus = |b: &song::tracks::Bus, st: &Stem| {
        if b.name == name {
            *got.lock().unwrap() = Some(st.clone());
        }
    };
    {
        let _turn = song::guard::heavy("checking a block");
        if spot.bus {
            song::track_render::render_each(&part, &perf, rate, Some(&resolve), None, Some(&each_bus))?;
        } else {
            song::track_render::render_each(&part, &perf, rate, Some(&resolve), Some(&each), None)?;
        }
    }
    let mut st = got.into_inner().unwrap().ok_or_else(|| anyhow!("the {} '{}' made no sound in '{sec}'", spot.what(), spot.name))?;
    // From where it first sounds, at most max_s long: the checks run the block many times over it.
    let first = st.l.iter().zip(&st.r).position(|(a, b)| a.abs().max(b.abs()) > 1e-4).unwrap_or(0);
    let start = first.saturating_sub((rate / 20) as usize);
    let end = (start + (max_s * rate as f64) as usize).min(st.l.len());
    st.l = st.l[start..end].to_vec();
    st.r = st.r[start..end].to_vec();
    Ok((st, sec))
}

/// The track's or bus's blocks with `id` added at the end (or left where it is), as set_track / set_bus take them.
pub fn fx_with(spot: &Spot, id: &str, slider: f32) -> serde_json::Value {
    let mut fx: Vec<serde_json::Value> = spot.fx.iter().map(|f| serde_json::to_value(f).unwrap_or_default()).collect();
    if !spot.fx.iter().any(|f| f.block == id) {
        fx.push(serde_json::json!({"block": id, "slider": slider}));
    }
    serde_json::Value::Array(fx)
}
