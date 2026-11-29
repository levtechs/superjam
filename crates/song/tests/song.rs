use song::model::{BassPart, DrumPart, NotePart, Section, Song, parse_notes};
use song::perform::{index, perform};
use song::render::{render_song, section_loops};

fn groove(words: &str) -> String {
    let (c, _) = band::follow::search_words(index().unwrap(), words, 5);
    c.into_iter().find(|c| index().unwrap().find(&c.id).map(|f| f.meter == (4, 4)).unwrap_or(false)).expect("a groove").id
}

pub fn test_song() -> Song {
    let g = groove("rock 120");
    let mut v = Section::new("verse");
    v.bars = 4;
    v.tempo = 120.0;
    v.chords = "E | C#m | A | B".into();
    v.drums = Some(DrumPart { groove: Some(g.clone()), ..dp() });
    v.bass = Some(BassPart::default());
    v.parts.insert("guitar".into(), NotePart { instrument: "guitar".into(), comp: Some("ballad".into()), notes: vec![], vel: 80, octave: 0, level_db: 0.0 });
    let mut c = Section::new("chorus");
    c.bars = 4;
    c.tempo = 132.0;
    c.chords = "A | E | B | C#m B".into();
    c.drums = Some(DrumPart { groove: Some(g), intensity: 0.8, ..dp() });
    c.bass = Some(BassPart::default());
    c.parts.insert("guitar".into(), NotePart { instrument: "guitar".into(), comp: Some("strum8".into()), notes: vec![], vel: 90, octave: 0, level_db: 0.0 });
    c.parts.insert("keys".into(), NotePart { instrument: "organ".into(), comp: Some("held".into()), notes: vec![], vel: 70, octave: 0, level_db: 0.0 });
    let lead = parse_notes("1.1 E5 1/4, 1.2 F#5 1/4, 1.3 G#5 1/2, 2.1 B5 1", &c).unwrap();
    c.parts.insert("lead".into(), NotePart { instrument: "lead".into(), comp: None, notes: lead, vel: 90, octave: 0, level_db: 0.0 });
    Song { title: "test".into(), key: "E".into(), seed: 5, sections: vec![v, c], order: vec!["verse".into(), "chorus".into(), "verse".into()], ..Default::default() }
}

fn dp() -> DrumPart {
    serde_json::from_str("{}").unwrap()
}

#[test]
fn same_seed_same_audio_and_no_clipping() {
    let s = test_song();
    let setup = render::mix::Setup::default();
    let a = render_song(&s, &setup).unwrap();
    let b = render_song(&s, &setup).unwrap();
    assert_eq!(a.audio.l, b.audio.l);
    assert_eq!(a.audio.r, b.audio.r);
    let peak = a.audio.l.iter().chain(&a.audio.r).fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak <= 1.0, "peak {peak}");
    assert!(peak > 0.05, "too quiet: {peak}");
    let mut s2 = s.clone();
    s2.seed = 6;
    let c = render_song(&s2, &setup).unwrap();
    assert_ne!(a.audio.l, c.audio.l);
    eprintln!("render took {:.2} s for {:.1} s of song", a.seconds_to_render, a.perf.total_s);
}

#[test]
fn borders_and_tempo_change() {
    let s = test_song();
    let p = perform(&s).unwrap();
    let v = 4.0 * 4.0 * 60.0 / 120.0;
    let c = 4.0 * 4.0 * 60.0 / 132.0;
    assert!((p.placed[1].start_s - v).abs() < 1e-9);
    assert!((p.placed[2].start_s - (v + c)).abs() < 1e-9);
    // Border sample: section start times 48 kHz frames land exactly.
    assert_eq!((p.placed[1].start_s * 48000.0).round() as usize, 384000);
    // Chorus beats are 60/132 s: its drum hits sit on that grid, not the verse's.
    let beat_c = 60.0 / 132.0;
    let mut off = Vec::new();
    for h in p.drums.iter().filter(|h| h.time_s > p.placed[1].start_s + 0.1 && h.time_s < p.placed[2].start_s - 2.5) {
        let b = (h.time_s - p.placed[1].start_s) / beat_c * 4.0;
        off.push((b - b.round()).abs() * beat_c / 4.0 * 1000.0);
    }
    let mean = off.iter().sum::<f64>() / off.len() as f64;
    assert!(mean < 25.0, "chorus hits are {mean:.1} ms off the 132 bpm grid on average");
}

#[test]
fn drums_are_human_not_on_the_grid() {
    let s = test_song();
    let p = perform(&s).unwrap();
    let mut offs = Vec::new();
    for (i, beat, key, _) in &p.drum_beats {
        if *i != 0 || *key == 55 {
            continue;
        }
        let b16 = beat * 4.0;
        offs.push((b16 - b16.round()) / 4.0 * 500.0); // ms at 120 bpm
    }
    let n = offs.len() as f64;
    let mean = offs.iter().sum::<f64>() / n;
    let sd = (offs.iter().map(|o| (o - mean).powi(2)).sum::<f64>() / n).sqrt();
    let on_grid = offs.iter().filter(|o| o.abs() < 0.5).count() as f64 / n;
    eprintln!("drum offsets: mean {mean:.1} ms, sd {sd:.1} ms, {:.0}% within 0.5 ms", on_grid * 100.0);
    assert!(sd > 2.0 && sd < 30.0, "sd {sd}");
    assert!(on_grid < 0.3, "too many hits on the grid: {on_grid}");
}

