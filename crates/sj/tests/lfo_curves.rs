//! Wobbling curves (lfos) through the tools: given in a whole change and with set_curve, checked before writing.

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

#[test]
fn lfos_go_in_and_bad_ones_are_refused() {
    let dir = std::env::temp_dir().join(format!("sj-lfo-curves-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    let wob = json!([{"from": 0, "to": 7680, "every": 480, "shape": "tri", "lo": -18, "hi": 0}]);
    call(&mut ctx, "apply_song_change", json!({"as": "tester", "change": {
        "song": {"title": "T", "order": ["drop"]},
        "sections": [{"id": "drop", "bars": 4, "tempo": 175}],
        "tracks": [{"name": "Bass", "role": "bass", "sound": "reese",
            "parts": {"drop": [{"kind": "notes", "id": "b1", "notes": [[0, 15360, "A1", 100]]}]},
            "curves": {"drop": [{"param": "level", "points": [], "lfos": wob}]}}]}}));
    let t: Value = serde_json::from_str(&call(&mut ctx, "get_tracks", json!({})).text).unwrap();
    let bass = t["tracks"].as_array().unwrap().iter().find(|x| x["name"] == "Bass").unwrap().clone();
    assert_eq!(bass["curves"]["drop"][0]["lfos"][0]["every"], 480, "{bass}");

    // set_curve takes lfos too; a 1/32 pan wobble with points around it.
    call(&mut ctx, "set_curve", json!({"as": "tester", "track": "Bass", "section": "drop", "param": "pan", "points": [[0, 0]],
        "lfos": [{"from": 3840, "to": 7680, "every": 120, "shape": "sine", "lo": -0.8, "hi": 0.8, "phase": 0.5}]}));
    let base = |lfo: Value| json!({"as": "tester", "track": "Bass", "section": "drop", "param": "pan", "points": [], "lfos": [lfo]});
    let e = fails(&mut ctx, "set_curve", base(json!({"from": 0, "to": 960, "every": 120, "lo": -2, "hi": 1})));
    assert!(e.contains("pan runs from -1"), "{e}");
    let e = fails(&mut ctx, "set_curve", base(json!({"from": 0, "to": 960, "every": 0, "lo": 0, "hi": 1})));
    assert!(e.contains("cycle length above 0"), "{e}");
    let e = fails(&mut ctx, "set_curve", base(json!({"from": 960, "to": 960, "every": 120, "lo": 0, "hi": 1})));
    assert!(e.contains("must end after it"), "{e}");
    let e = fails(&mut ctx, "set_curve", base(json!({"from": 0, "to": 99999, "every": 120, "lo": 0, "hi": 1})));
    assert!(e.contains("outside the section"), "{e}");
    let e = fails(&mut ctx, "set_curve", base(json!({"from": 0, "to": 960, "every": 120, "shape": "wiggle", "lo": 0, "hi": 1})));
    assert!(e.contains("sine") && e.contains("square"), "{e}");
    // The render reads it without trouble.
    call(&mut ctx, "render_song", json!({"as": "tester"}));
    let _ = std::fs::remove_dir_all(&dir);
}
