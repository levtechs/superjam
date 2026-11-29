//! Tighten evaluation on the simulated guitarist.
//! usage: eval_tighten [count] [seed] [strength]
use analyze::sim;
use analyze::{AnalyzeOptions, BeatGrid};
use capture::artefacts;
use capture::tighten::{self, GridMode, StretchMethod, TightenParams};

fn std(v: &[f64]) -> f64 {
    let n = v.len().max(1) as f64;
    let m = v.iter().sum::<f64>() / n;
    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt()
}
/// Residual spread of onset times against a straight line in beat position (independent of how
/// the grid labels beats; drift in the played tempo is included in the error, as it should be).
fn fit_resid(beats: &[f64], t: &[f64]) -> f64 {
    let n = t.len() as f64;
    if t.len() < 3 {
        return 0.0;
    }
    let mb = beats.iter().sum::<f64>() / n;
    let mt = t.iter().sum::<f64>() / n;
    let sbb: f64 = beats.iter().map(|b| (b - mb).powi(2)).sum();
    let sbt: f64 = beats.iter().zip(t).map(|(b, x)| (b - mb) * (x - mt)).sum();
    let k = sbt / sbb.max(1e-12);
    let r: Vec<f64> = beats.iter().zip(t).map(|(b, x)| x - (mt + k * (b - mb))).collect();
    std(&r)
}

