//! The window's one-press song actions as tools: copy_part, set_energy, bring_back_part.

use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::Session;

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

#[test]
fn copy_energy_and_bring_back() {
    let dir = std::env::temp_dir().join(format!("sj-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    for (id, chords) in [("verse", "Am | F | C | G"), ("chorus", "F | G | Am | Am"), ("outro", "")] {
        call(&mut ctx, "set_section", json!({"id": id, "bars": 4, "tempo": 100, "chords": chords}));
    }
    call(&mut ctx, "set_bass", json!({"section": "verse", "style": "walking"}));

    // The bass goes where there are chords; the outro has none and says so.
    let t = call(&mut ctx, "copy_part", json!({"from": "verse", "lane": "bass", "as": "bot"}));
    assert!(t.contains("in chorus") && t.contains("outro (no chords yet)"), "{t}");
    assert!(t.contains("Song draft pending"), "an agent's copy is a draft: {t}");
    let song = song::store::load(&dir).unwrap().unwrap();
    assert_eq!(song.section("chorus").unwrap().bass.as_ref().unwrap().style.as_deref(), Some("walking"));
    assert!(song.section("outro").unwrap().bass.is_none());
    assert!(fails(&mut ctx, "copy_part", json!({"from": "verse", "lane": "keys"})).contains("has no keys"));

    let t = call(&mut ctx, "set_energy", json!({"section": "chorus", "level": "big"}));
    assert!(t.contains("busier bass"), "{t}");
    let b = song::store::load(&dir).unwrap().unwrap().section("chorus").unwrap().bass.clone().unwrap();
    assert!(b.busier && b.octave_jumps && !b.simpler);
    call(&mut ctx, "set_energy", json!({"section": "chorus", "level": "quiet"}));
    let b = song::store::load(&dir).unwrap().unwrap().section("chorus").unwrap().bass.clone().unwrap();
    assert!(b.simpler && !b.busier);
    assert!(fails(&mut ctx, "set_energy", json!({"section": "outro", "level": "big"})).contains("no drums or bass"));

    // A part the window remembered when the person put a take in its place.
    assert!(fails(&mut ctx, "bring_back_part", json!({"section": "verse", "lane": "bass"})).contains("no built-in part"));
    let mut bass = serde_json::to_value(song::store::load(&dir).unwrap().unwrap().section("verse").unwrap().bass.clone().unwrap()).unwrap();
    bass["style"] = json!("root8");
    std::fs::write(dir.join("replaced-parts.json"), json!({"outro/bass": bass}).to_string()).unwrap();
    call(&mut ctx, "bring_back_part", json!({"section": "outro", "lane": "bass"}));
    let song = song::store::load(&dir).unwrap().unwrap();
    assert_eq!(song.section("outro").unwrap().bass.as_ref().unwrap().style.as_deref(), Some("root8"));
    assert_eq!(std::fs::read_to_string(dir.join("replaced-parts.json")).unwrap().trim(), "{}");
    let _ = std::fs::remove_dir_all(&dir);
}
