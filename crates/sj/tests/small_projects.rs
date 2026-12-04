//! Small projects: sound files a song names live once in the library's store, never in the project's sounds/.
//! One test, because the library root comes from SJ_LIBRARY, which the whole process shares.

use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::Session;
use song::library as lib;
use song::tracks::{Clip, Library, resolve_file};
use std::path::{Path, PathBuf};

fn call(ctx: &mut Ctx, name: &str, a: Value) -> sj::tools::Out {
    let o = sj::tools::call(ctx, name, &a, None);
    assert!(!o.is_error, "{name} failed: {}", o.text);
    o
}

fn wav(path: &Path, hz: f32) {
    let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..4800 {
        w.write_sample(((i as f32 * hz * std::f32::consts::TAU / 48000.0).sin() * 8000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

fn store_count(root: &Path) -> usize {
    std::fs::read_dir(root.join("store")).map(|r| r.flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count()).unwrap_or(0)
}

fn clip_files(s: &song::model::Song) -> Vec<String> {
    s.tracks.iter().flat_map(|t| t.parts.values().flatten()).filter_map(|c| if let Clip::Audio(a) = c { Some(a.file.clone()) } else { None }).collect()
}

fn lib_files(l: &Library) -> Vec<String> {
    let mut v: Vec<String> = l.kits.values().flat_map(|k| k.rows.values().flat_map(|r| std::iter::once(r.file.clone()).chain(r.alt.iter().cloned()))).collect();
    v.extend(l.samplers.values().flat_map(|s| s.zones.iter().map(|z| z.file.clone())));
    v
}

fn project(base: &Path, name: &str) -> (PathBuf, Ctx) {
    let dir = base.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    call(&mut ctx, "set_song", json!({"title": "t", "key": "A minor", "style": "club"}));
    call(&mut ctx, "set_section", json!({"section": "a", "bars": 2, "tempo": 120}));
    (dir, ctx)
}

#[test]
fn sounds_live_in_the_store() {
    let base = std::env::temp_dir().join(format!("sj-small-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("lib");
    let files = base.join("files");
    std::fs::create_dir_all(files.join("kit")).unwrap();
    std::fs::create_dir_all(files.join("keys")).unwrap();
    wav(&files.join("kick.wav"), 60.0);
    wav(&files.join("snare.wav"), 200.0);
    wav(&files.join("loop.wav"), 330.0);
    wav(&files.join("kit/Clap 01.wav"), 900.0);
    wav(&files.join("kit/Rim.wav"), 1500.0);
    wav(&files.join("keys/C4.wav"), 261.6);
    wav(&files.join("keys/E4.wav"), 329.6);
    // SAFETY: this file has one test, so nothing else reads the environment meanwhile.
    unsafe {
        std::env::set_var("SJ_LIBRARY", &root);
        std::env::set_var("SJ_CACHE", base.join("cache"));
    }
    let p = |n: &str| files.join(n).to_string_lossy().to_string();

    // 1. Bringing files in: set_clip, add_kit (files and a folder), add_sampler (zones and a folder), apply_song_change.
    let (dir, mut ctx) = project(&base, "A");
    call(&mut ctx, "add_kit", json!({"id": "drums", "rows": {"kick": {"file": p("kick.wav")}, "snare": {"file": p("snare.wav")}}}));
    assert_eq!(store_count(&root), 2);
    // The same file brought in again (another kit, another call) is stored once.
    call(&mut ctx, "add_kit", json!({"id": "again", "rows": {"k": {"file": p("kick.wav")}}}));
    assert_eq!(store_count(&root), 2);
    call(&mut ctx, "add_kit", json!({"id": "folder", "folder": p("kit")}));
    call(&mut ctx, "add_sampler", json!({"id": "tone", "zones": [{"file": p("loop.wav"), "root": 64}]}));
    call(&mut ctx, "add_sampler", json!({"id": "keys", "folder": p("keys")}));
    call(&mut ctx, "add_track", json!({"name": "Beat", "sound": "kit:drums"}));
    call(&mut ctx, "set_clip", json!({"track": "Beat", "section": "a", "clip": "c1", "text": "1.1 kick, 1.2 snare"}));
    call(&mut ctx, "add_track", json!({"name": "Loop"}));
    call(&mut ctx, "set_clip", json!({"track": "Loop", "section": "a", "clip": "l1", "audio": {"file": p("loop.wav")}}));
    let o = call(&mut ctx, "apply_song_change", json!({"change": {"library": {"kits": [{"id": "more", "rows": {"snap": {"file": p("snare.wav")}}}]}}}));
    assert!(!o.text.contains("sounds/"), "{}", o.text);
    assert!(!dir.join("sounds").exists(), "nothing is written into the project's sounds/");
    let plib = Library::load(&dir);
    let names = lib_files(&plib);
    assert!(!names.is_empty() && names.iter().all(|f| f.starts_with(lib::STORE)), "{names:?}");
    let song = song::store::load(&dir).unwrap().unwrap();
    let clips = clip_files(&song);
    assert!(clips.len() == 1 && clips[0].starts_with(lib::STORE), "{clips:?}");
    for f in names.iter().chain(&clips) {
        assert!(resolve_file(Some(&dir), f).is_file(), "{f} resolves to the store");
    }
    // kick, snare, loop, clap, rim, C4, E4: seven sounds, each once.
    assert_eq!(store_count(&root), 7);
    let r = call(&mut ctx, "render_song", json!({}));
    assert!(!r.text.contains("so it plays nothing"), "{}", r.text);

    // 2. Adopt: an older project naming sounds/... moves them into the store as one song version.
    let (old, mut octx) = project(&base, "Old");
    std::fs::create_dir_all(old.join("sounds")).unwrap();
    wav(&old.join("sounds/hit.wav"), 440.0);
    call(&mut octx, "add_track", json!({"name": "Hit"}));
    call(&mut octx, "set_clip", json!({"track": "Hit", "section": "a", "clip": "h", "audio": {"file": "sounds/hit.wav"}}));
    call(&mut octx, "set_track", json!({"track": "Hit", "level_db": -3}));
    let before = song::store::load(&old).unwrap().unwrap();
    assert_eq!(clip_files(&before), vec!["sounds/hit.wav".to_string()]);
    let text = sj::adopt::adopt(&old, false).unwrap();
    assert!(text.contains("1 sound file"), "{text}");
    let after = song::store::load(&old).unwrap().unwrap();
    assert_eq!(after.rev, before.rev + 1, "one new version");
    assert!(clip_files(&after)[0].starts_with(lib::STORE));
    std::fs::remove_dir_all(old.join("sounds")).unwrap();
    // Every older version still plays: sounds/hit.wav is found through adopted.json.
    for rev in song::store::versions(&old) {
        let s = song::store::read_version(&old, rev).unwrap();
        for f in clip_files(&s) {
            let path = resolve_file(Some(&old), &f);
            assert!(path.is_file() && path.starts_with(lib::store_dir()), "version {rev}: {f} -> {}", path.display());
        }
    }
    // Undo goes back to the version naming sounds/..., and it still plays.
    call(&mut octx, "undo_song", json!({}));
    let undone = song::store::load(&old).unwrap().unwrap();
    assert_eq!(clip_files(&undone), vec!["sounds/hit.wav".to_string()]);
    let r = call(&mut octx, "render_song", json!({}));
    assert!(!r.text.contains("so it plays nothing"), "{}", r.text);
    assert!(r.data.as_ref().unwrap()["tracks"][0]["peak_db"].as_f64().unwrap() > -40.0, "the hit sounds");

    // 3. Gather: the project gets copies of what it plays and plays with an empty library.
    let o = call(&mut ctx, "gather_sounds", json!({}));
    assert!(o.text.contains("copied in"), "{}", o.text);
    let plib = Library::load(&dir);
    let song = song::store::load(&dir).unwrap().unwrap();
    for f in lib_files(&plib).iter().chain(&clip_files(&song)) {
        assert!(!f.starts_with(lib::STORE) && f.starts_with("sounds/"), "{f}");
        assert!(dir.join(f).is_file(), "{f}");
    }
    let empty = base.join("empty-lib");
    std::fs::create_dir_all(&empty).unwrap();
    unsafe { std::env::set_var("SJ_LIBRARY", &empty) };
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    let r = call(&mut ctx, "render_song", json!({}));
    assert!(!r.text.contains("so it plays nothing"), "{}", r.text);
    let peaks: Vec<f64> = r.data.as_ref().unwrap()["tracks"].as_array().unwrap().iter().filter_map(|t| t["peak_db"].as_f64()).collect();
    assert!(peaks.len() == 2 && peaks.iter().all(|p| *p > -40.0), "both tracks sound: {peaks:?}");

    // A store name that is gone plays nothing and says so.
    let (_, mut c) = project(&base, "B");
    call(&mut c, "add_track", json!({"name": "Gone"}));
    let o = sj::tools::call(&mut c, "set_clip", &json!({"track": "Gone", "section": "a", "clip": "g", "audio": {"file": "store:0000000000.flac"}}), None);
    assert!(o.is_error && o.text.contains("plays nothing"), "{}", o.text);

    let _ = std::fs::remove_dir_all(&base);
}