#[test]
fn bass_follows_the_chord_roots() {
    let s = test_song();
    let p = perform(&s).unwrap();
    let bass = &p.notes["bass"].1;
    // On every downbeat the bass plays the root (or the slash bass).
    let roots: [(usize, u8); 3] = [(0, 4), (1, 1), (2, 9)];
    for (bar, pc) in roots {
        let t = p.placed[0].start_s + bar as f64 * 2.0;
        let n = bass.iter().min_by(|a, b| (a.start_s - t).abs().partial_cmp(&(b.start_s - t).abs()).unwrap()).unwrap();
        assert!((n.start_s - t).abs() < 0.06, "no bass note near bar {bar}");
        assert_eq!(n.key % 12, pc, "bar {bar}: bass plays {} not the root", n.key);
    }
    // Chorus bar 4 changes chord in the middle (C#m to B): the second half is B.
    let st = p.placed[1].start_s + 3.0 * 4.0 * 60.0 / 132.0 + 2.0 * 60.0 / 132.0;
    let n = bass.iter().find(|n| n.start_s > st - 0.03).unwrap();
    assert_eq!(n.key % 12, 11);
}

#[test]
fn section_loop_has_the_section_length() {
    let s = test_song();
    let l = section_loops(&s, "chorus").unwrap();
    assert_eq!(l.frames, (16.0 * 60.0 / 132.0 * 48000.0f64).round() as usize);
    assert_eq!(l.tracks.len(), render::sources::SOURCES.len());
    let e: f32 = l.tracks[0].l.iter().map(|v| v * v).sum();
    assert!(e > 0.0);
}

#[test]
fn takes_land_on_their_bar_and_loop() {
    // A one-bar take (120 bpm, 4/4 = 2 s) with a click at its start, at 44.1 kHz,
    // placed looped from bar 3 of the second section for 2 bars.
    let dir = std::env::temp_dir().join(format!("sj-take-test-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("takes")).unwrap();
    let spec = hound::WavSpec { channels: 1, sample_rate: 44100, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(dir.join("takes/click.wav"), spec).unwrap();
    for i in 0..88200 {
        w.write_sample(if (200..240).contains(&i) { 20000i16 } else { 0 }).unwrap();
    }
    w.finalize().unwrap();
    let mut s = test_song();
    s.dir = Some(dir.clone());
    for sec in &mut s.sections {
        sec.parts.remove("lead");
    }
    let c = s.section_mut("chorus").unwrap();
    c.takes.push(song::Take { id: "k".into(), lane: "lead".into(), file: "takes/click.wav".into(), at_bar: 2.0, len_bars: Some(2.0), looped: true, ..Default::default() });
    let perf = perform(&s).unwrap();
    assert_eq!(perf.takes.len(), 1);
    let chorus = perf.placed.iter().find(|p| p.id == "chorus").unwrap();
    let bar_s = 4.0 * 60.0 / chorus.tempo;
    let st = song::render::stems(&s, &perf, 48000).unwrap();
    let lead = &st[render::sources::SOURCES.iter().position(|x| *x == "lead").unwrap()];
    let onsets: Vec<usize> = (1..lead.l.len()).filter(|&i| lead.l[i].abs() > 0.2 && lead.l[i - 1].abs() <= 0.2).collect();
    let file_s = 200.0 / 44100.0;
    let want: Vec<f64> = (0..2).map(|k| (chorus.start_s + 2.0 * bar_s + k as f64 * bar_s + file_s) * 48000.0).collect();
    // The take's lane is silent except for the clicks (no lead notes are written).
    assert_eq!(onsets.len(), 2, "onsets {onsets:?}, want {want:?}");
    for (o, w) in onsets.iter().zip(&want) {
        assert!((*o as f64 - w).abs() <= 3.0, "click at {o}, want {w:.0}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_take_on_the_voice_lane_sounds_only_there() {
    let dir = std::env::temp_dir().join(format!("sj-voice-take-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("takes")).unwrap();
    let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(dir.join("takes/sung.wav"), spec).unwrap();
    for i in 0..96000 {
        w.write_sample(((i as f32 * 220.0 * std::f32::consts::TAU / 48000.0).sin() * 8000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    let mut s = test_song();
    s.dir = Some(dir.clone());
    let c = s.section_mut("chorus").unwrap();
    c.takes.push(song::Take { id: "v".into(), lane: "voice".into(), file: "takes/sung.wav".into(), at_bar: 0.0, len_bars: Some(1.0), ..Default::default() });
    let perf = perform(&s).unwrap();
    let st = song::render::stems(&s, &perf, 48000).unwrap();
    assert_eq!(st.len(), render::sources::SOURCES.len());
    let at = |n: &str| render::sources::SOURCES.iter().position(|x| *x == n).unwrap();
    let e = |x: &kit::Stem| x.l.iter().map(|v| v * v).sum::<f32>();
    assert!(e(&st[at("voice")]) > 1000.0, "the voice stem is silent");
    s.section_mut("chorus").unwrap().takes.clear();
    let perf = perform(&s).unwrap();
    let st2 = song::render::stems(&s, &perf, 48000).unwrap();
    assert_eq!(e(&st2[at("voice")]), 0.0);
    assert_eq!(st[at("lead")].l, st2[at("lead")].l, "the take leaked into lead");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_half_written_part_does_not_break_the_song() {
    let mut song = test_song();
    let mut pre = song.sections[0].clone();
    pre.id = "pre".into();
    pre.chords = String::new();
    pre.bass = Some(serde_json::from_str("{}").unwrap());
    pre.parts.clear();
    song.sections.push(pre);
    song.order.insert(0, "pre".into());
    let perf = perform(&song).expect("the song still performs");
    assert!(perf.notes_for_agent.iter().any(|n| n.contains("'pre': bass is silent until the part has chords")), "{:?}", perf.notes_for_agent);
    assert!(perf.placed.iter().any(|p| p.id == "pre"));
    let r = render_song(&song, &render::mix::Setup::default()).expect("renders");
    assert!(r.audio.l.len() > 1000);
}
