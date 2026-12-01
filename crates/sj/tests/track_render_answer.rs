//! What render_song and export_song_wav say about a song of free tracks: buses, curves, ducks, the
//! safety limiter in dB, stems, one track alone, everything (mutes ignored), the style-aware checks,
//! list_blocks, and the master chain through set_bus and the change format.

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
    let dir = std::env::temp_dir().join(format!("sj-render-answer-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    (dir, ctx)
}

fn four_on_floor() -> String {
    (1..=4).flat_map(|b| (1..=4).map(move |q| format!("{b}.{q} kick"))).collect::<Vec<_>>().join(", ")
}

fn club(style: &str) -> Value {
    json!({
        "as": "tester", "replace_all": true,
        "song": {"title": "C", "style": style, "order": ["intro", "drop"]},
        "sections": [{"id": "intro", "bars": 4, "tempo": 124}, {"id": "drop", "bars": 4, "tempo": 124}],
        "buses": [{"name": "Verb", "fx": [{"block": "room", "slider": 1}]}],
        "tracks": [
            {"name": "Kick", "sound": "kit:club", "parts": {"intro": [{"kind": "notes", "id": "k", "text": four_on_floor()}], "drop": [{"kind": "notes", "id": "k", "text": four_on_floor()}]}},
            {"name": "Bass", "sound": "sub", "duck": {"by": "Kick", "depth": 0.7, "release": 0.5},
             "parts": {"drop": [{"kind": "notes", "id": "b", "text": "1.1 A1 4, 2.1 A1 4, 3.1 F1 4, 4.1 G1 4"}]}},
            {"name": "Lead", "sound": "supersaw", "fx": [{"block": "filter", "slider": 1}], "sends": {"Verb": -6},
             "parts": {"intro": [{"kind": "notes", "id": "l", "text": "1.1 A4 16"}], "drop": [{"kind": "notes", "id": "l", "text": "1.1 A4 4, 2.1 E5 4"}]},
             "curves": {"intro": [{"param": "fx:filter.cutoff", "points": [[0, 300], [15360, 16000, "exp"]]}]}}
        ]
    })
}

#[test]
fn render_answer_for_free_tracks() {
    let (dir, mut ctx) = scratch("render");
    call(&mut ctx, "apply_song_change", json!({"change": club("club")}));
    let o = call(&mut ctx, "render_song", json!({"stems": true}));
    let t = &o.text;
    let d = o.data.clone().unwrap();
    // One scale, peaks labelled, curves, buses, ducks, limiter in dB, wording for tracks.
    assert!(t.contains("loudness in LUFS as heard"), "{t}");
    assert!(t.contains("before the buses and the master"), "{t}");
    assert!(t.contains("Lead: fx:filter.cutoff 300->16000 in intro"), "{t}");
    assert!(t.contains("Verb: peak"), "{t}");
    assert!(t.contains("Bass under Kick"), "{t}");
    assert!(!t.contains("limiter caught"), "{t}");
    assert!(t.contains("The loudest section is drop"), "{t}");
    assert!(t.contains("set_track / set_clip / set_curve"), "{t}");
    assert!(!t.contains("choruses louder than verses"), "{t}");
    assert_eq!(t.matches("Song draft pending").count(), 1, "{t}");
    // Club style: thin intro is normal, bands compared with the club reference.
    assert!(!t.contains("has no bass"), "{t}");
    assert!(!t.contains("has no drums"), "{t}");
    assert!(t.contains("Normal for club music"), "{t}");
    assert!(d["limiter"]["limiter_max_db"].is_number());
    // Duck depth is measured: some dB below zero in the drop.
    let ducks = d["measured"]["ducks"].to_string();
    assert!(ducks.contains("drop"), "{ducks}");
    // Stems: a file per track and bus.
    let stems = d["stems"].as_array().unwrap();
    assert_eq!(stems.len(), 4, "{stems:?}");
    for s in stems {
        assert!(std::path::Path::new(s["wav"].as_str().unwrap()).exists());
    }

    // A rock song with the same tracks: the bare intro is worth a word, the reference is plain pink.
    let mut ch = club("rock");
    ch["replace_all"] = json!(false);
    call(&mut ctx, "apply_song_change", json!({"change": {"as": "tester", "song": {"style": "rock"}}}));
    let o = call(&mut ctx, "render_song", json!({}));
    assert!(o.text.contains("'intro' has no bass"), "{}", o.text);
    assert!(!o.text.contains("Normal for"), "{}", o.text);

    // One track alone, and everything with a track muted.
    call(&mut ctx, "set_track", json!({"track": "Lead", "mute": true}));
    let o = call(&mut ctx, "export_song_wav", json!({"track": "Bass"}));
    assert!(o.text.contains("'Bass' alone"), "{}", o.text);
    assert!(std::path::Path::new(o.data.unwrap()["path"].as_str().unwrap()).exists());
    assert!(fails(&mut ctx, "export_song_wav", json!({"track": "Nope"})).contains("Tracks: Kick, Bass, Lead"));
    let o = call(&mut ctx, "export_song_wav", json!({"everything": true}));
    assert!(o.text.contains("Everything plays: Lead back in"), "{}", o.text);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn list_blocks_names_the_curve_params() {
    let (dir, mut ctx) = scratch("blocks");
    let o = call(&mut ctx, "list_blocks", json!({"query": "filter"}));
    assert!(o.text.contains("fx:filter.cutoff"), "{}", o.text);
    assert!(o.text.contains("20..20000 Hz"), "{}", o.text);
    assert!(fails(&mut ctx, "list_blocks", json!({"query": "zzzz"})).contains("no block matches"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn master_chain_through_set_bus_and_change() {
    let (dir, mut ctx) = scratch("master");
    call(&mut ctx, "apply_song_change", json!({"change": club("club")}));
    // All problems at once, nothing changed.
    let e = fails(&mut ctx, "set_bus", json!({"bus": "master", "fx": ["nope", {"block": "limit", "options": {"cutof": 1}}]}));
    assert!(e.contains("2 problems"), "{e}");
    let o = call(&mut ctx, "set_bus", json!({"bus": "master", "fx": [{"block": "limit", "slider": 0.5}], "level_db": -2}));
    assert!(o.text.contains("master-limit"), "{}", o.text);
    let st = ctx.session.load().unwrap();
    assert!(st.blocks.contains_key("master-limit"));
    // The change format: a new list replaces what the agent put there.
    let o = call(&mut ctx, "apply_song_change", json!({"change": {"as": "tester", "master": {"fx": ["slap-echo"]}}}));
    assert!(o.text.contains("Master:"), "{}", o.text);
    assert!(!o.text.contains("nothing new to hear"), "{}", o.text);
    let st = ctx.session.load().unwrap();
    let chain: Vec<String> = st.chains["master"].iter().map(|s| s.block.clone()).collect();
    assert_eq!(chain, vec!["master-slap-echo".to_string()]);
    let _ = std::fs::remove_dir_all(dir);
}