#[derive(Default)]
struct Acc {
    n: usize,
    red_plan: Vec<f64>,
    red_audio: Vec<f64>,
    red_truth: Vec<f64>,
    clicks: usize,
    joins: usize,
    click_max: f32,
    dips: usize,
    dip_max: f32,
    pitch: Vec<f32>,
    pass: usize,
    ms: f64,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let count: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let strength: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(0.75);
    let verbose = args.iter().any(|a| a == "-v");
    let sr = 48000;
    let methods = [StretchMethod::Slice, StretchMethod::Wsola, StretchMethod::Hybrid];
    let mut acc: Vec<Vec<Acc>> = (0..2).map(|_| (0..3).map(|_| Acc::default()).collect()).collect();
    let mut wrong_tempo = 0;
    for (name, score, timing) in sim::dataset(seed, count) {
        let (x, truth) = sim::render(&score, &timing, sr, 0.5);
        let an = analyze::analyze(&x, sr, &AnalyzeOptions::default());
        // "known" grid: the straight line that best fits the true onsets in beat position (the
        // performance's own average tempo and phase, so drifting files are fair).
        let known = {
            let b = &truth.onset_beats;
            let t = &truth.onsets;
            let n = t.len() as f64;
            let mb = b.iter().sum::<f64>() / n;
            let mt = t.iter().sum::<f64>() / n;
            let k = b.iter().zip(t).map(|(x, y)| (x - mb) * (y - mt)).sum::<f64>() / b.iter().map(|x| (x - mb).powi(2)).sum::<f64>();
            let bar_one = mt - k * mb;
            BeatGrid::steady(60.0 / k, bar_one, truth.beats_per_bar, bar_one, truth.duration)
        };
        let det_ok = an.grid.as_ref().map(|g| (g.bpm / truth.played_bpm - 1.0).abs() < 0.02).unwrap_or(false);
        if !det_ok {
            wrong_tempo += 1;
        }
        let grids: [(&str, Option<BeatGrid>); 2] =
            [("known", Some(known.clone())), ("detected", if det_ok { an.grid.clone() } else { None })];
        for (gi, (gname, g)) in grids.iter().enumerate() {
            let Some(g) = g else { continue };
            for (mi, &m) in methods.iter().enumerate() {
                let p = TightenParams { strength, method: m, grid: GridMode::Steady, ..Default::default() };
                let t0 = std::time::Instant::now();
                let plan = tighten::plan(&an.onsets, g, sr, x.len(), &p);
                let r = tighten::render(&x, &plan);
                let ms = t0.elapsed().as_secs_f64() * 1e3;
                if std::env::var("MARKERS").map(|v| name.starts_with(&v)).unwrap_or(false) && m == StretchMethod::Wsola {
                    for k in &plan.markers {
                        let got = tighten::map_knots(&r.knots, sr, k.source);
                        println!("  marker src {:.4} target {:.4} slot {:.4} mapped {:.4} miss {:+.1} ms", k.source, k.target, k.slot_time, got, (got - k.target) * 1e3);
                    }
                }
                // plan: marker error before/after
                let before: Vec<f64> = plan.markers.iter().map(|k| k.source - k.slot_time).collect();
                let after_plan: Vec<f64> = plan.markers.iter().map(|k| k.target - k.slot_time).collect();
                // audio: detected onsets in the output near each marker target
                let out_ons = analyze::onset::onsets(&r.audio, sr);
                let mut b_a = vec![];
                let mut a_a = vec![];
                for k in &plan.markers {
                    if let Some(o) = out_ons.iter().find(|o| (o.time - k.target).abs() < 0.03) {
                        b_a.push(k.source - k.slot_time);
                        a_a.push(o.time - k.slot_time);
                    }
                }
                // truth: played onsets (sim ground truth) fitted to a straight line in beat
                // position, before and after mapping through the edit
                let ob: Vec<f64> = truth.onset_beats.clone();
                let b_t_v = fit_resid(&ob, &truth.onsets);
                let mapped: Vec<f64> = truth.onsets.iter().map(|&on| tighten::map_knots(&r.knots, sr, on)).collect();
                let a_t_v = fit_resid(&ob, &mapped);
                let b_t = vec![b_t_v];
                let a_t = vec![a_t_v];
                if let Ok(d) = std::env::var("DUMP") {
                    if name.starts_with(&d) {
                        let dir = std::env::var("DUMP_DIR").unwrap_or(".".into());
                        analyze::wav::write_mono(std::path::Path::new(&format!("{dir}/{name}-{gname}-{m:?}.wav")), &r.audio, sr).ok();
                        analyze::wav::write_mono(std::path::Path::new(&format!("{dir}/{name}-src.wav")), &x, sr).ok();
                    }
                }
                let rep = artefacts::measure(&x, &r.audio, sr, &r.joins, &r.knots, p.xfade_s, truth.single_line || score.style == "Arpeggio");
                let red = |b: &[f64], a: &[f64]| 1.0 - std(a) / std(b).max(1e-9);
                let red_t = 1.0 - a_t[0] / b_t[0].max(1e-9);
                let ac = &mut acc[gi][mi];
                ac.n += 1;
                ac.red_plan.push(red(&before, &after_plan));
                ac.red_audio.push(red(&b_a, &a_a));
                ac.red_truth.push(red_t);
                ac.clicks += rep.clicks;
                ac.joins += rep.joins;
                ac.click_max = ac.click_max.max(rep.click_excess_max_db);
                ac.dips += rep.dips_over_3db;
                ac.dip_max = ac.dip_max.max(rep.dip_max_db);
                if let Some(c) = rep.pitch_median_cents {
                    ac.pitch.push(c);
                }
                let ok = red(&b_a, &a_a) >= 0.6 && rep.clean();
                ac.pass += ok as usize;
                ac.ms += ms;
                if verbose {
                    println!(
                        "{name:55} {gname:8} {m:?}: spread {:.1}->{:.1} ms (audio), truth {:.1}->{:.1} ms, clicks {} (max {:.1} dB) dips {} (max {:.1}) pitch {:?} sub {:.2}",
                        std(&b_a) * 1e3, std(&a_a) * 1e3, b_t[0] * 1e3, a_t[0] * 1e3, rep.clicks, rep.click_excess_max_db, rep.dips_over_3db, rep.dip_max_db, rep.pitch_median_cents, plan.subdivision
                    );
                }
            }
        }
    }
    println!("files {count}, seed {seed}, strength {strength}; detected tempo wrong on {wrong_tempo} (those skipped in 'detected')");
    println!("| grid | method | n | spread reduction: markers | audio (re-detected) | truth (mapped) | min audio | joins | clicks >3 dB | worst click dB | dips >3 dB | worst dip dB | pitch median cents | files passing | ms/file |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for (gi, gname) in ["known", "detected"].iter().enumerate() {
        for (mi, m) in methods.iter().enumerate() {
            let a = &acc[gi][mi];
            if a.n == 0 {
                continue;
            }
            let med = |v: &Vec<f64>| {
                let mut s = v.clone();
                s.sort_by(|a, b| a.partial_cmp(b).unwrap());
                s[s.len() / 2]
            };
            let mean = |v: &Vec<f64>| v.iter().sum::<f64>() / v.len() as f64;
            let mn = a.red_audio.iter().cloned().fold(1.0, f64::min);
            let pm = if a.pitch.is_empty() { 0.0 } else { a.pitch.iter().sum::<f32>() / a.pitch.len() as f32 };
            println!(
                "| {gname} | {m:?} | {} | {:.0}% | {:.0}% (median {:.0}%) | {:.0}% | {:.0}% | {} | {} | {:.1} | {} | {:.1} | {:.1} (n={}) | {}/{} | {:.0} |",
                a.n, 100.0 * mean(&a.red_plan), 100.0 * mean(&a.red_audio), 100.0 * med(&a.red_audio), 100.0 * mean(&a.red_truth), 100.0 * mn,
                a.joins, a.clicks, a.click_max, a.dips, a.dip_max, pm, a.pitch.len(), a.pass, a.n, a.ms / a.n as f64
            );
        }
    }
}
