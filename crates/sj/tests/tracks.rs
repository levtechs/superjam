//! Free tracks through the tools: a whole change, checks that refuse before writing, the draft tree, a partial keep,
//! the warning when an agent would undo the person's edit, and the speed of a big change.

use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::Session;

fn call(ctx: &mut Ctx, name: &str, a: Value) -> sj::tools::Out {
    let o = sj::tools::call(ctx, name, &a, None);
    assert!(!o.is_error, "{name} failed: {}", o.text);
    o
}

fn fails(ctx: &mut Ctx, name: &str, a: Value) -> String {
    let o = sj::tools::call(ctx, name, &a, None);
    assert!(o.is_error, "{name} should fail: {}", o.text);
    o.text
}

fn scratch(tag: &str) -> (std::path::PathBuf, Ctx) {
    let dir = std::env::temp_dir().join(format!("sj-tracks-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    (dir, ctx)
}

fn tracks(ctx: &mut Ctx) -> Value {
    let o = call(ctx, "get_tracks", json!({}));
    serde_json::from_str(&o.text).unwrap()
}

fn change() -> Value {
    json!({
        "as": "tester",
        "song": {"title": "T", "key": "A minor", "order": ["intro", "drop"]},
        "sections": [{"id": "intro", "bars": 4, "tempo": 124}, {"id": "drop", "bars": 8, "tempo": 124}],
        "buses": [{"name": "Verb", "fx": [{"block": "room", "slider": 0.5}]}],
        "tracks": [
            {"name": "Kick", "role": "drums", "sound": "kit:club",
             "parts": {"drop": [{"kind": "notes", "id": "k1", "text": "1.1 kick, 1.2 kick, 1.3 kick, 1.4 kick"}]}},
            {"name": "Bass", "role": "bass", "sound": "reese", "duck": {"by": "Kick", "depth": 0.6}, "sends": {"Verb": -12},
             "parts": {"drop": [{"kind": "notes", "id": "b1", "notes": [[0, 480, "A1", 100], [960, 480, 45, 90]]}]},
             "curves": {"drop": [{"param": "sound:cutoff", "points": [[0, 300], [15360, 3000, "exp"]]}]}}
        ]
    })
}

#[test]
fn whole_change_review_and_partial_keep() {
    let (dir, mut ctx) = scratch("keep");
    let o = call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": change()}));
    assert!(o.text.contains("Kick drop: 4 notes (+4)"), "{}", o.text);
    let t = tracks(&mut ctx);
    assert_eq!(t["tracks"].as_array().unwrap().len(), 2);
    assert_eq!(t["buses"][0]["name"], "Verb");

    // Bad changes are refused whole, naming where.
    let before = tracks(&mut ctx)["rev"].clone();
    let e = fails(&mut ctx, "apply_song_change", json!({"as": "tester", "change": {"tracks": [
        {"name": "Kick", "parts": {"drop": [{"kind": "notes", "id": "k1", "text": "1.1 kik"}]}}]}}));
    assert!(e.contains("Kick") && e.contains("kik"), "{e}");
    let e = fails(&mut ctx, "apply_song_change", json!({"as": "tester", "change": {"tracks": [
        {"name": "Kick", "parts": {"drop": [{"kind": "notes", "id": "k1", "text": "12.1 kick"}]}}]}}));
    assert!(e.contains("out of the section"), "{e}");
    let e = fails(&mut ctx, "apply_song_change", json!({"as": "tester", "change": {"tracks": [{"name": "Pad", "sound": "nosuch"}]}}));
    assert!(e.contains("nosuch"), "{e}");
    let e = fails(&mut ctx, "set_curve", json!({"as": "tester", "track": "Bass", "section": "drop", "param": "fx:nope", "points": [[0, 1]]}));
    assert!(e.contains("nope"), "{e}");
    assert_eq!(tracks(&mut ctx)["rev"], before);

    // The tree, then keep only the song, sections and Kick.
    let r = call(&mut ctx, "review_draft", json!({}));
    assert!(r.text.contains("track:Kick/drop/k1") && r.text.contains("bus:Verb"), "{}", r.text);
    call(&mut ctx, "keep_draft", json!({"as": "human", "paths": ["song", "section:intro", "section:drop", "track:Kick"]}));
    let t = tracks(&mut ctx);
    let names: Vec<&str> = t["tracks"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Kick"]);
    assert!(t["buses"].as_array().unwrap().is_empty());
    assert!(song::draft::pending(&dir).unwrap().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn small_tools_and_undo_warning() {
    let (dir, mut ctx) = scratch("small");
    call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": change()}));
    call(&mut ctx, "keep_draft", json!({"as": "human"}));
    call(&mut ctx, "get_tracks", json!({"as": "tester"}));
    call(&mut ctx, "add_track", json!({"as": "tester", "name": "Pad", "sound": "pad"}));
    call(&mut ctx, "set_clip", json!({"as": "tester", "track": "Pad", "section": "intro", "clip": "p1", "text": "1.1 A3 1, 2.1 F3 1"}));
    call(&mut ctx, "add_bus", json!({"as": "tester", "name": "Echo", "fx": [{"block": "slap-echo"}]}));
    call(&mut ctx, "set_track", json!({"as": "tester", "track": "Pad", "sends": {"Echo": -10}}));
    call(&mut ctx, "set_curve", json!({"as": "tester", "track": "Pad", "section": "intro", "param": "send:Echo", "points": [[0, -30], [7680, -6]]}));
    let t = tracks(&mut ctx);
    let pad = t["tracks"].as_array().unwrap().iter().find(|x| x["name"] == "Pad").unwrap().clone();
    assert_eq!(pad["parts"]["intro"][0]["notes"].as_array().unwrap().len(), 2);
    call(&mut ctx, "remove_clip", json!({"as": "tester", "track": "Pad", "section": "intro", "clip": "p1"}));
    call(&mut ctx, "remove_bus", json!({"as": "tester", "name": "Echo"}));
    call(&mut ctx, "remove_track", json!({"as": "tester", "track": "Pad"}));
    let s = call(&mut ctx, "list_sounds", json!({}));
    assert!(s.text.contains("kit:naked-drums"), "{}", s.text);

    // The person edits Kick after the agent read; the agent's change over it says so.
    call(&mut ctx, "get_tracks", json!({"as": "tester"}));
    call(&mut ctx, "set_clip", json!({"as": "human", "track": "Kick", "section": "drop", "clip": "k1", "text": "1.1 kick, 3.1 snare"}));
    let o = call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": {"tracks": [
        {"name": "Kick", "parts": {"drop": [{"kind": "notes", "id": "k1", "text": "1.1 kick"}]}}]}}));
    assert!(o.text.contains("would undo") && o.text.contains("track:Kick/drop"), "{}", o.text);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn all_problems_in_one_answer_and_sound_controls() {
    let (dir, mut ctx) = scratch("errs");
    call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": change()}));
    let e = fails(&mut ctx, "apply_song_change", json!({"as": "tester", "change": {"tracks": [
        {"name": "Kick", "parts": {"drop": [{"kind": "notes", "id": "k1", "text": "1.1 kik"}, {"kind": "notes", "id": "k2", "text": "12.1 kick"}]}},
        {"name": "Pad", "sound": "wobbel"},
        {"name": "Bass", "curves": {"drop": [{"param": "sound:cutof", "points": [[0, 500]]}]}}]}}));
    assert!(e.contains("kik") && e.contains("12.1") && e.contains("wobbel") && e.contains("cutof"), "{e}");
    assert!(e.contains("Close: wobble"), "{e}");
    assert!(e.contains("nothing was changed"), "{e}");
    let s = call(&mut ctx, "list_sounds", json!({}));
    assert!(s.text.contains("sound:<control>: cutoff"), "{}", s.text);
    // A control's range is checked.
    let wob = s.data.as_ref().unwrap()["instruments"].as_array().unwrap().iter().find(|i| i["name"] == "reese").unwrap()["controls"].clone();
    let cut = wob.as_array().unwrap().iter().find(|c| c["name"] == "cutoff").unwrap().clone();
    let too_high = cut["max"].as_f64().unwrap() * 2.0 + 1.0;
    let e = fails(&mut ctx, "set_curve", json!({"as": "tester", "track": "Bass", "section": "drop", "param": "sound:cutoff", "points": [[0, too_high]]}));
    assert!(e.contains("runs from"), "{e}");
    let st = call(&mut ctx, "get_state", json!({}));
    assert!(st.text.contains("Free tracks: Kick (kit:club), Bass (reese)") && st.text.contains("keep_draft"), "{}", st.text);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn five_thousand_notes_fast() {
    let (dir, mut ctx) = scratch("big");
    call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": change()}));
    let mut notes = vec![];
    for i in 0..5000i64 {
        notes.push(json!([i * 6, 24, 36 + (i % 24), 100]));
    }
    let big = json!({"tracks": [{"name": "Bass", "parts": {"drop": [{"kind": "notes", "id": "b1", "notes": notes}]}}]});
    let t0 = std::time::Instant::now();
    let o = call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": big}));
    let ms = t0.elapsed().as_millis();
    assert!(o.text.contains("5000 notes"), "{}", o.text);
    eprintln!("5000 notes applied in {ms} ms");
    // Debug builds are slow; the release goal is well under 100 ms.
    assert!(ms < 1500, "{ms} ms");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn audio_clip_at_a_place_and_remove_by_name() {
    let (dir, mut ctx) = scratch("audio");
    call(&mut ctx, "apply_song_change", json!({"change": change()}));
    let wav = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/kits/club/impact.wav");
    if wav.exists() {
        call(&mut ctx, "add_track", json!({"name": "Hits"}));
        call(&mut ctx, "set_clip", json!({"track": "Hits", "section": "drop", "clip": "boom", "audio": {"file": wav, "at": "2.1", "made_by": "test"}}));
        let t = tracks(&mut ctx);
        let hits = t["tracks"].as_array().unwrap().iter().find(|t| t["name"] == "Hits").unwrap();
        assert_eq!(hits["parts"]["drop"][0]["at"], json!(4 * 960), "{hits}");
        assert_eq!(hits["parts"]["drop"][0]["kind"], json!("audio"));
    }
    let e = fails(&mut ctx, "set_clip", json!({"track": "Kick", "section": "drop", "clip": "x", "kind": "audio", "file": "/no/such.wav", "at": 0}));
    assert!(e.contains("is not there"), "{e}");
    call(&mut ctx, "remove_track", json!({"name": "Kick"}));
    assert!(!tracks(&mut ctx)["tracks"].as_array().unwrap().iter().any(|t| t["name"] == "Kick"));
    let _ = std::fs::remove_dir_all(dir);
}
