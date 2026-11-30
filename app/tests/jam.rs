//! The jam flow, start to end, with a stand-in guitarist and no sound card:
//! listen, play a phrase, press K, get an idea with a band, play a second
//! part over it, keep that too, then hear the whole song.

use analyze::key::{Key, Mode};
use analyze::sim::{Rng, Style, Timing, make_score, progressions, render};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::PathBuf;
use std::time::Duration;
use superjam_app::{App, Options, Tab};

type H = Harness<'static, Option<App>>;

const LEAD_IN: f64 = 1.0;
const BPM: f64 = 104.0;

fn shot(h: &mut H, name: &str) {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
    std::fs::create_dir_all(&d).unwrap();
    h.render().expect("render").save(d.join(format!("{name}.png"))).unwrap();
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("superjam-jamtest-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Four bars of strummed chords at 104 bpm, a little unsteady, as a file.
fn guitarist(dir: &PathBuf) -> PathBuf {
    let key = Key { tonic: 4, mode: Mode::Minor };
    let progs = progressions(key);
    let (_, prog) = &progs[3 % progs.len()];
    let mut rng = Rng::new(3);
    let score = make_score(Style::StrumEighths, key, prog, BPM, 4, &mut rng);
    let (mut audio, _) = render(&score, &Timing::human(3, 18.0), 48000, LEAD_IN);
    audio.extend(std::iter::repeat(0.0).take(48000 * 5 / 2));
    let path = dir.join("guitarist.wav");
    let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(&path, spec).unwrap();
    for s in &audio {
        w.write_sample(*s).unwrap();
    }
    w.finalize().unwrap();
    path
}

fn open(dir: &PathBuf, wav: &PathBuf) -> H {
    let (dir, wav) = (dir.clone(), wav.clone());
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 800.0)).with_pixels_per_point(2.0).with_theme(egui::Theme::Dark).wgpu().build_ui_state(
        move |ui, slot: &mut Option<App>| {
            if slot.is_none() {
                *slot = Some(App::new(ui.ctx(), Options { session: Some(dir.clone()), audio: false, input_wav: Some(wav.clone()), home: false }).unwrap());
            }
            slot.as_mut().unwrap().draw_step(ui, 1.0 / 30.0);
        },
        None,
    );
    wait(&mut h, "the loop to load", |a| a.st.view.is_some());
    h
}

fn app(h: &H) -> &App {
    h.state().as_ref().unwrap()
}

