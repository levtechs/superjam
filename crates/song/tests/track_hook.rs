//! The song's own tracks reach the mixer as one extra stem; a song without tracks renders exactly as before.

use song::model::{BassPart, DrumPart, Section, Song};
use song::perform::{index, perform};
use song::render::{render_song, stems};
use song::tracks::{AudioClip, Clip, Track};
use std::sync::Arc;

const R: u32 = render::RATE;

fn band_song() -> Song {
    let (c, _) = band::follow::search_words(index().unwrap(), "rock 120", 5);
    let g = c.into_iter().find(|c| index().unwrap().find(&c.id).map(|f| f.meter == (4, 4)).unwrap_or(false)).expect("a groove").id;
    let mut v = Section::new("verse");
    v.bars = 2;
    v.tempo = 120.0;
    v.chords = "E | A".into();
    v.drums = Some(DrumPart { groove: Some(g), ..serde_json::from_str("{}").unwrap() });
    v.bass = Some(BassPart::default());
    Song { title: "hook".into(), key: "E".into(), seed: 3, sections: vec![v], order: vec!["verse".into()], ..Default::default() }
}

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("sj-track-hook-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A steady tone track over the whole section.
fn with_tone(mut s: Song, dir: &std::path::Path) -> Song {
    let spec = hound::WavSpec { channels: 1, sample_rate: R, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(dir.join("tone.wav"), spec).unwrap();
    for i in 0..4 * R as usize {
        w.write_sample((std::f64::consts::TAU * 220.0 * i as f64 / R as f64).sin() as f32 * 0.25).unwrap();
    }
    w.finalize().unwrap();
    let mut t = Track { id: "t1".into(), name: "Tone".into(), out: "master".into(), ..Default::default() };
    t.parts.insert("verse".into(), vec![Clip::Audio(AudioClip { id: "c".into(), file: "tone.wav".into(), ..Default::default() })]);
    s.tracks.push(t);
    s.dir = Some(dir.to_path_buf());
    s
}

#[test]
fn a_song_without_tracks_renders_exactly_as_before() {
    let s = band_song();
    let setup = render::mix::Setup::default();
    let r = render_song(&s, &setup).unwrap();
    assert_eq!(r.loops.tracks.len(), render::sources::SOURCES.len());
    assert!(r.track_meters.is_empty() && r.track_stems.is_empty());
    // The old way: the band's stems straight into the mixer.
    let perf = perform(&s).unwrap();
    let tracks = stems(&s, &perf, R).unwrap();
    let beats: f64 = perf.placed.iter().map(|p| p.len_s * p.tempo / 60.0).sum();
    let loops = Arc::new(render::sources::Loops { rate: R, frames: tracks[0].l.len(), bpm: 120.0, beats, tracks, about: String::new() });
    let old = render::mix::render(&loops, &setup, None, 1, true).unwrap();
    assert_eq!(r.audio.l, old.audio.l);
    assert_eq!(r.audio.r, old.audio.r);
}

#[test]
fn tracks_reach_the_master_and_follow_solo() {
    let d = tmp("master");
    let s = with_tone(band_song(), &d);
    let setup = render::mix::Setup::default();
    let r = render_song(&s, &setup).unwrap();
    assert_eq!(r.loops.tracks.len(), render::sources::SOURCES.len() + 1);
    assert_eq!(r.track_meters.len(), 1);
    assert!(r.lanes.iter().any(|(n, v)| n == "Tone" && !v.is_empty()));
    let band = render_song(&band_song(), &setup).unwrap();
    // Within the section the tone adds to the band: the mix is no longer the band alone.
    let n = (3.0 * R as f64) as usize;
    let diff: f32 = r.audio.l[..n].iter().zip(&band.audio.l[..n]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(diff > 0.05, "{diff}");
    // Soloing the bass leaves the tracks out; soloing the master keeps them.
    let solo = |what: &str| render_song(&s, &render::mix::Setup { solo: Some(what.into()), ..Default::default() }).unwrap().audio;
    let bass_only = solo("bass");
    let bass_band = render_song(&band_song(), &render::mix::Setup { solo: Some("bass".into()), ..Default::default() }).unwrap().audio;
    assert_eq!(bass_only.l, bass_band.l);
    let master = solo("master");
    assert_eq!(master.l, r.audio.l);
}
