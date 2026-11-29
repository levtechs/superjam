//! Best-pass evaluation on the simulated guitarist.
//! usage: eval_bestpass [trials] [seed] [-v]
//!
//! Each trial: one riff (random style, key, progression, 2 bars, 80-140 bpm) played four times.
//! Three passes are good (random timing error 4-16 ms each, independent seeds); one pass is bad
//! in one of three ways (rotating): sloppy timing (35-50 ms random error plus 4% rushing), wrong
//! notes (35% of events a semitone off), or clipped (driven 12 dB into a hard clip).
//! Ground truth "cleanest" = the good pass with the smallest true timing residual.
//! The tempo handed to the ranker is the one detected on the first pass (as in the app).
use analyze::key::{Key, Mode};
use analyze::sim::{self, Rng, Style, Timing};
use capture::bestpass::{self, RankWeights};

fn fit_resid(beats: &[f64], t: &[f64]) -> f64 {
    let n = t.len() as f64;
    let mb = beats.iter().sum::<f64>() / n;
    let mt = t.iter().sum::<f64>() / n;
    let k = beats.iter().zip(t).map(|(b, x)| (b - mb) * (x - mt)).sum::<f64>() / beats.iter().map(|b| (b - mb).powi(2)).sum::<f64>().max(1e-12);
    let r: Vec<f64> = beats.iter().zip(t).map(|(b, x)| x - (mt + k * (b - mb))).collect();
    let m = r.iter().sum::<f64>() / n;
    (r.iter().map(|v| (v - m).powi(2)).sum::<f64>() / n).sqrt()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let trials: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(7);
    let verbose = args.iter().any(|a| a == "-v");
    let sr = 48000;
    let mut rng = Rng::new(seed);
    let kinds = ["sloppy", "wrong-notes", "clipped"];
    let mut bad_chosen = [0usize; 3];
    let mut per_kind = [0usize; 3];
    let mut cleanest_chosen = 0;
    let mut bad_last = 0;
    let mut near_cleanest = 0;
    let mut ms_total = 0.0;
    for t in 0..trials {
        let style = Style::ALL[t % Style::ALL.len()];
        let mode = if rng.uniform() < 0.5 { Mode::Major } else { Mode::Minor };
        let key = Key { tonic: rng.below(12) as u8, mode };
        let progs = sim::progressions(key);
        let (_, prog) = progs[rng.below(progs.len())].clone();
        let bpm = (rng.range(80.0, 140.0) * 2.0).round() / 2.0;
        let score = sim::make_score(style, key, &prog[..2.min(prog.len())], bpm, 2, &mut rng);
        let bad_at = rng.below(4);
        let kind = t % 3;
        per_kind[kind] += 1;
        let mut passes = vec![];
        let mut resid = vec![];
        for p in 0..4 {
            let mut timing = Timing { random_ms: rng.range(4.0, 16.0), bias_ms: 0.0, drift: 0.0, wrong_note_prob: 0.0, seed: seed * 1000 + (t * 10 + p) as u64 };
            if p == bad_at {
                match kind {
                    0 => {
                        timing.random_ms = rng.range(35.0, 50.0);
                        timing.drift = 0.04;
                    }
                    1 => timing.wrong_note_prob = 0.35,
                    _ => {}
                }
            }
            let (mut x, truth) = sim::render(&score, &timing, sr, 0.3);
            if p == bad_at && kind == 2 {
                let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                let g = 4.0 / peak.max(1e-6); // 12 dB over full scale
                for v in x.iter_mut() {
                    *v = (*v * g).clamp(-1.0, 1.0);
                }
            }
            resid.push(fit_resid(&truth.onset_beats, &truth.onsets));
            passes.push(x);
        }
        let t0 = std::time::Instant::now();
        let det_bpm = analyze::analyze(&passes[0], sr, &Default::default()).grid.map(|g| g.bpm).unwrap_or(bpm);
        let refs: Vec<&[f32]> = passes.iter().map(|v| v.as_slice()).collect();
        let mut w = RankWeights::default();
        if std::env::var("ONLY_STEADY").is_ok() {
            w = RankWeights { per_ms_unsteady: 1.0, disagreement: 0.0, disharmony: 0.0, per_odd_beat: 0.0, out_of_key: 0.0, per_clip_run_s: 0.0 };
        }
        let ranked = bestpass::rank(&refs, sr, det_bpm, &w);
        ms_total += t0.elapsed().as_secs_f64() * 1e3;
        if std::env::var("TRIAL").ok().and_then(|v| v.parse::<usize>().ok()) == Some(t) {
            for r in &ranked {
                println!("  pass {} pen {:.2} {:?} {:?}", r.index, r.penalty, r.features, r.notes);
            }
        }
        let chosen = ranked[0].index;
        let cleanest = (0..4).filter(|&i| i != bad_at).min_by(|&a, &b| resid[a].partial_cmp(&resid[b]).unwrap()).unwrap();
        if chosen == bad_at {
            bad_chosen[kind] += 1;
        }
        if chosen == cleanest {
            cleanest_chosen += 1;
        }
        if chosen != bad_at && resid[chosen] <= resid[cleanest] + 1e-3 {
            near_cleanest += 1;
        }
        if ranked.last().map(|r| r.index) == Some(bad_at) {
            bad_last += 1;
        }
        if verbose || chosen == bad_at || chosen != cleanest {
            println!(
                "trial {t:2} {style:?} {bpm} bpm (det {det_bpm:.1}) bad={bad_at}({}) cleanest={cleanest} chosen={chosen} order={:?} resid_ms={:?} pen={:?}",
                kinds[kind],
                ranked.iter().map(|r| r.index).collect::<Vec<_>>(),
                resid.iter().map(|r| (r * 1e4).round() / 10.0).collect::<Vec<_>>(),
                ranked.iter().map(|r| (r.penalty * 100.0).round() / 100.0).collect::<Vec<_>>()
            );
        }
    }
    println!("trials {trials}, seed {seed}");
    println!("| bad pass kind | trials | bad chosen |");
    println!("|---|---|---|");
    for k in 0..3 {
        println!("| {} | {} | {} |", kinds[k], per_kind[k], bad_chosen[k]);
    }
    println!(
        "cleanest chosen {cleanest_chosen}/{trials} ({:.0}%), bad ranked last {bad_last}/{trials}, rank time {:.0} ms per 4 passes",
        100.0 * cleanest_chosen as f64 / trials as f64,
        ms_total / trials as f64
    );
    println!("chosen within 1 ms (true timing residual) of the cleanest: {near_cleanest}/{trials} ({:.0}%)", 100.0 * near_cleanest as f64 / trials as f64);
}
