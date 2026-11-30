//! set_key: moves a section (or the song) by semitones or to a key, says what moved, keeps the
//! idea's key in ideas.json in step (also on undo), and moving back gives back the same song file.

use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::Session;

fn call(ctx: &mut Ctx, name: &str, a: Value) -> sj::tools::Out {
    let o = sj::tools::call(ctx, name, &a, None);
    assert!(!o.is_error, "{name} failed: {}", o.text);
    o
}

fn idea_json(section: &str, key: &str, chords: &str) -> Value {
    json!({
        "section": section, "lane": "guitar", "genre": null, "layers": [],
        "band": {"grooves": [], "bass": []},
        "take": {
            "id": "t1", "file": "takes/t1.wav", "played_file": "takes/t1.wav", "bpm": 120.0, "bars": 4, "beats_per_bar": 4,
            "key": key, "key_sure": 0.8, "chords": chords, "chords_sure": 0.7,
            "chord_bars": [{"bar": 1, "start_s": 0.0, "chords": [[0, "A"]], "sure": 0.7}],
            "other_tempos": [], "single_line": false, "swing": 0.0, "density": 1.0, "onsets": [], "tightened": false,
            "moved_ms": [0.0, 0.0], "from_s": 0.0, "to_s": 8.0, "took_ms": 1.0, "rate": 48000
        }
    })
}

fn strip(t: &str) -> Value {
    let mut v: Value = serde_json::from_str(t).unwrap();
    for k in ["rev", "parent", "note"] {
        v.as_object_mut().unwrap().remove(k);
    }
    v
}

#[test]
fn set_key_moves_a_part_and_back() {
    let dir = std::env::temp_dir().join(format!("sj-key-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("takes")).unwrap();
    let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(dir.join("takes/t1.wav"), spec).unwrap();
    for i in 0..(48000 * 8) {
        w.write_sample(((i as f32 * 220.0 * std::f32::consts::TAU / 48000.0).sin() * 8000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    let mut ctx = Ctx::new(Session::open(Some(dir.clone())).unwrap());
    call(&mut ctx, "set_song", json!({"title": "t", "key": "E minor", "style": "rock"}));
    call(&mut ctx, "set_section", json!({"section": "a", "bars": 4, "tempo": 120, "chords": "Em | C | G | D"}));
    call(&mut ctx, "set_section", json!({"section": "c", "bars": 4, "tempo": 120, "chords": "A | D | E | A"}));
    call(&mut ctx, "set_song", json!({"order": "a c"}));
    call(&mut ctx, "set_drums", json!({"section": "c", "tab": "tempo 120 meter 4/4 grid 4 bars 1\nSN|----x-------x---|\nBD|x-------x-------|", "fill": "none"}));
    call(&mut ctx, "set_part", json!({"section": "c", "part": "lead", "instrument": "voice", "notes": "1.1 E5 1/4 90"}));
    call(&mut ctx, "set_take", json!({"section": "c", "take": "r1", "file": "takes/t1.wav", "lane": "guitar", "at_bar": 0, "len_bars": 4}));
    let song_dir = song::store::load(&ctx.session.dir).ok().flatten().and_then(|s| s.dir).unwrap();
    std::fs::write(song_dir.join("ideas.json"), serde_json::to_string_pretty(&json!([idea_json("c", "A major", "A | D | E | A")])).unwrap()).unwrap();
    let before = std::fs::read_to_string(song_dir.join("song.json")).unwrap();
    let drums_before = song::store::load(&song_dir).unwrap().unwrap().section("c").unwrap().drums.clone();

    // To the rest's key: A major to E minor (G major) is 2 semitones down.
    let o = call(&mut ctx, "set_key", json!({"section": "c", "key": "E minor"}));
    eprintln!("answer: {}", o.text.lines().next().unwrap());
    assert!(o.text.starts_with("Moved \"c\" 2 semitones down, from A major to G major. The recorded playing was pitch-shifted"), "{}", o.text);
    let s1 = song::store::load(&song_dir).unwrap().unwrap();
    let c = s1.section("c").unwrap();
    assert_eq!(c.chords, "G | C | D | G");
    assert_eq!(c.takes[0].semitones, -2.0);
    assert_eq!(c.parts["lead"].notes[0].key, 74, "E5 down 2 is D5");
    assert_eq!(c.drums, drums_before, "drums do not move");
    assert_eq!(s1.section("a").unwrap().chords, "Em | C | G | D", "the other section stays");
    assert_eq!(s1.key, "E minor");
    let ideas = jam::load_ideas(&song_dir);
    assert_eq!(ideas[0].take.key, "G major");
    assert_eq!(ideas[0].take.chords, "G | C | D | G");
    assert_eq!(ideas[0].take.chord_bars[0].chords[0].1, "G");
    // It renders.
    let o = call(&mut ctx, "render_song", json!({"name": "k"}));
    assert!(!o.text.is_empty());
    // Already there.
    let o = sj::tools::call(&mut ctx, "set_key", &json!({"section": "c", "key": "G major"}), None);
    assert!(o.is_error && o.text.contains("already"), "{}", o.text);

    // Undo puts the idea's key back with the song.
    call(&mut ctx, "undo_song", json!({}));
    assert_eq!(jam::load_ideas(&song_dir)[0].take.key, "A major");
    assert_eq!(strip(&before), strip(&std::fs::read_to_string(song_dir.join("song.json")).unwrap()));

    // By semitones, up 2 and down 2: the same song file.
    let o = call(&mut ctx, "set_key", json!({"section": "c", "semitones": 2}));
    assert!(o.text.contains("2 semitones up, from A major to B major"), "{}", o.text);
    assert_eq!(song::store::load(&song_dir).unwrap().unwrap().section("c").unwrap().chords, "B | E | F# | B");
    call(&mut ctx, "set_key", json!({"section": "c", "semitones": -2}));
    assert_eq!(strip(&before), strip(&std::fs::read_to_string(song_dir.join("song.json")).unwrap()), "up 2 and down 2 gives the same song");
    assert_eq!(jam::load_ideas(&song_dir)[0].take.key, "A major");

    // The whole song.
    let o = call(&mut ctx, "set_key", json!({"semitones": -4}));
    assert!(o.text.starts_with("Moved the whole song 4 semitones down, from E minor to C minor"), "{}", o.text);
    let s2 = song::store::load(&song_dir).unwrap().unwrap();
    assert_eq!(s2.key, "C minor");
    assert_eq!(s2.section("a").unwrap().chords, "Cm | Ab | Eb | Bb");
    assert_eq!(s2.section("c").unwrap().chords, "F | Bb | C | F");
    call(&mut ctx, "set_key", json!({"key": "E minor"}));
    assert_eq!(strip(&before), strip(&std::fs::read_to_string(song_dir.join("song.json")).unwrap()), "the whole song there and back");

    // Plain refusals.
    for bad in [json!({"semitones": 0}), json!({"semitones": 1.5}), json!({"key": "H minor"}), json!({}), json!({"semitones": 2, "key": "E minor"})] {
        let o = sj::tools::call(&mut ctx, "set_key", &bad, None);
        assert!(o.is_error, "{bad} was taken: {}", o.text);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
