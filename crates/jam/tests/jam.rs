//! A simulated guitarist plays; the phrase has to come out as a clean loop
//! with the right tempo and chords, and a band has to be found for it.

use analyze::key::{Key, Mode};
use analyze::sim::{Rng, Style, Timing, make_score, progressions, render};
use jam::Options;

fn play(style: Style, bpm: f64, bars: usize, wobble_ms: f64, seed: u64) -> (Vec<f32>, analyze::sim::Truth) {
    let key = Key { tonic: 4, mode: Mode::Minor };
    let progs = progressions(key);
    let (_, prog) = &progs[seed as usize % progs.len()];
    let mut rng = Rng::new(seed);
    let score = make_score(style, key, prog, bpm, bars, &mut rng);
    let (mut audio, truth) = render(&score, &Timing::human(seed, wobble_ms), 48000, 1.5);
    audio.extend(std::iter::repeat(0.0).take(48000 * 2));
    (audio, truth)
}

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("sj-jam-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_played_phrase_becomes_a_section_with_a_band() {
    let (audio, truth) = play(Style::StrumEighths, 104.0, 4, 18.0, 3);
    let dir = tmp("section");
    let take = jam::keep(&audio, 48000, (0.0, audio.len() as f64 / 48000.0), &Options::default(), &dir).unwrap();
    println!("{}", take.says());
    println!("truth: {} bpm, chords per beat {:?}", truth.bpm, &truth.chord_per_beat);
    println!("swing {:.2}, density {:.2}, {} attacks, kept in {:.0} ms", take.swing, take.density, take.onsets.len(), take.took_ms);
    assert!((take.bpm / 104.0 - 1.0).abs() < 0.02, "tempo {}", take.bpm);
    assert_eq!(take.bars, 4);
    // The clip is exactly four bars long, to the sample.
    let r = hound::WavReader::open(dir.join(&take.file)).unwrap();
    let want = (4.0 * 4.0 * 60.0 / take.bpm * 48000.0).round() as u32;
    assert_eq!(r.duration(), want);
    assert!(dir.join(&take.played_file).exists());
    // The chords: four bars, and the first is the one that was played.
    let bars: Vec<&str> = take.chords.split('|').map(|b| b.trim()).collect();
    assert_eq!(bars.len(), 4, "{}", take.chords);
    assert!(truth.chord_per_beat[0].starts_with(bars[0].trim_end_matches('m').chars().next().unwrap()), "{} vs {}", bars[0], truth.chord_per_beat[0]);

    let band = jam::band_for(&take, Some("rock"), 4).unwrap();
    for g in &band.grooves {
        println!("groove {} ({}, {:.0} bpm): {}", g.id, g.style, g.bpm, g.why);
    }
    for b in &band.bass {
        println!("bass {} ({}): {}", b.name, b.label, b.why);
    }
    assert!(!band.grooves.is_empty());
    assert!(!band.bass.is_empty());
    assert!(band.grooves[0].style.contains("rock"), "asked for rock, got {}", band.grooves[0].style);

    let sec = jam::section("a", &take, "guitar", band.grooves.first(), band.bass.first().map(|b| b.name.as_str()), Some("rock")).unwrap();
    assert_eq!(sec.bars, 4);
    assert!(sec.drums.is_some() && sec.bass.is_some());
    let song = jam::into_song(None, sec, &take, "rock");
    song.check().unwrap();
    assert_eq!(song.order, vec!["a".to_string()]);
    println!("{}", serde_json::to_string_pretty(&song).unwrap());
}

#[test]
fn keeping_with_the_beat_known_uses_that_tempo() {
    let (audio, _) = play(Style::PowerRiff, 132.0, 2, 25.0, 5);
    let dir = tmp("known");
    let opts = Options { known_bpm: Some(132.0), ..Default::default() };
    let take = jam::keep(&audio, 48000, (0.0, audio.len() as f64 / 48000.0), &opts, &dir).unwrap();
    println!("{}", take.says());
    assert!((take.bpm - 132.0).abs() < 0.01, "tempo {}", take.bpm);
    assert_eq!(take.bars, 2);
}

#[test]
fn silence_is_refused_in_plain_words() {
    let dir = tmp("silence");
    let e = jam::keep(&vec![0.0; 48000 * 3], 48000, (0.0, 3.0), &Options::default(), &dir).unwrap_err();
    assert!(format!("{e}").contains("nothing was played"), "{e}");
}

#[test]
fn the_cleanest_of_several_passes_is_kept() {
    // The same two bars three times; the second time is played sloppily.
    let key = Key { tonic: 4, mode: Mode::Minor };
    let progs = progressions(key);
    let (_, prog) = &progs[1];
    let mut audio: Vec<f32> = vec![0.0; 48000];
    let bpm = 110.0;
    let pass_len = (2.0 * 4.0 * 60.0 / bpm * 48000.0f64).round() as usize;
    for (i, wobble) in [10.0, 55.0, 4.0].iter().enumerate() {
        let mut rng = Rng::new(9);
        let score = make_score(Style::StrumEighths, key, &prog[..2.min(prog.len())], bpm, 2, &mut rng);
        let (a, _) = render(&score, &Timing::human(20 + i as u64, *wobble), 48000, 0.0);
        let at = 48000 + i * pass_len;
        if audio.len() < at + a.len() {
            audio.resize(at + a.len(), 0.0);
        }
        for (j, v) in a.iter().enumerate() {
            audio[at + j] += v;
        }
    }
    audio.extend(std::iter::repeat(0.0).take(48000 * 2));
    let dir = tmp("passes");
    let take = jam::keep(&audio, 48000, (0.0, audio.len() as f64 / 48000.0), &Options::default(), &dir).unwrap();
    println!("{}", take.says());
    println!("pass {:?}, bars {}", take.pass, take.bars);
    let all = jam::keep(&audio, 48000, (0.0, audio.len() as f64 / 48000.0), &Options { best_pass: false, ..Default::default() }, &dir).unwrap();
    println!("without choosing: {}", all.says());
    assert_eq!(all.bars, 6);
    assert_eq!(take.bars, 2, "{}", take.says());
    let (n, of) = take.pass.expect("three passes were played");
    assert_eq!(of, 3);
    assert_ne!(n, 2, "the sloppy pass was chosen");
}

#[test]
fn a_second_take_goes_on_top_of_an_idea() {
    let (audio, _) = play(Style::StrumEighths, 104.0, 4, 12.0, 3);
    let dir = tmp("layer");
    let take = jam::keep(&audio, 48000, (0.0, audio.len() as f64 / 48000.0), &Options::default(), &dir).unwrap();
    let mut sec = jam::section("a", &take, "guitar", None, None, None).unwrap();
    let (riff, _) = play(Style::SingleLine, 104.0, 2, 12.0, 8);
    let opts = Options { known_bpm: Some(take.bpm), ..Default::default() };
    let top = jam::keep(&riff, 48000, (0.0, riff.len() as f64 / 48000.0), &opts, &dir).unwrap();
    jam::layer(&mut sec, &top, "lead").unwrap();
    assert_eq!(sec.takes.len(), 2);
    assert_eq!(sec.bars, 4);
    let song = jam::into_song(None, sec, &take, "rock");
    song.check().unwrap();
    assert_eq!(jam::next_idea_id(Some(&song)), "b");
    assert_eq!(jam::next_idea_id(None), "a");
}
