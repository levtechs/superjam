//! Band lanes: named, removed, and turned into free tracks (set_band_lane, band_to_track).

use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::Session;
use song::tracks::{Clip, Key};

fn call(ctx: &mut Ctx, name: &str, a: Value) -> String {
    let o = sj::tools::call(ctx, name, &a, None);
    assert!(!o.is_error, "{name} failed: {}", o.text);
    o.text
}

fn fails(ctx: &mut Ctx, name: &str, a: Value) -> String {
    let o = sj::tools::call(ctx, name, &a, None);
    assert!(o.is_error, "{name} should fail: {}", o.text);
    o.text
}

/// A song with sections a and c; c has drums, bass, a written lead and a guitar take.
fn setup(tag: &str) -> (std::path::PathBuf, Ctx) {
    let dir = std::env::temp_dir().join(format!("sj-bandtracks-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("takes")).unwrap();
    let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(dir.join("takes/t1.wav"), spec).unwrap();
    for i in 0..(48000 * 8) {
        w.write_sample(((i as f32 * 220.0 * std::f32::consts::TAU / 48000.0).sin() * 8000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    call(&mut ctx, "set_song", json!({"title": "t", "key": "E minor", "style": "rock"}));
    call(&mut ctx, "set_section", json!({"section": "a", "bars": 4, "tempo": 120, "chords": "Em | C | G | D"}));
    call(&mut ctx, "set_section", json!({"section": "c", "bars": 4, "tempo": 120, "chords": "Em | C | G | D"}));
    call(&mut ctx, "set_song", json!({"order": "a c"}));
    call(&mut ctx, "set_drums", json!({"section": "c", "tab": "tempo 120 meter 4/4 grid 4 bars 1\nHH|x-x-x-x-x-x-x-x-|\nSN|----x-------x---|\nBD|x-------x-------|", "fill": "none"}));
    call(&mut ctx, "set_bass", json!({"section": "c", "style": "root8"}));
    call(&mut ctx, "set_part", json!({"section": "c", "part": "lead", "instrument": "voice", "notes": "1.1 E5 1/4 90, 2.1 G5 1/4 90"}));
    call(&mut ctx, "set_take", json!({"section": "c", "take": "r1", "file": "takes/t1.wav", "lane": "guitar", "at_bar": 1, "len_bars": 2}));
    (dir, ctx)
}

fn load(dir: &std::path::Path) -> song::model::Song {
    song::store::load(dir).unwrap().unwrap()
}

#[test]
fn rename_shows_and_remove_is_one_undo() {
    let (dir, mut ctx) = setup("lane");
    let t = call(&mut ctx, "set_band_lane", json!({"lane": "guitar", "name": "Riffs", "as": "bot"}));
    assert!(t.contains("Riffs"), "{t}");
    assert_eq!(load(&dir).lane_name("guitar"), "Riffs");
    let state = call(&mut ctx, "get_state", json!({}));
    assert!(state.contains("Riffs"), "get_state names the lane: {state}");
    let got = call(&mut ctx, "get_song", json!({}));
    assert!(got.contains("Riffs"), "get_song names the lane: {got}");
    assert!(fails(&mut ctx, "set_band_lane", json!({"lane": "keys", "name": "Riffs"})).contains("Riffs"));
    assert!(fails(&mut ctx, "set_band_lane", json!({"lane": "tuba"})).contains("drums"));

    let before = load(&dir);
    let t = call(&mut ctx, "set_band_lane", json!({"lane": "drums", "remove": true, "as": "bot"}));
    assert!(t.contains("c"), "says what went: {t}");
    let after = load(&dir);
    assert!(after.sections.iter().all(|s| s.drums.is_none()));
    assert_eq!(after.section("c").unwrap().bass, before.section("c").unwrap().bass, "the other lanes stay");
    assert_eq!(after.parent, before.rev, "one song version");

    call(&mut ctx, "undo_song", json!({}));
    let back = load(&dir);
    assert_eq!(back.section("c").unwrap().drums, before.section("c").unwrap().drums, "one undo brings the drums back");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn band_to_track_keeps_what_played() {
    let (dir, mut ctx) = setup("track");
    let song0 = load(&dir);
    let perf = song::perform(&song0).unwrap();
    let c = perf.placed.iter().find(|p| p.id == "c").unwrap();
    // "a" before it has no drums or bass, so anything played up to a bar early (a pickup, a hit pushed ahead) is c's.
    let bar_s = c.len_s / c.bars as f64;
    let inside = |t: f64| t >= c.start_s - bar_s - 1e-6 && t < c.start_s + c.len_s - 1e-6;
    let drum_hits = perf.drums.iter().filter(|h| inside(h.time_s)).count();
    let bass_notes: usize =
        perf.notes.iter().filter(|(k, _)| song::perform::lane_of(k) == "bass").map(|(_, (_, ns))| ns.iter().filter(|n| inside(n.start_s)).count()).sum();
    assert!(drum_hits > 10 && bass_notes > 4, "{drum_hits} {bass_notes}");

    // The person turned the snare down in the mixer: the track's microphones keep that balance.
    call(&mut ctx, "set_mix", json!({"target": "snare", "level_db": -14.0}));
    let t = call(&mut ctx, "band_to_track", json!({"lane": "drums", "as": "bot"}));
    assert!(t.contains("now yours to edit"), "{t}");
    let s = load(&dir);
    assert_eq!(s.parent, song0.rev, "one song version");
    let tr = s.tracks.iter().find(|t| t.name == "Drums").expect("a Drums track");
    assert_eq!(tr.sound, "kit:naked-drums");
    let mic = |m: &str| tr.mics.get(m).copied().unwrap_or(0.0);
    assert!(mic("snare") <= mic("kick") - 3.5, "the snare stays down: {:?}", tr.mics);
    let notes: Vec<_> = tr.parts["c"].iter().flat_map(|c| match c {
        Clip::Notes(n) => n.notes.clone(),
        _ => vec![],
    }).collect();
    assert_eq!(notes.len(), drum_hits, "every hit comes along");
    assert!(notes.iter().all(|n| matches!(&n.key, Key::Row(r) if song::track_render::NAKED_ROWS.iter().any(|x| x.0 == r))), "rows the kit knows");
    assert!(s.section("c").unwrap().drums.is_none(), "the lane is empty after");

    call(&mut ctx, "band_to_track", json!({"lane": "bass", "as": "bot"}));
    let s = load(&dir);
    let tr = s.tracks.iter().find(|t| t.name == "Bass").unwrap();
    let n: usize = tr.parts["c"].iter().map(|c| match c {
        Clip::Notes(n) => n.notes.len(),
        _ => 0,
    }).sum();
    assert_eq!(n, bass_notes);
    assert!(s.section("c").unwrap().bass.is_none());

    // The guitar lane holds only a take: it becomes an audio clip on the track.
    call(&mut ctx, "band_to_track", json!({"lane": "guitar", "name": "Gtr", "as": "bot"}));
    let s = load(&dir);
    let tr = s.tracks.iter().find(|t| t.name == "Gtr").unwrap();
    let audio: Vec<_> = tr.parts["c"].iter().filter_map(|c| match c {
        Clip::Audio(a) => Some(a.clone()),
        _ => None,
    }).collect();
    assert_eq!(audio.len(), 1, "{:?}", tr.parts);
    assert!(audio[0].file.ends_with("t1.wav"));
    assert_eq!(audio[0].at, s.section("c").unwrap().bar_ticks() as i64, "starts at bar 2");
    let len = audio[0].len_s.unwrap_or(0.0);
    assert!((len - 4.0).abs() < 0.01, "two bars at 120: {len}");
    assert!(s.section("c").unwrap().takes.iter().all(|t| t.lane != "guitar"));
    assert!(fails(&mut ctx, "band_to_track", json!({"lane": "guitar"})).contains("nothing"));
    let _ = std::fs::remove_dir_all(&dir);
}
