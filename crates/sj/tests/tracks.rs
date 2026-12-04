//! Free tracks through the tools: a whole change, checks that refuse before writing, the draft tree, a partial keep,
//! the person's own edits staying when an agent changes the same thing, and the speed of a big change.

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
    // News of the person's edits comes first, then the JSON.
    let at = if o.text.starts_with('{') { 0 } else { o.text.find("\n{").map(|i| i + 1).unwrap() };
    serde_json::from_str(&o.text[at..]).unwrap()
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

    let _ = std::fs::remove_dir_all(&dir);
}

fn hits(ctx: &mut Ctx, track: &str, sec: &str) -> usize {
    let t = tracks(ctx);
    let tr = t["tracks"].as_array().unwrap().iter().find(|x| x["name"] == track).cloned();
    tr.map(|tr| tr["parts"][sec].as_array().map(|cl| cl.iter().map(|c| c["notes"].as_array().map_or(0, |n| n.len())).sum()).unwrap_or(0)).unwrap_or(usize::MAX)
}

#[test]
fn the_persons_own_edits_stay_when_an_agent_writes_over_them() {
    let (dir, mut ctx) = scratch("theirs");
    let kick4 = json!({"tracks": [{"name": "Kick", "parts": {"drop": [{"kind": "notes", "id": "k1", "text": "1.1 kick, 1.2 kick, 1.3 kick, 1.4 kick"}]}}]});
    call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": change()}));
    call(&mut ctx, "accept_song", json!({"as": "human"}));
    // The person thins the kick and turns it down.
    call(&mut ctx, "set_clip", json!({"as": "human", "track": "Kick", "section": "drop", "clip": "k1", "text": "1.1 kick, 1.3 kick"}));
    call(&mut ctx, "set_track", json!({"as": "human", "track": "Kick", "level_db": -4}));

    // The agent's next call hears about it first.
    let o = call(&mut ctx, "get_tracks", json!({"as": "tester", "json": true}));
    let news = o.data.as_ref().and_then(|d| d["news"].as_str()).map(String::from).unwrap_or_else(|| o.text.clone());
    assert!(news.contains("track:Kick/drop") && news.contains("track:Kick.level_db"), "{news}");

    // Re-running its script keeps theirs, writes the rest, and says what it kept.
    let mut again = change();
    again["tracks"][1]["level_db"] = json!(-2);
    let o = call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": again}));
    assert!(o.text.contains("track:Kick/drop: kept theirs"), "{}", o.text);
    assert_eq!(hits(&mut ctx, "Kick", "drop"), 2);
    let t = tracks(&mut ctx);
    let level = |t: &Value, n: &str| t["tracks"].as_array().unwrap().iter().find(|x| x["name"] == n).unwrap()["level_db"].as_f64().unwrap_or(0.0);
    assert_eq!(level(&t, "Kick"), -4.0);
    assert_eq!(level(&t, "Bass"), -2.0, "the agent's own change went through");

    // Asked to redo it, the agent passes `over`; the person rejects that, and their edit is theirs again.
    let o = call(&mut ctx, "apply_song_change", json!({"as": "tester", "over": ["track:Kick/drop"], "change": kick4}));
    assert!(!o.text.contains("kept theirs"), "{}", o.text);
    assert_eq!(hits(&mut ctx, "Kick", "drop"), 4);
    call(&mut ctx, "reject_song", json!({"as": "human"}));
    assert_eq!(hits(&mut ctx, "Kick", "drop"), 2);
    let o = call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": kick4}));
    assert!(o.text.contains("kept theirs"), "{}", o.text);
    assert_eq!(hits(&mut ctx, "Kick", "drop"), 2);
    // Knowing their edit, a new idea of the agent's for that part goes in (the person was told what it did).
    let o = call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": {"tracks": [
        {"name": "Kick", "parts": {"drop": [{"kind": "notes", "id": "k1", "text": "1.1 kick, 1.3 kick, 1.4 kick"}]}}]}}));
    assert!(!o.text.contains("kept theirs"), "{}", o.text);
    assert_eq!(hits(&mut ctx, "Kick", "drop"), 3);
    call(&mut ctx, "reject_song", json!({"as": "human"}));

    // A track the person removed stays removed.
    call(&mut ctx, "accept_song", json!({"as": "human"}));
    call(&mut ctx, "remove_track", json!({"as": "human", "track": "Bass"}));
    let o = call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": change()}));
    assert!(o.text.contains("track:Bass: kept theirs (they removed it)"), "{}", o.text);
    assert_eq!(hits(&mut ctx, "Bass", "drop"), usize::MAX);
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

