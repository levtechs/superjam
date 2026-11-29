//! Scenario (plan section 13, Test B): "play a riff four times with one bad pass, keep the best,
//! tighten it, make it loop" — headless, fed from a file through the tape with an offline clock.
//! Run with `cargo test -p capture --release --test scenario -- --nocapture` to see the numbers.

use analyze::key::{Key, Mode};
use analyze::sim::{self, Rng, Style, Timing};
use capture::bestpass::{RankWeights, fit_line};
use capture::clock::OfflineClock;
use capture::{KeepOptions, PhraseParams, PhraseTakes, keep, phrases, tape};

const SR: u32 = 48000;

fn tracker() -> Option<analyze::Tracker> {
    #[cfg(feature = "beat-this")]
    {
        analyze::beatthis::BeatThisTracker::load_default().ok()
    }
    #[cfg(not(feature = "beat-this"))]
    {
        None
    }
}

/// Residual (ms) of onsets against their own straight eighth-note grid.
fn spread_ms(x: &[f32], from: f64, to: f64, bpm: f64) -> (f64, usize) {
    let t: Vec<f64> = analyze::onset::onsets(x, SR).into_iter().map(|o| o.time).filter(|&t| t >= from && t <= to).collect();
    let (_, _, _, r) = fit_line(&t, 30.0 / bpm);
    (r * 1e3, t.len())
}

/// Residual std (s) of times against a straight line in beats.
fn line_resid(beats: &[f64], t: &[f64]) -> f64 {
    let n = t.len() as f64;
    let mb = beats.iter().sum::<f64>() / n;
    let mt = t.iter().sum::<f64>() / n;
    let k = beats.iter().zip(t).map(|(b, x)| (b - mb) * (x - mt)).sum::<f64>() / beats.iter().map(|b| (b - mb).powi(2)).sum::<f64>();
    (beats.iter().zip(t).map(|(b, x)| (x - (mt + k * (b - mb))).powi(2)).sum::<f64>() / n).sqrt()
}

