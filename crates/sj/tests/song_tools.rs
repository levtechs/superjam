//! The song tools after the first songs: levels per part, heard levels and
//! their labels, short set_* answers, the text grid, muting the kit, written
//! notes echoed and checked, the new instruments.

use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::Session;

fn call(ctx: &mut Ctx, name: &str, a: Value) -> sj::tools::Out {
    let o = sj::tools::call(ctx, name, &a, None);
    assert!(!o.is_error, "{name} failed: {}", o.text);
    o
}

#[test]
fn song_tool_fixes() {
    let dir = std::env::temp_dir().join(format!("sj-song-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    call(&mut ctx, "set_song", json!({"title": "t", "key": "E", "style": "rock"}));
    call(&mut ctx, "set_section", json!({"section": "a", "bars": 4, "tempo": 120, "chords": "E | A | B | E"}));
    call(&mut ctx, "set_section", json!({"section": "b", "bars": 4, "tempo": 120, "chords": "A | B"}));
    call(&mut ctx, "set_song", json!({"order": "a b"}));
    call(&mut ctx, "set_drums", json!({"section": "a", "tab": "tempo 120 meter 4/4 grid 4 bars 1\nHH|x-x-x-x-x-x-x-x-|\nSN|----x-------x---|\nBD|x-------x-------|", "fill": "none"}));
    call(&mut ctx, "set_bass", json!({"section": "a", "style": "root8", "octave": 1, "level_db": -3}));
    // A set_* answer is one line and the changed section, not the whole song.
    let o = call(&mut ctx, "set_part", json!({"section": "a", "part": "guitar", "instrument": "nylon-guitar", "comp": "ballad", "level_db": -2}));
    assert!(o.text.contains("[a]") && !o.text.contains("[b]"), "{}", o.text);
    assert!(o.text.contains("level -2.0 dB"), "{}", o.text);
    // Written notes: echoed as read, out of range named.
    let o = call(&mut ctx, "set_part", json!({"section": "a", "part": "lead", "instrument": "voice", "notes": "1.1 E5 1/4 90\n2.1 C8 1/4"}));
    assert!(o.text.contains("1.1 E5 1/4 90"), "{}", o.text);
    assert!(o.text.contains("C8"), "{}", o.text);
    let bad = sj::tools::call(&mut ctx, "set_part", &json!({"section": "a", "part": "lead", "notes": "1.1 Q5 1/4"}), None);
    assert!(bad.is_error && bad.text.contains("Q5"), "{}", bad.text);
    let bad = sj::tools::call(&mut ctx, "set_bass", &json!({"section": "a", "level_db": 40}), None);
    assert!(bad.is_error && bad.text.contains("-40 to +12"), "{}", bad.text);
    // get_song shows the levels and flags back, and the grid.
    let o = call(&mut ctx, "get_song", json!({"section": "a", "grid": true, "bars": "1-2"}));
    assert!(o.text.contains("octave +1") && o.text.contains("level -3.0 dB") && o.text.contains("follow_kick"), "{}", o.text);
    for row in ["kick", "snare", "hats", "bass", "guitar", "lead"] {
        assert!(o.text.contains(&format!("  {row} ")), "no {row} row:\n{}", o.text);
    }
    assert!(!o.text.contains("[b]"), "get_song with a section printed the others:\n{}", o.text);
    // Muting the whole kit.
    call(&mut ctx, "set_mix", json!({"target": "drums", "mute": true}));
    let st = ctx.session.load().unwrap();
    assert!(render::sources::DRUM_BUSES.iter().all(|b| st.mute.contains(*b)));
    call(&mut ctx, "set_mix", json!({"target": "drums", "mute": false}));
    // The render reads heard levels with words for parts that do not play.
    let o = call(&mut ctx, "render_song", json!({"name": "t"}));
    assert!(o.text.contains("as heard"), "{}", o.text);
    assert!(o.text.contains("not used by this groove"), "the tab has no toms: {}", o.text);
    assert!(o.text.contains("silent (no notes)"), "the lead does not play in b: {}", o.text);
    // Export to a chosen path.
    let p = dir.join("out/mix.wav");
    call(&mut ctx, "export_song_wav", json!({"path": p.to_str().unwrap(), "len_s": 2}));
    assert!(p.exists());
    // Events: the text says where they are.
    let o = call(&mut ctx, "get_song_events", json!({}));
    assert!(o.text.contains("--json"));
    let opts = call(&mut ctx, "get_song_options", json!({}));
    for i in ["acoustic-guitar", "nylon-guitar", "voice"] {
        assert!(opts.text.contains(i), "{i} not listed");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn song_drafts() {
    let dir = std::env::temp_dir().join(format!("sj-draft-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    let human = |ctx: &mut Ctx, n: &str, mut a: Value| {
        a["as"] = json!("human");
        call(ctx, n, a)
    };
    human(&mut ctx, "set_song", json!({"title": "t", "key": "E", "style": "rock"}));
    human(&mut ctx, "set_section", json!({"section": "a", "bars": 4, "tempo": 120, "chords": "E | A | B | E"}));
    let accepted = call(&mut ctx, "get_song", json!({})).data.unwrap();
    assert!(accepted["draft"].is_null(), "the human's own changes are not a draft: {accepted}");
    // An agent's change is a draft that says what changed.
    let o = call(&mut ctx, "set_section", json!({"section": "a", "tempo": 100, "as": "writer"}));
    assert!(o.text.contains("Song draft pending") && o.text.contains("a: tempo changed"), "{}", o.text);
    let d = call(&mut ctx, "get_song", json!({})).data.unwrap()["draft"].clone();
    assert_eq!(d["by"], "writer");
    assert_eq!(d["accepted_rev"], accepted["rev"]);
    // Rejecting goes back to the accepted song as a new version.
    let o = call(&mut ctx, "reject_song", json!({}));
    let s = call(&mut ctx, "get_song", json!({})).data.unwrap();
    assert!(s["draft"].is_null(), "{}", o.text);
    assert_eq!(s["sections"][0]["tempo"], 120.0);
    // undo brings the draft back; accept keeps it.
    call(&mut ctx, "undo_song", json!({}));
    assert!(!call(&mut ctx, "get_song", json!({})).data.unwrap()["draft"].is_null());
    call(&mut ctx, "accept_song", json!({"as": "human"}));
    let s = call(&mut ctx, "get_song", json!({})).data.unwrap();
    assert!(s["draft"].is_null());
    assert_eq!(s["sections"][0]["tempo"], 100.0);
    let bad = sj::tools::call(&mut ctx, "reject_song", &json!({}), None);
    assert!(bad.is_error && bad.text.contains("no draft"), "{}", bad.text);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn second_round_fixes() {
    let dir = std::env::temp_dir().join(format!("sj-song2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    call(&mut ctx, "set_song", json!({"title": "t", "key": "E", "style": "rock"}));
    call(&mut ctx, "set_section", json!({"section": "a", "bars": 4, "tempo": 96, "chords": "E | A | B | E"}));
    // A new section takes the tempo of its neighbour and says so.
    let o = call(&mut ctx, "set_section", json!({"section": "b", "bars": 4, "chords": "A | B"}));
    assert!(o.text.contains("96 bpm"), "{}", o.text);
    // copy_from says what was copied.
    let o = call(&mut ctx, "set_section", json!({"section": "c", "copy_from": "a"}));
    assert!(o.text.to_lowercase().contains("copied"), "{}", o.text);
    // A note with no length is a quarter; one count of notes.
    let o = call(&mut ctx, "set_part", json!({"section": "a", "part": "lead", "instrument": "lead", "notes": "1.1 E4, 2.1 G4+B4 1/8"}));
    assert!(o.text.contains("3 written notes") && o.text.contains("1.1 E4 1/4 90"), "{}", o.text);
    assert!(!o.text.contains("in all"), "{}", o.text);
}

#[test]
fn human_edit_on_a_draft_is_kept() {
    let dir = std::env::temp_dir().join(format!("sj-rebase-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    let human = |ctx: &mut Ctx, n: &str, mut a: Value| {
        a["as"] = json!("human");
        call(ctx, n, a)
    };
    human(&mut ctx, "set_song", json!({"title": "t", "key": "E", "style": "rock", "ending": "stop"}));
    human(&mut ctx, "set_section", json!({"section": "a", "bars": 4, "tempo": 120, "chords": "E | A | B | E"}));
    // The agent changes the ending: a draft.
    call(&mut ctx, "set_song", json!({"ending": "fade", "as": "writer"}));
    // The person edits the drums of an old section on top of it.
    human(&mut ctx, "set_drums", json!({"section": "a", "tab": "tempo 120 meter 4/4 grid 4 bars 1\nHH|x-x-x-x-x-x-x-x-|\nSN|----x-------x---|\nBD|x-------x-------|", "fill": "none"}));
    let s = call(&mut ctx, "get_song", json!({})).data.unwrap();
    let ch: Vec<String> = s["draft"]["changes"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    assert_eq!(ch, vec!["song ending changed".to_string()], "{s}");
    // Rejecting drops the ending but keeps the drums.
    call(&mut ctx, "reject_song", json!({}));
    let s = call(&mut ctx, "get_song", json!({})).data.unwrap();
    assert!(s["draft"].is_null());
    let t = call(&mut ctx, "get_song", json!({"section": "a"})).text;
    assert!(t.contains("tab") || t.contains("HH|"), "{t}");
    assert!(!call(&mut ctx, "get_song", json!({})).text.contains("fade"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// set_tempo scales the whole song (or sets one section), records the played tempo on a take,
/// says it is stretched, and 5 faster then 5 slower gives back the same song file.
#[test]
fn set_tempo_round_trip() {
    let dir = std::env::temp_dir().join(format!("sj-tempo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("takes")).unwrap();
    let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(dir.join("takes/t1.wav"), spec).unwrap();
    for i in 0..(48000 * 8) {
        w.write_sample(((i as f32 * 196.0 * std::f32::consts::TAU / 48000.0).sin() * 8000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    call(&mut ctx, "set_song", json!({"title": "t", "key": "E", "style": "rock"}));
    call(&mut ctx, "set_section", json!({"section": "a", "bars": 4, "tempo": 120, "chords": "E | A | B | E"}));
    call(&mut ctx, "set_section", json!({"section": "b", "bars": 4, "tempo": 90, "chords": "A | B"}));
    call(&mut ctx, "set_song", json!({"order": "a b"}));
    call(&mut ctx, "set_take", json!({"section": "a", "take": "r1", "file": "takes/t1.wav", "lane": "guitar", "at_bar": 0, "len_bars": 4}));
    let song_dir = song::store::load(&ctx.session.dir).ok().flatten().and_then(|s| s.dir).unwrap();
    let before = std::fs::read_to_string(song_dir.join("song.json")).unwrap();
    let s0 = song::store::load(&song_dir).unwrap().unwrap();
    assert_eq!(s0.section("a").unwrap().takes[0].played_bpm, Some(120.0));

    let o = call(&mut ctx, "set_tempo", json!({"bpm": 125}));
    assert!(o.text.contains("125") && o.text.contains("stretched"), "{}", o.text);
    let s1 = song::store::load(&song_dir).unwrap().unwrap();
    assert_eq!(s1.section("a").unwrap().tempo, 125.0);
    assert_eq!(s1.section("b").unwrap().tempo, 93.75);
    assert_eq!(s1.section("a").unwrap().takes[0].played_bpm, Some(120.0), "the take keeps the tempo it was played at");
    let o = call(&mut ctx, "set_tempo", json!({"bpm": 120}));
    assert!(o.text.contains("120"), "{}", o.text);
    let mut after: Value = serde_json::from_str(&std::fs::read_to_string(song_dir.join("song.json")).unwrap()).unwrap();
    let mut want: Value = serde_json::from_str(&before).unwrap();
    for v in [&mut after, &mut want] {
        for k in ["rev", "parent", "note"] {
            v.as_object_mut().unwrap().remove(k);
        }
    }
    assert_eq!(after, want, "120 to 125 to 120 gives the same song back");

    // One section alone; the same tempo again is refused plainly.
    call(&mut ctx, "set_tempo", json!({"section": "b", "bpm": 100}));
    let s2 = song::store::load(&song_dir).unwrap().unwrap();
    assert_eq!((s2.section("a").unwrap().tempo, s2.section("b").unwrap().tempo), (120.0, 100.0));
    let o = sj::tools::call(&mut ctx, "set_tempo", &json!({"section": "b", "bpm": 100}), None);
    assert!(o.is_error && o.text.contains("already"), "{}", o.text);
    // Undo goes back one tempo change.
    call(&mut ctx, "undo_song", json!({}));
    assert_eq!(song::store::load(&song_dir).unwrap().unwrap().section("b").unwrap().tempo, 90.0);
    let _ = std::fs::remove_dir_all(&dir);
}