fn wait(h: &mut H, what: &str, done: impl Fn(&App) -> bool) {
    for _ in 0..2400 {
        h.step();
        if h.state().as_ref().map(&done).unwrap_or(false) {
            h.step();
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("gave up waiting for {what}; status: {}", app(h).st.status);
}

/// The stand-in plays its recording to the end, at the speed of the window's clock.
fn let_them_play(h: &mut H) {
    for _ in 0..4000 {
        h.step();
        if app(h).st.sim_done() {
            break;
        }
    }
    assert!(app(h).st.sim_done());
    // The last chord rings out, and the phrase finder catches up.
    for _ in 0..45 {
        h.step();
    }
    std::thread::sleep(Duration::from_millis(700));
    for _ in 0..3 {
        h.step();
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn envelope(path: &PathBuf) -> Vec<f32> {
    let mut r = hound::WavReader::open(path).unwrap();
    let x: Vec<f32> = r.samples::<f32>().map(|s| s.unwrap()).collect();
    x.chunks(480).map(|c| c.iter().map(|v| v.abs()).sum::<f32>() / c.len() as f32).collect()
}

fn likeness(a: &[f32], b: &[f32], shift: usize) -> f32 {
    let n = a.len().min(b.len());
    let (mut ab, mut aa, mut bb) = (0.0f32, 0.0f32, 0.0f32);
    for i in 0..n {
        let (x, y) = (a[i], b[(i + shift) % n]);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    ab / (aa.sqrt() * bb.sqrt()).max(1e-9)
}

#[test]
fn a_phrase_becomes_an_idea_and_a_second_part_goes_on_top() {
    let dir = tmp("flow");
    let wav = guitarist(&dir);
    let session = dir.join("session");
    let mut h = open(&session, &wav);
    shot(&mut h, "10-jam-empty");

    // Listen, and the guitarist plays.
    h.get_by_label("Listen").click();
    h.step();
    assert!(app(&h).st.listening(), "{}", app(&h).st.status);
    let_them_play(&mut h);
    wait(&mut h, "the phrase to be found on the tape", |a| !a.st.jam.phrases.is_empty());
    assert!(app(&h).st.input_level() >= 0.0);
    shot(&mut h, "11-jam-played");

    // K keeps it.
    h.key_press(egui::Key::K);
    h.step();
    wait(&mut h, "the idea", |a| !a.st.jam.keeping && a.st.view.as_ref().map(|v| v.ideas.len() == 1 && v.section.is_some()).unwrap_or(false));
    {
        let a = app(&h);
        let v = a.st.view.as_ref().unwrap();
        let idea = &v.ideas[0];
        println!("status: {}", a.st.status);
        println!("idea {}: {} bars at {:.1} bpm, chords {}, groove {:?}, bass {:?}", idea.idea.section, idea.bars, idea.tempo, idea.chords, idea.groove, idea.bass);
        assert!(a.st.status.starts_with("New idea A: kept"), "{}", a.st.status);
        assert_eq!(idea.bars, 4);
        assert!((idea.tempo / BPM - 1.0).abs() < 0.02, "tempo {}", idea.tempo);
        assert!(idea.groove.is_some(), "a drummer joins");
        assert!(idea.bass.is_some(), "a bass player joins");
        assert_eq!(v.section.as_deref(), Some("a"));
        assert!(!a.st.playing, "keeping does not start the music by itself");
        assert_eq!(a.st.jam.kept.len(), 1);
    }
    // Play: the loop is now the idea, and its drums and bass sound.
    h.get_by_label("Play").click();
    h.step();
    wait(&mut h, "sound", |a| a.st.level()[0] > 0.01);
    shot(&mut h, "12-jam-kept");

    // Another drummer.
    let (label, first) = {
        let v = app(&h).st.view.as_ref().unwrap();
        let g = &v.ideas[0].idea.band.grooves;
        assert!(g.len() >= 2, "more than one drummer is offered");
        // The chips say how each drummer plays ("rock, busy").
        (v.ideas[0].groove_words[1].0.clone(), v.ideas[0].groove.clone())
    };
    h.get_by_label(&label).click();
    h.step();
    wait(&mut h, "the other drummer", |a| a.st.view.as_ref().map(|v| v.ideas[0].groove != first).unwrap_or(false) && !a.st.busy());

    // A second part, played over the loop, starting on its first bar.
    h.state_mut().as_mut().unwrap().st.jam.lane = 1;
    let frames = app(&h).st.view.as_ref().unwrap().frames;
    let lead = (LEAD_IN * 48000.0) as usize;
    for _ in 0..4000 {
        h.step();
        let pos = app(&h).st.playhead();
        if pos + lead <= frames && pos + lead + 1600 > frames {
            break;
        }
    }
    h.state_mut().as_mut().unwrap().st.sim_restart();
    let_them_play(&mut h);
    wait(&mut h, "the second phrase", |a| a.st.jam.phrases.len() >= 2 || a.st.jam.phrases.last().map(|p| p.0 > a.st.jam.kept[0].1).unwrap_or(false));
    h.key_press(egui::Key::K);
    h.step();
    wait(&mut h, "the layer", |a| !a.st.jam.keeping && a.st.view.as_ref().map(|v| v.ideas.len() == 1 && v.ideas[0].takes.len() == 2).unwrap_or(false));
    {
        let a = app(&h);
        let v = a.st.view.as_ref().unwrap();
        println!("status: {}", a.st.status);
        assert!(a.st.status.starts_with("Added on top"), "{}", a.st.status);
        assert_eq!(v.ideas[0].bars, 4, "the idea keeps its length");
        let lanes: Vec<&str> = v.ideas[0].takes.iter().map(|t| t.0.as_str()).collect();
        assert_eq!(lanes, ["guitar", "lead"]);
        assert!((v.ideas[0].tempo / BPM - 1.0).abs() < 0.02);
        // The same playing over the same bars: the two takes line up bar for
        // bar, not a bar or two apart.
        let layer = &v.ideas[0].idea.layers[0];
        let (e1, e2) = (envelope(&session.join(&v.ideas[0].idea.take.file)), envelope(&session.join(&layer.file)));
        let bar = e1.len() / 4;
        let same = likeness(&e1, &e2, 0);
        let off: Vec<f32> = (1..4).map(|k| likeness(&e1, &e2, k * bar)).collect();
        println!("takes alike in place {same:.2}, a bar or more apart {off:?}");
        assert!(same > 0.6, "the second take does not sit where it was played ({same:.2})");
    }
    shot(&mut h, "13-jam-layered");

    // The song so far, and the whole of it playing.
    h.state_mut().as_mut().unwrap().show(Tab::Song);
    h.step();
    h.step();
    shot(&mut h, "14-song");
    // Stop looping the idea (its Loop button in Jam): the song plays on through.
    h.state_mut().as_mut().unwrap().show(Tab::Jam);
    h.step();
    h.get_by_label("Looping").click();
    h.step();
    wait(&mut h, "the whole song", |a| a.st.view.as_ref().map(|v| v.whole && v.section.is_none()).unwrap_or(false));
    if !app(&h).st.playing {
        h.get_by_label("Play").click();
        h.step();
    }
    h.state_mut().as_mut().unwrap().show(Tab::Song);
    let before = app(&h).st.playhead();
    for _ in 0..40 {
        h.step();
    }
    assert!(app(&h).st.playhead() != before, "the song moves");
    assert!(app(&h).st.level()[0] > 0.005, "the song sounds");
    shot(&mut h, "15-song-playing");
}
