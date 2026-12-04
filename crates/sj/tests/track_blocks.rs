//! create_block aimed at a song's own free tracks and buses: checked on their sound, put in their fx as a draft,
//! and refused on a band lane that plays nothing, with the track to use named.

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
    let dir = std::env::temp_dir().join(format!("sj-track-blocks-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    (dir, ctx)
}

fn song(dir: &std::path::Path) -> song::Song {
    song::store::load(dir).unwrap().unwrap()
}

fn fx_of(dir: &std::path::Path, track: &str) -> Vec<String> {
    let s = song(dir);
    let t = s.tracks.iter().find(|t| t.name == track).map(|t| t.fx.clone()).or_else(|| s.buses.iter().find(|b| b.name == track).map(|b| b.fx.clone())).unwrap();
    t.iter().map(|f| f.block.clone()).collect()
}

#[test]
fn blocks_go_on_free_tracks_and_buses_and_not_on_silent_band_lanes() {
    let (dir, mut ctx) = scratch("all");
    let change = json!({
        "as": "tester",
        "song": {"title": "T", "key": "A minor", "order": ["intro", "a"]},
        "sections": [{"id": "intro", "bars": 2, "tempo": 120}, {"id": "a", "bars": 4, "tempo": 120}],
        "buses": [{"name": "Group"}],
        "tracks": [
            // A stereo, bright synth that only plays in "a" (the checks must find it there), into the bus.
            {"name": "Piano", "role": "keys", "sound": "supersaw", "out": "Group",
             "parts": {"a": [{"kind": "notes", "id": "p", "text": "1.1 A3 1, 2.1 C4 1, 3.1 E4 1, 4.1 G3 1"}]}},
            // A mono sound.
            {"name": "Sub", "role": "bass", "sound": "sub",
             "parts": {"intro": [{"kind": "notes", "id": "s", "text": "1.1 A1 1/2, 1.3 A1 1/2, 2.1 C2 1/2, 2.3 E1 1/2"}]}}
        ]
    });
    call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": change}));
    call(&mut ctx, "keep_draft", json!({"as": "human"}));

    // The band's keys play nothing here: refused, the piano track named.
    let t = fails(&mut ctx, "create_block", json!({"as": "tester", "recipe": "tilt", "manifest": {"target": "keys"}}));
    assert!(t.contains("keys plays nothing in this song") && t.contains("target: \"Piano\""), "{t}");
    // The window's own call goes to the band lane as before.
    let o = sj::tools::call(&mut ctx, "create_block", &json!({"as": "human", "recipe": "tilt", "manifest": {"target": "keys", "id": "keys-tilt"}}), None);
    assert!(!o.text.contains("plays nothing in this song"), "{}", o.text);
    // A name that is nothing lists the tracks and buses.
    let t = fails(&mut ctx, "create_block", json!({"as": "tester", "recipe": "tilt", "manifest": {"target": "Nobody"}}));
    assert!(t.contains("Piano") && t.contains("Group"), "{t}");

    // On the free track: checked on its sound in "a", put last in its fx as a draft.
    let o = call(&mut ctx, "create_block", json!({"as": "tester", "recipe": "tilt", "manifest": {"target": "piano", "id": "piano-tilt"}}));
    assert!(o.text.contains("on the track 'Piano'") && o.text.contains("in 'a'") && o.text.contains("fx:piano-tilt"), "{}", o.text);
    assert_eq!(fx_of(&dir, "Piano"), vec!["piano-tilt"]);
    let r = call(&mut ctx, "review_draft", json!({}));
    assert!(r.text.contains("track:Piano: fx"), "{}", r.text);
    call(&mut ctx, "keep_draft", json!({"as": "human", "paths": ["track:Piano"]}));
    assert_eq!(fx_of(&dir, "Piano"), vec!["piano-tilt"]);
    assert!(sj::session::Session::open(Some(dir.clone())).unwrap().load().unwrap().chains.values().all(|c| c.iter().all(|s| s.block != "piano-tilt")));

    // It changes what the track sounds like in the render.
    let s = song(&dir);
    let spot = sj::block_spot::find(&s, "Piano").unwrap();
    let (on, _) = sj::block_spot::audio(&dir, &s, &spot, "", None, render::RATE, 6.0).unwrap();
    let (off, _) = sj::block_spot::audio(&dir, &s, &spot, "piano-tilt", None, render::RATE, 6.0).unwrap();
    let n = on.l.len().min(off.l.len());
    let e = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let diff: Vec<f32> = (0..n).map(|i| on.l[i] - off.l[i]).collect();
    assert!(e(&diff) > 0.01 * e(&off.l[..n]), "the block did not change the track: {} against {}", e(&diff), e(&off.l[..n]));

    // A second one with the same id is refused; revise_block works on it where it is.
    let t = fails(&mut ctx, "create_block", json!({"as": "tester", "recipe": "tilt", "manifest": {"target": "Sub", "id": "piano-tilt"}}));
    assert!(t.contains("already on the track 'Piano'"), "{t}");
    let o = call(&mut ctx, "revise_block", json!({"as": "tester", "block": "piano-tilt", "manifest": {"name": "Piano Tilt"}}));
    assert!(o.text.contains("version 2") && o.text.contains("'Piano'"), "{}", o.text);
    assert_eq!(fx_of(&dir, "Piano"), vec!["piano-tilt"]);

    // A mono track.
    let o = call(&mut ctx, "create_block", json!({"as": "tester", "recipe": "drive", "manifest": {"target": "Sub", "id": "sub-drive"}}));
    assert!(o.text.contains("on the track 'Sub'") && o.text.contains("in 'intro'"), "{}", o.text);
    assert_eq!(fx_of(&dir, "Sub"), vec!["sub-drive"]);

    // A bus: measured on what reaches it, gentle changes allowed as on the master.
    let o = call(&mut ctx, "create_block", json!({"as": "tester", "recipe": "glue-compress", "manifest": {"target": "Group", "id": "group-glue"}}));
    assert!(o.text.contains("on the bus 'Group'") && o.text.contains("set_bus"), "{}", o.text);
    assert_eq!(fx_of(&dir, "Group"), vec!["group-glue"]);

    // A ready-made block's own id would be shared with every track that uses the recipe: refused.
    let t = fails(&mut ctx, "create_block", json!({"as": "tester", "recipe": "tilt", "manifest": {"target": "Sub", "id": "tilt"}}));
    assert!(t.contains("ready-made"), "{t}");
    let _ = std::fs::remove_dir_all(&dir);
}
