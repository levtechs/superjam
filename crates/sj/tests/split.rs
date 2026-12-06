//! split: a take or a clip cut in two sounds the same as before, apart from the short fades at the cut.

use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::Session;
use song::tracks::Clip;

fn call(ctx: &mut Ctx, name: &str, a: Value) -> Value {
    let o = sj::tools::call(ctx, name, &a, None);
    assert!(!o.is_error, "{name} failed: {}", o.text);
    json!({"text": o.text, "data": o.data})
}

fn fails(ctx: &mut Ctx, name: &str, a: Value) -> String {
    let o = sj::tools::call(ctx, name, &a, None);
    assert!(o.is_error, "{name} should fail: {}", o.text);
    o.text
}

fn load(dir: &std::path::Path) -> song::model::Song {
    song::store::load(dir).unwrap().unwrap()
}

/// A song of one 6-bar section at 100 bpm and a 9 s recording that glides up in pitch, so any slip of the
/// recording's offset shows as a difference.
fn setup(tag: &str) -> (std::path::PathBuf, Ctx) {
    let dir = std::env::temp_dir().join(format!("sj-split-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("takes")).unwrap();
    let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(dir.join("takes/t1.wav"), spec).unwrap();
    let mut ph = 0.0f64;
    for i in 0..(48000 * 9) {
        let t = i as f64 / 48000.0;
        ph += (200.0 + 40.0 * t) * std::f64::consts::TAU / 48000.0;
        w.write_sample((ph.sin() * 6000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    call(&mut ctx, "set_song", json!({"title": "t", "key": "E minor", "style": "rock"}));
    call(&mut ctx, "set_section", json!({"section": "a", "bars": 6, "tempo": 100, "chords": "Em | C | G | D | Em | Em"}));
    call(&mut ctx, "set_song", json!({"order": "a"}));
    (dir, ctx)
}

fn render(dir: &std::path::Path) -> Vec<f32> {
    let s = load(dir);
    let r = song::render::render_song(&s, &render::mix::Setup::default()).unwrap();
    r.audio.l
}

/// The largest difference between the two renders, away from `cut_s` (where both pieces fade for a moment), and
/// the loudest sample, so the check is relative.
fn differ(a: &[f32], b: &[f32], cuts: &[f64]) -> (f32, f32) {
    let near = |i: usize| cuts.iter().any(|s| {
        let c = (s * 48000.0) as usize;
        i + 1200 > c && i < c + 1200
    });
    let n = a.len().min(b.len());
    let worst = (0..n).filter(|i| !near(*i)).map(|i| (a[i] - b[i]).abs()).fold(0.0f32, f32::max);
    let peak = a.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    (worst, peak)
}

const BAR_S: f64 = 2.4; // 4 beats at 100 bpm

#[test]
fn a_take_split_sounds_the_same_and_one_undo_joins_it() {
    let (dir, mut ctx) = setup("take");
    call(&mut ctx, "set_take", json!({"section": "a", "take": "r1", "file": "takes/t1.wav", "lane": "guitar", "at_bar": 0.5, "src_start_s": 0.3, "played_bpm": 110}));
    let before = render(&dir);
    let rev0 = load(&dir).rev;
    let out = call(&mut ctx, "split", json!({"section": "a", "take": "r1", "at": "2.3", "as": "bot"}));
    assert_eq!(out["data"]["left"], "r1");
    assert_eq!(out["data"]["right"], "r1-2", "{}", out["text"]);
    let s = load(&dir);
    assert_eq!(s.parent, rev0, "one song version");
    let takes = &s.section("a").unwrap().takes;
    assert_eq!(takes.len(), 2);
    assert!((takes[1].at_bar - 1.5).abs() < 1e-9, "the right piece starts at bar 2 beat 3: {}", takes[1].at_bar);
    let after = render(&dir);
    let (worst, peak) = differ(&before, &after, &[1.5 * BAR_S]);
    assert!(peak > 0.05 && worst < peak * 0.02, "the sound stays: {worst} of {peak}");

    assert!(fails(&mut ctx, "split", json!({"section": "a", "take": "r1", "at": "6.1"})).contains("not inside"));
    call(&mut ctx, "undo_song", json!({}));
    assert_eq!(load(&dir).section("a").unwrap().takes.len(), 1, "undo joins it again");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_looped_take_splits_where_a_turn_starts() {
    let (dir, mut ctx) = setup("loop");
    // 2.4 s of the recording, looped: a one-bar turn.
    call(&mut ctx, "set_take", json!({"section": "a", "take": "r1", "file": "takes/t1.wav", "lane": "guitar", "at_bar": 0, "looped": true, "loop_bars": 1}));
    let before = render(&dir);
    let out = call(&mut ctx, "split", json!({"section": "a", "take": "r1", "at": "3.2", "as": "bot"}));
    assert_eq!(out["data"]["snapped"], true, "{}", out["text"]);
    let takes = load(&dir).section("a").unwrap().takes.clone();
    assert!((takes[1].at_bar - 2.0).abs() < 1e-9, "moved to the start of the third turn: {}", takes[1].at_bar);
    let after = render(&dir);
    let (worst, peak) = differ(&before, &after, &[2.0 * BAR_S]);
    assert!(worst < peak * 0.02, "the loop sounds the same: {worst} of {peak}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_long_loop_cut_far_from_a_turn_keeps_the_cut_and_goes_on_looping() {
    let (dir, mut ctx) = setup("longloop");
    // Turns of 2.5 bars over the 6-bar part: a cut at bar 2 beat 2 is more than a bar from the next turn.
    call(&mut ctx, "set_take", json!({"section": "a", "take": "r1", "file": "takes/t1.wav", "lane": "guitar", "at_bar": 0, "looped": true, "loop_bars": 2.5}));
    let before = render(&dir);
    let out = call(&mut ctx, "split", json!({"section": "a", "take": "r1", "at": "2.2", "as": "bot"}));
    assert_eq!(out["data"]["snapped"], false, "{}", out["text"]);
    assert_eq!(out["data"]["rest"], "r1-3", "{}", out["text"]);
    let takes = load(&dir).section("a").unwrap().takes.clone();
    assert_eq!(takes.len(), 3);
    assert!((takes[1].at_bar - 1.25).abs() < 1e-9 && !takes[1].looped);
    assert!((takes[2].at_bar - 2.5).abs() < 1e-9 && takes[2].looped);
    let after = render(&dir);
    let (worst, peak) = differ(&before, &after, &[1.25 * BAR_S, 2.5 * BAR_S]);
    assert!(worst < peak * 0.02, "the loop sounds the same: {worst} of {peak}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_audio_clip_split_sounds_the_same() {
    let (dir, mut ctx) = setup("clip");
    call(&mut ctx, "add_track", json!({"name": "Gtr"}));
    call(&mut ctx, "set_clip", json!({"track": "Gtr", "section": "a", "clip": "c1", "audio": {
        "file": "takes/t1.wav", "at": "1.3", "src_start_s": 0.5, "len_s": 6.0, "played_bpm": 90, "reverse": true,
        "fade_in_s": 0.2, "fade_out_s": 0.4, "gain_points": [[0, -6.0], [3840, 0.0], [7680, -3.0]]}}));
    let before = render(&dir);
    let out = call(&mut ctx, "split", json!({"section": "a", "track": "Gtr", "clip": "c1", "at": "3.1", "as": "bot"}));
    assert_eq!(out["data"]["right"], "c1-2");
    let s = load(&dir);
    let clips = &s.tracks.iter().find(|t| t.name == "Gtr").unwrap().parts["a"];
    let (Clip::Audio(l), Clip::Audio(r)) = (&clips[0], &clips[1]) else { panic!("two audio clips") };
    assert!(l.fade_in_s == Some(0.2) && l.fade_out_s.is_none() && r.fade_in_s.is_none() && r.fade_out_s == Some(0.4));
    assert_eq!(r.at, 2 * s.section("a").unwrap().bar_ticks() as i64);
    let after = render(&dir);
    let (worst, peak) = differ(&before, &after, &[2.0 * BAR_S]);
    assert!(peak > 0.02 && worst < peak * 0.02, "the sound stays: {worst} of {peak}");
    call(&mut ctx, "undo_song", json!({}));
    assert_eq!(load(&dir).tracks[0].parts["a"].len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_note_clip_splits_between_its_notes() {
    let (dir, mut ctx) = setup("notes");
    call(&mut ctx, "add_track", json!({"name": "Keys", "sound": "keys"}));
    call(&mut ctx, "set_clip", json!({"track": "Keys", "section": "a", "clip": "m", "text": "1.1 E4 1, 2.1 G4 2, 4.1 B4 1/4"}));
    call(&mut ctx, "split", json!({"section": "a", "track": "Keys", "clip": "m", "at": "3.1"}));
    let s = load(&dir);
    let clips = &s.tracks[0].parts["a"];
    let n = |c: &Clip| match c {
        Clip::Notes(n) => n.notes.len(),
        _ => 0,
    };
    assert_eq!((n(&clips[0]), n(&clips[1])), (2, 1), "the note ringing over the cut stays whole on the left");
    let _ = std::fs::remove_dir_all(&dir);
}