#[test]
fn riff_four_times_one_bad_keep_tighten_loop() {
    let bpm = 112.0;
    let key = Key { tonic: 4, mode: Mode::Minor };
    let prog = sim::progressions(key)[0].1.clone();
    let mut rng = Rng::new(42);
    let score = sim::make_score(Style::PowerRiff, key, &prog[..2], bpm, 2, &mut rng);
    let bad = 2usize;
    // the "file": four passes separated by two seconds of silence
    let mut file: Vec<f32> = vec![0.0; SR as usize];
    let mut pass_truth = vec![];
    for p in 0..4 {
        let timing = if p == bad {
            Timing { random_ms: 40.0, bias_ms: 0.0, drift: 0.04, wrong_note_prob: 0.0, seed: 100 + p as u64 }
        } else {
            Timing { random_ms: 12.0, bias_ms: 0.0, drift: 0.0, wrong_note_prob: 0.0, seed: 100 + p as u64 }
        };
        let (x, truth) = sim::render(&score, &timing, SR, 0.0);
        pass_truth.push((file.len() as f64 / SR as f64, truth));
        file.extend_from_slice(&x);
        file.extend(std::iter::repeat(0.0).take(2 * SR as usize));
    }

    // audio thread: 256-sample blocks into the tape, transport running from song sample 0
    let (mut w, tape) = tape(SR, 120.0, 256);
    let mut clock = OfflineClock::new(SR, 256, 0);
    clock.feed(&mut w, &file);
    assert_eq!(tape.written() as usize, file.len());
    // analysis thread
    let (base, snap) = tape.read_last(file.len() as f64 / SR as f64);
    assert_eq!(snap.len(), file.len());
    assert_eq!(tape.transport_at(base), Some(0));
    let ph = phrases(&snap, SR, &PhraseParams::default());
    eprintln!("phrases: {}", ph.iter().map(|p| format!("{:.2}-{:.2}", p.start, p.end)).collect::<Vec<_>>().join(", "));
    assert_eq!(ph.len(), 4, "four passes must give four phrases");
    for (p, (start, truth)) in ph.iter().zip(&pass_truth) {
        let want = start + truth.onsets[0];
        assert!((p.first_onset - want).abs() < 0.03, "phrase start {} vs {}", p.first_onset, want);
    }

    // retakes: all four passes of one phrase, ranked, best marked, others kept
    let mut tr = tracker();
    let mut takes = PhraseTakes::new("riff", SR);
    for p in &ph {
        let a = ((p.start - 0.05).max(0.0) * SR as f64) as usize;
        let b = (p.end * SR as f64) as usize;
        takes.add_pass(base + a as u64, snap[a..b].to_vec(), tape.transport_at(base + a as u64));
    }
    let first = takes.passes[0].audio.clone();
    let est = analyze::analyze_full(&first, SR, &Default::default(), tr.as_mut());
    let det_bpm = est.grid.as_ref().map(|g| g.bpm).unwrap_or(bpm);
    let ranked = takes.rank(det_bpm, &RankWeights::default());
    let order: Vec<usize> = ranked.iter().map(|r| r.index).collect();
    eprintln!("rank order {order:?}, notes {:?}", ranked.iter().map(|r| r.notes.clone()).collect::<Vec<_>>());
    let best = takes.best_pass().unwrap();
    let best_idx = takes.passes.iter().position(|p| p.id == best.id).unwrap();
    assert_ne!(best_idx, bad, "the bad pass must not be chosen");
    assert_eq!(*order.last().unwrap(), bad, "the bad pass should rank last");
    assert_eq!(takes.passes.len(), 4, "earlier passes are kept");

    // Keep: rough range around the best pass (the player drags loosely)
    let p = ph[best_idx];
    let rough = (p.start - 0.4, p.end - 0.3);
    let t0 = std::time::Instant::now();
    let mut kept = keep(&snap, SR, rough, &ph, &KeepOptions::default(), tr.as_mut()).unwrap();
    let mut keep_ms = t0.elapsed().as_secs_f64() * 1e3;
    let g = kept.analysis.grid.clone().expect("tempo");
    let tempo_err = (g.bpm / bpm - 1.0).abs();
    let cands: Vec<String> = g.candidates.iter().map(|c| format!("{:.1} ({:.2})", c.bpm, c.score)).collect();
    eprintln!("tempo {:.2} (truth {bpm}), err {:.2}%, method {}, ranked {}", g.bpm, tempo_err * 100.0, g.method, cands.join(", "));
    if tempo_err >= 0.02 {
        // Detected tempo is wrong. The app shows the ranked alternatives; the right one must be
        // among them, and the player picks it (simulated here), then Keep runs again.
        let alt = g.candidates.iter().find(|c| (c.bpm / bpm - 1.0).abs() < 0.02).map(|c| c.bpm);
        eprintln!("SCENARIO NOTE: top tempo wrong; right tempo among alternatives: {}", alt.is_some());
        let alt = alt.expect("right tempo among the ranked alternatives");
        let mut o = KeepOptions::default();
        o.analyze.known_bpm = Some(alt);
        let t0 = std::time::Instant::now();
        kept = keep(&snap, SR, rough, &ph, &o, tr.as_mut()).unwrap();
        keep_ms = t0.elapsed().as_secs_f64() * 1e3;
    }
    let g = kept.analysis.grid.as_ref().expect("tempo");
    assert!((g.bpm / bpm - 1.0).abs() < 0.02, "tempo within 2% after choosing");
    assert_eq!(kept.selection.bars, Some(2), "snapped to two bars");

    // tighten: timing spread must shrink >= 60%
    let r = kept.rendered.as_ref().unwrap();
    let ps = p.first_onset - kept.offset;
    let pe = p.last_onset - kept.offset + 0.01;
    let (before, n0) = spread_ms(&kept.audio, ps - 0.02, pe, bpm);
    let plan = kept.plan.as_ref().unwrap();
    let (after, n1) = spread_ms(&r.audio, plan.map_time(ps) - 0.02, plan.map_time(pe), bpm);
    eprintln!("re-detected onsets: spread {before:.1} ms ({n0}) -> {after:.1} ms ({n1}): {:.0}% reduction (information)", (1.0 - after / before) * 100.0);
    // pass mark on the ground truth: true attack times mapped through the render
    let (start, truth) = &pass_truth[best_idx];
    let src: Vec<f64> = truth.onsets.iter().map(|t| start + t - kept.offset).collect();
    let out: Vec<f64> = src.iter().map(|&t| capture::tighten::map_knots(&r.knots, SR, t)).collect();
    let (tb, ta) = (line_resid(&truth.onset_beats, &src), line_resid(&truth.onset_beats, &out));
    let reduction = 1.0 - ta / tb;
    eprintln!("true timing spread {:.1} ms -> {:.1} ms: {:.0}% reduction", tb * 1e3, ta * 1e3, reduction * 100.0);
    assert!(reduction >= 0.6, "spread reduction {reduction}");
    let art = capture::artefacts::measure(&kept.audio, &r.audio, SR, &r.joins, &r.knots, 0.0, true);
    eprintln!(
        "artefacts: joins {}, clicks {}, worst click {:.1} dB, dips>3dB {}, worst dip {:.1} dB, pitch {:?} cents",
        art.joins, art.clicks, art.click_excess_max_db, art.dips_over_3db, art.dip_max_db, art.pitch_median_cents
    );
    assert_eq!(art.clicks, 0);
    assert_eq!(art.dips_over_3db, 0);

    // loop: exact bar length, clean seam
    let lc = kept.loop_clip.as_ref().unwrap();
    let want = (2.0 * 4.0 * g.period * SR as f64).round() as usize;
    assert_eq!(lc.length, want);
    assert_eq!(lc.audio.len(), lc.length);
    let bar_t = g.time_of(kept.selection.bar_start.unwrap() as f64 * 4.0);
    let seam = capture::artefacts::seam_click_excess(&lc.audio, SR, &r.audio, (bar_t * SR as f64) as usize);
    eprintln!("loop {} samples ({:.3} s), tail {:.2} s, seam click excess {seam:.1} dB", lc.length, lc.length as f64 / SR as f64, lc.tail_s);
    assert!(seam <= 3.0);
    eprintln!("keep {:?}, wall {keep_ms:.0} ms", kept.timings);
    assert!(keep_ms < 1000.0);
}

