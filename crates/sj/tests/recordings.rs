//! The recording tools on a simulated guitarist: read, keep a phrase into a
//! song section, and make a bass from a riff. Set SJ_SIM_OUT to a folder to
//! also save the simulated WAVs there (for trying the tools through `sj call`).

use analyze::key::{Key, Mode};
use analyze::sim::{Rng, Style, Timing, make_score, progressions, render};
use serde_json::json;
use sj::ctx::Ctx;
use sj::session::Session;

fn play(style: Style, bpm: f64, bars: usize, wobble_ms: f64, seed: u64) -> Vec<f32> {
    let key = Key { tonic: 4, mode: Mode::Minor };
    let progs = progressions(key);
    let (_, prog) = &progs[seed as usize % progs.len()];
    let mut rng = Rng::new(seed);
    let score = make_score(style, key, prog, bpm, bars, &mut rng);
    let (mut audio, _) = render(&score, &Timing::human(seed, wobble_ms), 48000, 1.5);
    audio.extend(std::iter::repeat(0.0).take(48000 * 2));
    audio
}

fn save(path: &std::path::Path, x: &[f32]) {
    let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for v in x {
        w.write_sample((v.clamp(-1.0, 1.0) * 8_388_607.0) as i32).unwrap();
    }
    w.finalize().unwrap();
}

#[test]
fn a_simulated_guitarist_through_the_recording_tools() {
    let dir = std::env::temp_dir().join(format!("sj-rec-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let strum = play(Style::StrumEighths, 104.0, 4, 15.0, 3);
    let riff = play(Style::SingleLine, 100.0, 4, 12.0, 5);
    save(&dir.join("strum.wav"), &strum);
    save(&dir.join("riff.wav"), &riff);
    if let Ok(o) = std::env::var("SJ_SIM_OUT") {
        std::fs::create_dir_all(&o).unwrap();
        save(&std::path::Path::new(&o).join("strum.wav"), &strum);
        save(&std::path::Path::new(&o).join("riff.wav"), &riff);
    }
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    let mut call = |name: &str, a: serde_json::Value| {
        let o = sj::tools::call(&mut ctx, name, &a, None);
        println!("--- {name}\n{}", o.text);
        assert!(!o.is_error, "{name} failed: {}", o.text);
        o
    };

    let r = call("read_recording", json!({"file": "strum.wav"}));
    let d = r.data.unwrap();
    let bpm = d["bpm"].as_f64().unwrap();
    assert!((bpm / 104.0 - 1.0).abs() < 0.03, "tempo read {bpm}");
    assert!(!d["phrases"].as_array().unwrap().is_empty());
    assert_eq!(r.pictures.len(), 1);

    call("set_song", json!({"title": "Sim", "key": "Em", "style": "rock"}));
    call("set_section", json!({"section": "verse", "bars": 4, "tempo": 104, "chords": "Em | C | G | D"}));
    let k = call("keep_phrase", json!({"file": "strum.wav", "section": "verse", "lane": "guitar"}));
    let d = k.data.unwrap();
    let file = d["take"]["file"].as_str().unwrap().to_string();
    assert!(dir.join(&file).exists());
    assert_eq!(d["take"]["bars"].as_u64().unwrap(), 4);
    assert!(!d["band"]["grooves"].as_array().unwrap().is_empty());
    let song = song::store::load(&dir).unwrap().unwrap();
    assert_eq!(song.section("verse").unwrap().takes.len(), 1);

    let k = call("keep_phrase", json!({"file": "riff.wav", "known_bpm": 100}));
    let id = k.data.unwrap()["take"]["id"].as_str().unwrap().to_string();
    let b = call("bass_from_take", json!({"take": id, "section": "verse"}));
    let d = b.data.unwrap();
    assert!(dir.join(d["file"].as_str().unwrap()).exists());
    assert!(d["notes"].as_u64().unwrap() >= 4, "notes read {}", d["notes"]);
    let s = call("bass_from_take", json!({"take": id, "way": "shifted"}));
    assert_eq!(s.data.unwrap()["way"], "shifted");
    let _ = std::fs::remove_dir_all(&dir);
}
