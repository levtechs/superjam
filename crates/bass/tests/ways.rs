//! End-to-end checks of the three ways on a simulated guitar line (no listening, no files).

use bass::measure::{self, Target};
use bass::{live, read, shift, testline};

const SR: u32 = 48000;

fn line(name: &str) -> (Vec<f32>, Vec<testline::Truth>) {
    let ls = testline::lines();
    let (i, l) = ls.iter().enumerate().find(|(_, l)| l.name == name).expect("line");
    testline::render(l, SR, 100 + i as u64, 8.0)
}

fn targets(truth: &[testline::Truth]) -> Vec<Target> {
    truth.iter().filter(|t| !t.dead).map(|t| Target { start: t.start, dur: t.dur, midi: t.midi - 12 }).collect()
}

#[test]
fn reading_finds_the_notes() {
    let (x, truth) = line("walking-120");
    let tr = shift::track(&x, SR);
    let found = read::read(&x, SR, &tr);
    let t: Vec<_> = truth.iter().map(|t| (t.start, t.midi, t.dead, t.slid)).collect();
    let s = read::score(&found, &t, 0.05);
    assert!(s.f1 > 0.9, "f1 {}", s.f1);
    assert!(s.mean_start_err_ms < 10.0);
}

#[test]
fn dead_notes_are_read_as_dead() {
    let (x, truth) = line("dead-notes-100");
    let tr = shift::track(&x, SR);
    let found = read::read(&x, SR, &tr);
    let t: Vec<_> = truth.iter().map(|t| (t.start, t.midi, t.dead, t.slid)).collect();
    let s = read::score(&found, &t, 0.05);
    assert!(s.dead_found * 10 >= s.dead_truth * 8, "{}/{}", s.dead_found, s.dead_truth);
    assert_eq!(s.false_dead, 0);
}

#[test]
fn shifted_is_an_octave_down() {
    let (x, truth) = line("roots-quarters-90");
    let take = bass::from_take(&x, SR, &bass::Options { skip_replay: true, ..Default::default() }).unwrap();
    let y = bass::dsp::mono(&take.shifted);
    assert_eq!(y.len(), x.len());
    let p = measure::pitch_report(&y, SR, &targets(&truth));
    assert!(p.right > 0.9, "right {}", p.right);
}

#[test]
fn live_block_tracks_an_octave_down() {
    if std::process::Command::new("node").arg("--version").output().is_err() {
        eprintln!("node not found: skipping the Faust build");
        return;
    }
    let def = live::compile_block(live::DSP).unwrap();
    let (x, truth) = line("walking-120");
    let y = live::run(&def, &x, SR, 1.0, &[]).unwrap();
    let p = measure::pitch_report(&y, SR, &targets(&truth));
    assert!(p.right > 0.9, "right {}", p.right);
    assert!(p.octave_up < 0.03);
    // slider at 0 is the dry sound
    let d = live::run(&def, &x, SR, 0.0, &[]).unwrap();
    let err = x.iter().zip(&d).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(err < 1e-3, "dry error {err}");
}