/// Keep -> loop-ready for an 8-second phrase must take under one second.
#[test]
fn keep_8s_phrase_under_one_second() {
    let bpm = 120.0;
    let key = Key { tonic: 9, mode: Mode::Minor };
    let prog = sim::progressions(key)[0].1.clone();
    let mut rng = Rng::new(5);
    let score = sim::make_score(Style::StrumEighths, key, &prog, bpm, 4, &mut rng);
    let (mut x, _) = sim::render(&score, &Timing { random_ms: 12.0, bias_ms: 0.0, drift: 0.0, wrong_note_prob: 0.0, seed: 9 }, SR, 1.0);
    x.extend(std::iter::repeat(0.0).take(SR as usize));
    let ph = phrases(&x, SR, &PhraseParams::default());
    assert!(!ph.is_empty());
    let mut tr = tracker();
    let mut best = f64::INFINITY;
    let mut last = None;
    for _ in 0..3 {
        let t0 = std::time::Instant::now();
        let k = keep(&x, SR, (0.8, ph[ph.len() - 1].end), &ph, &KeepOptions::default(), tr.as_mut()).unwrap();
        best = best.min(t0.elapsed().as_secs_f64() * 1e3);
        last = Some(k);
    }
    let k = last.unwrap();
    eprintln!(
        "8 s phrase ({:.2} s kept): best of 3 {best:.0} ms, timings {:?}, tracker {}",
        k.audio.len() as f64 / SR as f64,
        k.timings,
        tr.is_some()
    );
    assert!(k.loop_clip.is_some());
    assert!(best < 1000.0);
}
