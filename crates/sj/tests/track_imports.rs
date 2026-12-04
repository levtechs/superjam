//! replace_all gives whole tracks, non-WAV sounds become WAVs once, unchanged library entries say nothing, and
//! kits and samplers come from a folder or an SFZ file.

use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::Session;
use std::path::{Path, PathBuf};

fn call(ctx: &mut Ctx, name: &str, a: Value) -> sj::tools::Out {
    let o = sj::tools::call(ctx, name, &a, None);
    assert!(!o.is_error, "{name} failed: {}", o.text);
    o
}

/// Imported sounds go into a sound library of the tests' own, never the person's.
fn own_library() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let root = std::env::temp_dir().join(format!("sj-imports-lib-{}", std::process::id()));
        // SAFETY: set once, before any test of this file reads the environment.
        unsafe { std::env::set_var("SJ_LIBRARY", root) };
    });
}

fn scratch(tag: &str) -> (PathBuf, Ctx) {
    own_library();
    let dir = std::env::temp_dir().join(format!("sj-imports-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ctx = Ctx::new(Session::open(Some(dir.join("T.sj"))).unwrap());
    (dir, ctx)
}

/// A short mono 16-bit WAV of a tone.
fn wav(p: &Path, hz: f64, secs: f64) {
    let rate = 44100u32;
    let n = (rate as f64 * secs) as u32;
    let mut b = vec![];
    b.extend(b"RIFF");
    b.extend((36 + n * 2).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend((rate * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend((n * 2).to_le_bytes());
    for i in 0..n {
        let v = (6000.0 * (2.0 * std::f64::consts::PI * hz * i as f64 / rate as f64).sin()) as i16;
        b.extend(v.to_le_bytes());
    }
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, b).unwrap();
}

fn tracks(ctx: &mut Ctx) -> Value {
    serde_json::from_str(&call(ctx, "get_tracks", json!({})).text).unwrap()
}

#[test]
fn replace_all_gives_whole_tracks() {
    let (_d, mut ctx) = scratch("replace");
    let secs = json!([{"id": "a", "bars": 2, "tempo": 120}, {"id": "b", "bars": 2, "tempo": 120}]);
    call(&mut ctx, "apply_song_change", json!({"change": {"sections": secs, "tracks": [
        {"name": "Lead", "sound": "supersaw", "level_db": -6, "pan": 0.3, "fx": [{"block": "room", "slider": 0.4}],
         "parts": {"a": [{"id": "m", "text": "1.1 C4 1/4"}], "b": [{"id": "m", "text": "1.1 D4 1/4"}]},
         "curves": {"a": [{"param": "level", "points": [[0, -6], [1920, 0]]}]}}]}}));
    // The script now writes only section a and no settings: the rest goes back to the defaults.
    call(&mut ctx, "apply_song_change", json!({"change": {"replace_all": true, "sections": secs, "tracks": [
        {"name": "Lead", "sound": "supersaw", "parts": {"a": [{"id": "m", "text": "1.1 E4 1/4"}]}}]}}));
    let t = &tracks(&mut ctx)["tracks"][0];
    assert_eq!(t["name"], "Lead");
    assert!(t.get("parts").and_then(|p| p.get("b")).is_none(), "{t}");
    assert!(t.get("curves").map(|c| c.as_object().unwrap().is_empty()).unwrap_or(true), "{t}");
    assert!(t.get("fx").map(|f| f.as_array().unwrap().is_empty()).unwrap_or(true), "{t}");
    assert_eq!(t.get("level_db").and_then(|x| x.as_f64()).unwrap_or(0.0), 0.0);
    assert_eq!(t.get("pan").and_then(|x| x.as_f64()).unwrap_or(0.0), 0.0);
    // Explicit empties (what the package sends) give the same song.
    let o = call(&mut ctx, "apply_song_change", json!({"change": {"replace_all": true, "sections": secs, "tracks": [
        {"name": "Lead", "sound": "supersaw", "fx": [], "parts": {"a": [{"id": "m", "text": "1.1 E4 1/4"}], "b": []}, "curves": {"a": []}}]}}));
    assert!(o.text.contains("nothing new to hear"), "{}", o.text);
}

#[test]
fn other_audio_kinds_folders_and_sfz() {
    let (d, mut ctx) = scratch("imports");
    let snd = d.join("snd");
    wav(&snd.join("tone.wav"), 220.0, 3.0);
    // An AIFF and an M4A, made with the same converter SuperJam uses.
    std::fs::create_dir_all(snd.join("kit")).unwrap();
    let mut aiff = std::process::Command::new("/usr/bin/afconvert");
    assert!(aiff.args(["-f", "AIFF", "-d", "BEI16"]).arg(snd.join("tone.wav")).arg(snd.join("kit/Snare Hit.aiff")).status().unwrap().success());
    assert!(std::process::Command::new("/usr/bin/afconvert").args(["-f", "m4af", "-d", "aac"]).arg(snd.join("tone.wav")).arg(snd.join("tone.m4a")).status().unwrap().success());
    wav(&snd.join("kit/Kick 01.wav"), 60.0, 0.3);
    wav(&snd.join("pad/Pad C4 v60.wav"), 261.6, 0.5);
    wav(&snd.join("pad/Pad C4 v127.wav"), 261.6, 0.5);
    wav(&snd.join("pad/Pad G4.wav"), 392.0, 0.5);
    wav(&snd.join("sfz/c3.wav"), 130.8, 0.5);
    std::fs::write(snd.join("sfz/p.sfz"), "<region> sample=c3.wav lokey=0 hikey=60 pitch_keycenter=48\n").unwrap();
    std::fs::write(snd.join("bad.mp3"), "not audio").unwrap();
    let p = |x: &str| snd.join(x).to_string_lossy().into_owned();

    let ch = json!({"sections": [{"id": "a", "bars": 2, "tempo": 120}],
        "library": {"kits": [{"id": "dl", "folder": p("kit")}], "samplers": [{"id": "pad", "folder": p("pad")}, {"id": "pf", "sfz": p("sfz/p.sfz")}],
                    "slices": [{"id": "ch", "file": p("tone.m4a"), "cuts": [[0, 0.5, "x"]]}]},
        "tracks": [{"name": "Vox", "parts": {"a": [{"kind": "audio", "id": "v", "file": p("tone.m4a"), "at": 0}]}},
                   {"name": "Drums", "sound": "kit:dl", "parts": {"a": [{"id": "m", "text": "1.1 kick-01, 1.3 snare-hit"}]}},
                   {"name": "Pad", "sound": "sampler:pad", "parts": {"a": [{"id": "m", "text": "1.1 D4 1/2 50"}]}}]});
    let o = call(&mut ctx, "apply_song_change", json!({"change": ch}));
    assert!(o.text.contains("converted tone.m4a to FLAC") && o.text.contains("converted Snare Hit.aiff to FLAC"), "{}", o.text);
    assert!(o.text.contains("Library: kit dl (2 rows) added"), "{}", o.text);
    let t = tracks(&mut ctx);
    let file = t["tracks"][0]["parts"]["a"][0]["file"].as_str().unwrap().to_string();
    assert!(file.starts_with("store:") && file.ends_with(".flac"), "{file}");
    assert!(song::tracks::resolve_file(Some(&ctx.session.dir), &file).is_file());
    let pad = &t["library"]["samplers"]["pad"]["zones"];
    assert_eq!(pad.as_array().unwrap().len(), 3, "{pad}");

    // The same change again: nothing converted, nothing said about the library.
    let o = call(&mut ctx, "apply_song_change", json!({"change": ch}));
    assert!(!o.text.contains("Library:") && !o.text.contains("converted"), "{}", o.text);

    // A file afconvert can't read is refused with what to do.
    let o = sj::tools::call(&mut ctx, "set_clip", &json!({"track": "Vox", "section": "a", "clip": "z", "audio": {"file": p("bad.mp3")}}), None);
    assert!(o.is_error && o.text.contains("could not turn bad.mp3 into a WAV"), "{}", o.text);

    // The small tools take folders and SFZ files too.
    let o = call(&mut ctx, "add_kit", json!({"id": "k2", "folder": p("kit")}));
    assert!(o.text.contains("kick-01, snare-hit"), "{}", o.text);
    let o = call(&mut ctx, "add_sampler", json!({"id": "s2", "sfz": p("sfz/p.sfz")}));
    assert!(o.text.contains("1 zones"), "{}", o.text);
    let o = sj::tools::call(&mut ctx, "add_sampler", &json!({"id": "s3", "folder": p("kit")}), None);
    assert!(o.is_error && o.text.contains("names its note"), "{}", o.text);
}

#[test]
fn sound_files_go_into_the_library_store() {
    let (d, mut ctx) = scratch("copies");
    let work = d.join("agent-work");
    wav(&work.join("hit.wav"), 80.0, 0.3);
    wav(&work.join("pad/C4.wav"), 261.6, 0.5);
    wav(&work.join("loop.wav"), 220.0, 1.0);
    let p = |x: &str| work.join(x).to_string_lossy().into_owned();
    let ch = json!({"sections": [{"id": "a", "bars": 2, "tempo": 120}],
        "library": {"kits": [{"id": "k", "rows": {"hit": {"file": p("hit.wav")}}}], "samplers": [{"id": "pad", "folder": p("pad")}]},
        "tracks": [{"name": "Loop", "parts": {"a": [{"kind": "audio", "id": "l", "file": p("loop.wav"), "at": 0}]}},
                   {"name": "Hits", "sound": "kit:k", "parts": {"a": [{"id": "m", "text": "1.1 hit, 1.3 hit"}]}},
                   {"name": "Pad", "sound": "sampler:pad", "parts": {"a": [{"id": "m", "text": "1.1 C4 1/2"}]}}]});
    let o = call(&mut ctx, "apply_song_change", json!({"change": ch}));
    assert!(o.text.contains("put 3 sound files in the shared sound library"), "{}", o.text);
    let t = tracks(&mut ctx);
    let files = [
        t["tracks"][0]["parts"]["a"][0]["file"].as_str().unwrap().to_string(),
        t["library"]["kits"]["k"]["rows"]["hit"]["file"].as_str().unwrap().to_string(),
        t["library"]["samplers"]["pad"]["zones"][0]["file"].as_str().unwrap().to_string(),
    ];
    for f in &files {
        assert!(f.starts_with("store:") && song::tracks::resolve_file(Some(&ctx.session.dir), f).is_file(), "{f}");
    }
    assert!(!ctx.session.dir.join("sounds").exists(), "the project holds no copies");

    // The same script again stores nothing and says nothing about it.
    let o = call(&mut ctx, "apply_song_change", json!({"change": ch}));
    assert!(!o.text.contains("sound librar"), "{}", o.text);

    // The same path with new content is stored on its own; the old version keeps its file.
    std::thread::sleep(std::time::Duration::from_millis(20));
    wav(&work.join("loop.wav"), 330.0, 1.5);
    let o = call(&mut ctx, "apply_song_change", json!({"change": ch}));
    assert!(o.text.contains("put 1 sound file in the shared sound library"), "{}", o.text);
    let now = tracks(&mut ctx)["tracks"][0]["parts"]["a"][0]["file"].as_str().unwrap().to_string();
    assert_ne!(now, files[0]);
    assert!(song::tracks::resolve_file(Some(&ctx.session.dir), &files[0]).is_file());

    // The agent deletes its work folder: the song still renders, from the store.
    std::fs::remove_dir_all(&work).unwrap();
    let o = call(&mut ctx, "render_song", json!({}));
    assert!(o.text.contains("Loop") && o.text.contains("Hits"), "{}", o.text);

    // set_clip stores too.
    wav(&d.join("other/one.wav"), 440.0, 0.5);
    let o = call(&mut ctx, "set_clip", json!({"track": "Loop", "section": "a", "clip": "o", "audio": {"file": d.join("other/one.wav").to_string_lossy()}}));
    assert!(o.text.contains("put 1 sound file in the shared sound library"), "{}", o.text);
}
