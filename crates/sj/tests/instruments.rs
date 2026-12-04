//! A project instrument made from a Faust program: refused when it fails the
//! checks, made as a draft, auditioned, kept, revised and discarded, and played
//! by a song part.

use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::Session;

fn call(ctx: &mut Ctx, name: &str, a: Value) -> sj::tools::Out {
    let o = sj::tools::call(ctx, name, &a, None);
    assert!(!o.is_error, "{name} failed: {}", o.text);
    o
}

const SYNTH: &str = r#"import("stdfaust.lib");
freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
env = en.adsr(0.01, 0.25, 0.7, 0.3, gate);
saws = (os.sawtooth(freq) + os.sawtooth(freq * 1.004)) * 0.5;
cutoff = min(16000, freq * (1.5 + 5 * env * gain));
process = saws : fi.lowpass(2, cutoff) : *(env * gain * 0.2);
"#;

#[test]
fn make_keep_and_play_an_instrument() {
    let dir = std::env::temp_dir().join(format!("sj-inst-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());

    // Kept with a warning: too loud (the track level fixes it).
    let loud = SYNTH.replace("* 0.2)", "* 1.5)");
    let o = sj::tools::call(&mut ctx, "create_instrument", &json!({"name": "Loud", "code": loud}), None);
    assert!(!o.is_error && o.text.contains("loud: a 4-note chord"), "{}", o.text);
    let o = sj::tools::call(&mut ctx, "reject_instrument", &json!({"id": "loud"}), None);
    assert!(!o.is_error, "{}", o.text);
    // Refused: an octave off, and one that never stops ringing.
    let octave = SYNTH.replace("os.sawtooth(freq) +", "os.sawtooth(freq * 2) +").replace("os.sawtooth(freq * 1.004)", "os.sawtooth(freq * 2.008)");
    let o = sj::tools::call(&mut ctx, "create_instrument", &json!({"name": "Octave", "code": octave}), None);
    assert!(o.is_error && o.text.contains("cents from the asked"), "{}", o.text);
    let drone = "import(\"stdfaust.lib\");\nfreq = hslider(\"freq\", 440, 20, 20000, 0.01);\ngate = button(\"gate\");\nprocess = os.osc(freq) * (0.1 + 0.0001 * gate);\n";
    let o = sj::tools::call(&mut ctx, "create_instrument", &json!({"name": "Drone", "code": drone}), None);
    assert!(o.is_error && o.text.contains("4 s after"), "{}", o.text);
    let o = sj::tools::call(&mut ctx, "create_instrument", &json!({"name": "Broken", "code": "process = ;"}), None);
    assert!(o.is_error && o.text.contains("does not compile"), "{}", o.text);
    assert!(!dir.join("instruments/broken").exists());

    // Made as a draft.
    let o = call(&mut ctx, "create_instrument", json!({"name": "Soft saw", "description": "two detuned saws, gently filtered", "code": SYNTH, "range": ["C2", "C6"]}));
    assert!(o.text.contains("draft") && o.text.contains("custom:soft-saw"), "{}", o.text);
    let d = o.data.unwrap();
    assert_eq!(d["instrument"], "custom:soft-saw");
    for p in d["checks"]["pitches"].as_array().unwrap() {
        assert!(p["cents"].as_f64().unwrap().abs() < 25.0, "{p}");
    }
    let o = call(&mut ctx, "list_instruments", json!({}));
    let c = &o.data.as_ref().unwrap()["custom"][0];
    assert_eq!(c["draft"], true);
    assert!(!inst::list_for(&dir).iter().any(|(n, _)| n == "custom:soft-saw"), "a draft is not in the picker");

    // Auditioned: a WAV, measurements and a picture.
    let o = call(&mut ctx, "audition_instrument", json!({"id": "soft-saw"}));
    let path = o.data.as_ref().unwrap()["path"].as_str().unwrap().to_string();
    assert!(std::path::Path::new(&path).is_file() && path.contains("/renders/") && !path.contains(".sj/"));
    assert_eq!(o.pictures.len(), 1);
    assert!(o.text.contains("cents off"), "{}", o.text);
    let o = call(&mut ctx, "audition_instrument", json!({"id": "soft-saw", "notes": "C3 E3+G3 C4"}));
    assert!(o.text.contains("C3 E3+G3 C4"), "{}", o.text);

    // Kept: in the picker.
    call(&mut ctx, "accept_instrument", json!({"id": "soft-saw"}));
    let list = inst::list_for(&dir);
    let (_, about) = list.iter().find(|(n, _)| n == "custom:soft-saw").expect("kept one in the picker");
    assert!(about.starts_with("Soft saw: two detuned"), "{about}");

    // Played by a song part.
    call(&mut ctx, "set_song", json!({"title": "t", "key": "C", "style": "rock"}));
    call(&mut ctx, "set_section", json!({"section": "a", "bars": 2, "tempo": 120, "chords": "C | F"}));
    call(&mut ctx, "set_song", json!({"order": "a"}));
    let bad = sj::tools::call(&mut ctx, "set_part", &json!({"section": "a", "part": "keys", "instrument": "custom:nothing"}), None);
    assert!(bad.is_error && bad.text.contains("custom:nothing"), "{}", bad.text);
    call(&mut ctx, "set_part", json!({"section": "a", "part": "keys", "instrument": "custom:soft-saw", "notes": "1.1 C4+E4+G4 1/2\n2.1 F4+A4+C5 1/2"}));
    call(&mut ctx, "set_mix", json!({"target": "drums", "mute": true}));
    for t in ["bass", "guitar", "lead"] {
        call(&mut ctx, "set_mix", json!({"target": t, "mute": true}));
    }
    let o = call(&mut ctx, "render_song", json!({"name": "custom"}));
    eprintln!("{}", o.text);
    let wav = ctx.session.renders_dir().join("custom.wav");
    let peak = if wav.is_file() {
        let mut r = hound::WavReader::open(&wav).unwrap();
        r.samples::<i32>().map(|s| s.unwrap().unsigned_abs()).max().unwrap_or(0) as f64 / 8_388_607.0
    } else {
        // render_song names its file itself; find the newest WAV.
        let mut v: Vec<_> = std::fs::read_dir(ctx.session.renders_dir()).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "wav") && !p.to_string_lossy().contains("instrument-")).collect();
        v.sort();
        let p = v.last().expect("render_song wrote no WAV");
        let mut r = hound::WavReader::open(p).unwrap();
        let spec = r.spec();
        if spec.sample_format == hound::SampleFormat::Float {
            r.samples::<f32>().map(|s| s.unwrap().abs() as f64).fold(0.0, f64::max)
        } else {
            r.samples::<i32>().map(|s| s.unwrap().unsigned_abs()).max().unwrap_or(0) as f64 / ((1u64 << (spec.bits_per_sample - 1)) as f64)
        }
    };
    assert!(peak > 0.01, "the custom keys part made no sound (peak {peak})");

    // Revised, then the revision discarded: back to version 1.
    let o = call(&mut ctx, "revise_instrument", json!({"id": "soft-saw", "code": SYNTH.replace("1.004", "1.007"), "name": "Wider saw"}));
    assert!(o.text.contains("Version 2"), "{}", o.text);
    assert!(inst::cache_key("custom:soft-saw").contains("/v2/"));
    let o = call(&mut ctx, "reject_instrument", json!({"id": "soft-saw"}));
    assert!(o.text.contains("back to version 1"), "{}", o.text);
    assert!(inst::cache_key("custom:soft-saw").contains("/v1/"));
    let bad = sj::tools::call(&mut ctx, "reject_instrument", &json!({"id": "soft-saw"}), None);
    assert!(bad.is_error, "{}", bad.text);

    // A draft that was never kept is removed outright.
    call(&mut ctx, "create_instrument", json!({"name": "Spare", "code": SYNTH}));
    call(&mut ctx, "reject_instrument", json!({"id": "spare"}));
    assert!(!dir.join("instruments/spare").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The starting programs in the guide pass the checks as they stand.
#[test]
fn guide_programs_pass_the_checks() {
    let t = sj::guide::topic("Making instruments").expect("guide topic");
    let progs: Vec<&str> = t.split("```faust\n").skip(1).map(|p| p.split("```").next().unwrap()).collect();
    assert_eq!(progs.len(), 4, "three instruments and one sound");
    let dir = std::env::temp_dir().join(format!("sj-inst-guide-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    for (i, p) in progs.iter().enumerate() {
        // A one-shot sound has no `freq`: it goes through create_sound.
        let tool = if p.contains("\"freq\"") { "create_instrument" } else { "create_sound" };
        let o = sj::tools::call(&mut ctx, tool, &json!({"name": format!("guide {i}"), "code": p, "length": 1.5}), None);
        eprintln!("{}\n", o.text);
        assert!(!o.is_error, "guide program {i} fails: {}", o.text);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