#[test]
fn an_edit_during_a_draft_keeps_only_what_the_person_touched() {
    let (dir, mut ctx) = scratch("rebase");
    call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": change()}));
    call(&mut ctx, "accept_song", json!({"as": "human"}));
    // The agent's draft changes the kick and the bass; the person turns the bass down meanwhile.
    call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": {"tracks": [
        {"name": "Kick", "parts": {"drop": [{"kind": "notes", "id": "k1", "text": "1.1 kick"}]}},
        {"name": "Bass", "parts": {"drop": [{"kind": "notes", "id": "b1", "text": "1.1 A1 1/4"}]}}]}}));
    call(&mut ctx, "set_track", json!({"as": "human", "track": "Bass", "level_db": -6}));
    let song = sj::tools::call(&mut ctx, "get_state", &json!({}), None);
    assert!(!song.is_error, "{}", song.text);
    // Rejecting the draft leaves the person's level and none of the agent's notes.
    call(&mut ctx, "reject_song", json!({"as": "human"}));
    assert_eq!(hits(&mut ctx, "Kick", "drop"), 4);
    assert_eq!(hits(&mut ctx, "Bass", "drop"), 2);
    let t = tracks(&mut ctx);
    let bass = t["tracks"].as_array().unwrap().iter().find(|x| x["name"] == "Bass").unwrap().clone();
    assert_eq!(bass["level_db"].as_f64(), Some(-6.0), "{bass}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Round 40: an agent made the song before the person opened it; the person adds a track of their own and edits a
/// part; the agent re-runs with two changes. The review lists only those (not the whole song from empty), never the
/// person's track; keeping one line keeps the rest of the song; the part left out stays out when the agent re-runs.
#[test]
fn a_song_nothing_was_kept_of_reviews_only_the_new_changes_and_refusals_stay() {
    let (dir, mut ctx) = scratch("adopt");
    call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": change()}));
    // The window opens the project: the agent's song is where the person starts.
    assert!(song::draft::adopt(&dir).unwrap());
    let r = call(&mut ctx, "review_draft", json!({}));
    assert!(r.text.contains("There is no song draft"), "{}", r.text);

    // The person adds their own track.
    let mut ctx_h = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    let o = sj::tools::call(&mut ctx_h, "add_track", &json!({"name": "My line", "sound": "lead"}), Some("human".into()));
    assert!(!o.is_error, "{}", o.text);

    // The agent changes two things: more kicks in drop, and Bass hits in intro.
    let mut c = change();
    c["tracks"][0]["parts"]["drop"][0]["text"] = json!("1.1 kick, 1.2 kick, 1.3 kick, 1.4 kick, 2.1 kick");
    c["tracks"][1]["parts"]["intro"] = json!([{"kind": "notes", "id": "b0", "notes": [[0, 480, "A1", 100]]}]);
    call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": c.clone()}));
    let r = call(&mut ctx, "review_draft", json!({}));
    let nodes = r.data.as_ref().unwrap()["nodes"].as_array().unwrap().clone();
    let paths: Vec<&str> = nodes.iter().map(|n| n["path"].as_str().unwrap()).collect();
    assert!(nodes.len() <= 6, "only the agent's two changes: {paths:?}");
    assert!(!paths.iter().any(|p| p.contains("My line")), "the person's own track is not the agent's: {paths:?}");
    assert!(nodes.iter().any(|n| n["path"] == "track:Bass/intro" && n["adds"] == true), "{nodes:?}");

    // The person keeps only the kick change: the rest of the song (and their own track) stays.
    let o = sj::tools::call(&mut ctx_h, "keep_draft", &json!({"paths": ["track:Kick/drop"]}), Some("human".into()));
    assert!(!o.is_error, "{}", o.text);
    // The agent is told what was kept, not only what was left out.
    let g = call(&mut ctx, "get_tracks", json!({"as": "tester"}));
    assert!(g.text.contains("kept this much of your draft: track:Kick"), "{}", g.text);
    assert!(g.text.contains("They left out: track:Bass"), "{}", g.text);
    let t = tracks(&mut ctx);
    let names: Vec<&str> = t["tracks"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"Kick") && names.contains(&"Bass") && names.contains(&"My line"), "{names:?}");
    assert_eq!(hits(&mut ctx, "Kick", "drop"), 5);
    assert_eq!(hits(&mut ctx, "Bass", "intro"), 0);

    // The agent re-runs the same script: the Bass intro it was refused does not come back.
    let o = call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": c}));
    assert_eq!(hits(&mut ctx, "Bass", "intro"), 0, "{}", o.text);
    assert!(o.text.contains("left your change out of an earlier draft"), "{}", o.text);
    let _ = std::fs::remove_dir_all(&dir);
}
