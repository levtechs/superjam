//! The shared sound library: resolve, pin, immutability, search, save_sound, gather_sounds, a missing entry.
//! One test, because the library root comes from SJ_LIBRARY, which the whole process shares.

use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::Session;
use song::library as lib;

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

fn wav(path: &std::path::Path, hz: f32) {
    let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..4800 {
        w.write_sample(((i as f32 * hz * std::f32::consts::TAU / 48000.0).sin() * 8000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

fn sound_of(dir: &std::path::Path, track: &str) -> String {
    let s = song::store::load(dir).unwrap().unwrap();
    s.tracks.iter().find(|t| t.name == track).unwrap().sound.clone()
}

#[test]
fn shared_library() {
    let base = std::env::temp_dir().join(format!("sj-library-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("lib");
    let dir = base.join("P.sj");
    let files = base.join("files");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    wav(&files.join("kick.wav"), 60.0);
    wav(&files.join("snare.wav"), 200.0);
    // SAFETY: this file has one test, so nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("SJ_LIBRARY", &root) };
    assert_eq!(lib::root(), root);

    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    call(&mut ctx, "set_song", json!({"title": "t", "key": "A minor", "style": "club"}));
    call(&mut ctx, "set_section", json!({"section": "a", "bars": 2, "tempo": 120}));
    let kick = files.join("kick.wav").to_string_lossy().to_string();
    let snare = files.join("snare.wav").to_string_lossy().to_string();
    call(&mut ctx, "add_kit", json!({"id": "drums", "rows": {"kick": {"file": kick}, "snare": {"file": snare}}}));
    call(&mut ctx, "add_track", json!({"name": "Beat", "sound": "kit:drums"}));
    call(&mut ctx, "set_clip", json!({"track": "Beat", "section": "a", "clip": "c1", "text": "1.1 kick, 1.2 snare, 2.1 kick"}));

    // save_sound: into the library, and the song's track now plays it from there.
    let o = call(&mut ctx, "save_sound", json!({"from": "kit:drums", "name": "test-drums", "tags": ["drums", "club"], "description": "A tiny test kit."}));
    assert!(o.text.contains("lib:test-drums@1"), "{}", o.text);
    assert_eq!(sound_of(&dir, "Beat"), "lib:test-drums@1");
    let cat = lib::Catalog::load(&root).unwrap();
    let e = cat.latest("test-drums").unwrap();
    assert_eq!((e.kind.as_str(), e.version), ("kit", 1));
    assert!(e.used_by.iter().any(|u| u.contains("P.sj")), "used_by: {:?}", e.used_by);
    // Content store: each file once, by hash.
    let stored: Vec<_> = std::fs::read_dir(root.join("store")).unwrap().flatten().collect();
    assert_eq!(stored.len(), 2);

    // Resolve, with and without a version.
    let (e1, d) = lib::resolve("lib:test-drums").unwrap();
    assert_eq!(e1.version, 1);
    let lib::Def::Kit(k) = d else { panic!("not a kit") };
    assert!(k.rows.contains_key("kick") && k.rows.contains_key("snare"));
    assert!(std::path::Path::new(&k.rows["kick"].file).is_file());
    assert!(lib::resolve("lib:test-drums@1").is_ok());

    // Search.
    let o = call(&mut ctx, "search_sounds", json!({"words": "club drums"}));
    assert!(o.text.contains("lib:test-drums"), "{}", o.text);
    let o = call(&mut ctx, "search_sounds", json!({"words": "drums", "kind": "sampler"}));
    assert!(!o.text.contains("lib:test-drums@"), "{}", o.text);

    // Immutable once used: saving changed content makes version 2; the song still plays version 1, unchanged.
    let mut plib = song::tracks::Library::load(&dir);
    plib.kits.get_mut("drums").unwrap().rows.get_mut("kick").unwrap().gain_db = -6.0;
    plib.save(&dir).unwrap();
    let o = call(&mut ctx, "save_sound", json!({"from": "kit:drums", "name": "test-drums"}));
    assert!(o.text.contains("lib:test-drums@2"), "{}", o.text);
    let (_, d1) = lib::resolve("lib:test-drums@1").unwrap();
    let (_, d2) = lib::resolve("lib:test-drums@2").unwrap();
    let (lib::Def::Kit(k1), lib::Def::Kit(k2)) = (d1, d2) else { panic!("not kits") };
    assert_eq!(k1.rows["kick"].gain_db, 0.0);
    assert_eq!(k2.rows["kick"].gain_db, -6.0);
    // Same content again: nothing new.
    let o = call(&mut ctx, "save_sound", json!({"from": "kit:drums", "name": "test-drums"}));
    assert!(o.text.contains("nothing new"), "{}", o.text);
    assert_eq!(lib::Catalog::load(&root).unwrap().latest("test-drums").unwrap().version, 2);

    // Pin: a bare lib: name is stored with the version this song already plays, and the answer says so.
    call(&mut ctx, "add_track", json!({"name": "Beat 2", "sound": "kit:drums"}));
    let o = call(&mut ctx, "set_track", json!({"track": "Beat 2", "sound": "lib:test-drums"}));
    assert!(o.text.contains("stored as lib:test-drums@1"), "{}", o.text);
    assert_eq!(sound_of(&dir, "Beat 2"), "lib:test-drums@1");
    // An explicit newer version is kept as given.
    call(&mut ctx, "set_track", json!({"track": "Beat 2", "sound": "lib:test-drums@2"}));
    assert_eq!(sound_of(&dir, "Beat 2"), "lib:test-drums@2");
    // A sound the song does not play yet gets the newest version (apply_song_change pins too).
    call(&mut ctx, "save_sound", json!({"from": "kit:drums", "name": "test-drums-b"}));
    let o = call(&mut ctx, "apply_song_change", json!({"change": {"format": "superjam-change/1", "tracks": [{"name": "Beat 3", "sound": "lib:test-drums-b"}]}}));
    assert!(o.text.contains("stored as lib:test-drums-b@1, so it keeps"), "{}", o.text);
    assert_eq!(sound_of(&dir, "Beat 3"), "lib:test-drums-b@1");

    // A missing entry: refused with a plain note.
    let t = fails(&mut ctx, "set_track", json!({"track": "Beat 2", "sound": "lib:no-such-drums"}));
    assert!(t.contains("plays nothing"), "{t}");
    let t = fails(&mut ctx, "set_track", json!({"track": "Beat 2", "sound": "lib:test-drums@9"}));
    assert!(t.contains("no version 9"), "{t}");

    // A sound file saves as a one-file sound.
    let o = call(&mut ctx, "save_sound", json!({"from": snare, "name": "test-snare-hit", "tags": ["snare"]}));
    assert!(o.text.contains("lib:test-snare-hit@1"), "{}", o.text);
    assert_eq!(lib::Catalog::load(&root).unwrap().latest("test-snare-hit").unwrap().kind, "sound");

    // gather_sounds: copies only what the song plays into the project and points there.
    let o = call(&mut ctx, "gather_sounds", json!({}));
    assert!(o.text.contains("lib:test-drums@1") && o.text.contains("lib:test-drums@2"), "{}", o.text);
    let s = song::store::load(&dir).unwrap().unwrap();
    assert!(s.tracks.iter().all(|t| !lib::is_lib(&t.sound)), "{:?}", s.tracks.iter().map(|t| &t.sound).collect::<Vec<_>>());
    assert_eq!(sound_of(&dir, "Beat"), "kit:test-drums-v1");
    let plib = song::tracks::Library::load(&dir);
    for k in ["test-drums-v1", "test-drums-v2"] {
        for r in plib.kits[k].rows.values() {
            assert!(r.file.starts_with("sounds/"), "{}", r.file);
            assert!(dir.join(&r.file).is_file());
        }
    }
    // It stands on its own: with no library at all, its sounds still check.
    unsafe { std::env::set_var("SJ_LIBRARY", base.join("gone")) };
    call(&mut ctx, "set_track", json!({"track": "Beat", "level_db": -2}));
    let t = fails(&mut ctx, "set_track", json!({"track": "Beat", "sound": "lib:test-drums@1"}));
    assert!(t.contains("plays nothing"), "{t}");

    let _ = std::fs::remove_dir_all(&base);
}
