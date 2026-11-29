//! Generates the simulated guitarist set (wav + truth json under the testdata folder) and measures
//! onsets, tempo (in-house and beat-this), key, chords and single-line notes against ground truth.
//!
//! cargo run --release -p analyze --example eval_sim -- [count] [seed]

use analyze::chords::parse_label;
use analyze::sim;
use analyze::*;
use std::path::PathBuf;
use std::time::Instant;

fn testdata() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap()).join("Library/Application Support/superjam/testdata")
}

fn tempo_ok(est: f64, truth: f64) -> bool {
    (est / truth - 1.0).abs() <= 0.02
}

#[derive(Default)]
struct Acc {
    n: usize,
    ok: usize,
    in_alts: usize,
    half_double: usize,
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let count: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let sr = 48000;
    let dir = testdata().join("sim");
    std::fs::create_dir_all(&dir)?;
    #[cfg(feature = "beat-this")]
    let mut bt = beatthis::BeatThisTracker::load_default().ok();
    #[cfg(not(feature = "beat-this"))]
    let mut bt: Option<Tracker> = None;
    println!("beat-this loaded: {}", bt.is_some());

    let set = sim::dataset(seed, count);
    let (mut op, mut or, mut of, mut oerr, mut on) = (0.0, 0.0, 0.0, 0.0, 0usize);
    let mut ih = Acc::default();
    let mut bth = Acc::default();
    let mut auto = Acc::default();
    let mut key_ok = 0usize;
    let mut key_rel = 0usize;
    let (mut ch_total, mut ch_exact, mut ch_root, mut ch_mm) = (0usize, 0usize, 0usize, 0usize);
    let (mut ch_total_bt, mut ch_exact_bt) = (0usize, 0usize);
    let (mut bar1_ok, mut bar1_n) = (0usize, 0usize);
    let (mut nt_p, mut nt_r, mut nt_n) = (0.0, 0.0, 0usize);
    let (mut sl_ok, mut sl_n) = (0usize, 0usize);
    let mut t_ih = 0.0;
    let mut t_bt = 0.0;
    let mut by_style: std::collections::BTreeMap<String, (usize, usize, usize)> = Default::default();
    let mut rows = vec![];
    for (name, score, timing) in &set {
        let (x, truth) = sim::render(score, timing, sr, 0.5);
        analyze::wav::write_mono(&dir.join(format!("{name}.wav")), &x, sr)?;
        std::fs::write(dir.join(format!("{name}.json")), serde_json::to_string_pretty(&truth)?)?;

        let t0 = Instant::now();
        let opts = AnalyzeOptions { method: BeatMethod::InHouse, ..Default::default() };
        let a = analyze(&x, sr, &opts);
        t_ih += t0.elapsed().as_secs_f64();
        let det: Vec<f64> = a.onsets.iter().map(|o| o.time).collect();
        let (p, r, f, e) = onset::evaluate(&det, &truth.onsets, 0.05);
        op += p;
        or += r;
        of += f;
        oerr += e;
        on += 1;

        let tb = truth.played_bpm;
        let score_tempo = |acc: &mut Acc, g: &Option<BeatGrid>| -> (f64, bool) {
            acc.n += 1;
            let Some(g) = g else { return (0.0, false) };
            let ok = tempo_ok(g.bpm, tb);
            if ok {
                acc.ok += 1;
            }
            if g.candidates.iter().take(3).any(|c| tempo_ok(c.bpm, tb)) {
                acc.in_alts += 1;
            }
            if tempo_ok(g.bpm * 2.0, tb) || tempo_ok(g.bpm / 2.0, tb) {
                acc.half_double += 1;
            }
            (g.bpm, ok)
        };
        let (b_ih, ok_ih) = score_tempo(&mut ih, &a.grid);
        let st = by_style.entry(truth.style.clone()).or_default();
        st.0 += 1;
        if ok_ih {
            st.1 += 1;
        }

        // beat-this
        let mut b_bt = 0.0;
        if bt.is_some() {
            let t1 = Instant::now();
            let opts_bt = AnalyzeOptions { method: BeatMethod::BeatThis, ..Default::default() };
            let a2 = analyze_full(&x, sr, &opts_bt, bt.as_mut());
            t_bt += t1.elapsed().as_secs_f64();
            let (b, ok) = score_tempo(&mut bth, &a2.grid);
            b_bt = b;
            if ok {
                st.2 += 1;
            }
            if !truth.single_line {
                if let Some(g) = &a2.grid {
                    for (i, lab) in truth.chord_per_beat.iter().enumerate() {
                        let t = truth.beat_times[i] + 0.5 * (truth.beat_times[i + 1] - truth.beat_times[i]);
                        let d = a2.chords.iter().find(|c| c.start <= t && t < c.end);
                        ch_total_bt += 1;
                        if d.map(|d| &d.label == lab).unwrap_or(false) {
                            ch_exact_bt += 1;
                        }
                    }
                    let _ = g;
                }
            }
        }

        if bt.is_some() {
            let opts_a = AnalyzeOptions { method: BeatMethod::Auto, ..Default::default() };
            let a3 = analyze_full(&x, sr, &opts_a, bt.as_mut());
            score_tempo(&mut auto, &a3.grid);
        }
        // key
        let kd = a.key.key;
        if kd == truth.key {
            key_ok += 1;
        } else if kd == truth.key.relative() {
            key_rel += 1;
        }
        // bar one (only meaningful when tempo is right)
        if let (Some(g), true) = (&a.grid, ok_ih) {
            bar1_n += 1;
            let d = (g.bar_one() - truth.bar_one) / g.bar_seconds();
            if (d - d.round()).abs() * g.bar_seconds() < 0.1 {
                bar1_ok += 1;
            }
        }
        // chords per beat (in-house grid)
        if !truth.single_line {
            for (i, lab) in truth.chord_per_beat.iter().enumerate() {
                let t = truth.beat_times[i] + 0.5 * (truth.beat_times[i + 1] - truth.beat_times[i]);
                let d = a.chords.iter().find(|c| c.start <= t && t < c.end);
                ch_total += 1;
                let truth_c = parse_label(lab);
                if let (Some(d), Some((tr, tq))) = (d, truth_c) {
                    if &d.label == lab {
                        ch_exact += 1;
                    }
                    if let Some((r, q)) = d.chord {
                        if r == tr {
                            ch_root += 1;
                            let minor = |q: chords::Quality| matches!(q, chords::Quality::Minor | chords::Quality::Minor7);
                            if minor(q) == minor(tq) {
                                ch_mm += 1;
                            }
                        }
                    }
                }
            }
        }
        // single-line detection and notes
        sl_n += 1;
        if a.single_line == truth.single_line {
            sl_ok += 1;
        }
        if truth.single_line {
            let notes = notes::notes(&x, sr, &a.onsets);
            let mut used = vec![false; notes.len()];
            let mut hit = 0;
            for tn in &truth.notes {
                if let Some(i) = (0..notes.len()).find(|&i| !used[i] && (notes[i].start - tn.start).abs() < 0.05 && notes[i].midi == tn.midi) {
                    used[i] = true;
                    hit += 1;
                }
            }
            nt_p += if notes.is_empty() { 0.0 } else { hit as f64 / notes.len() as f64 };
            nt_r += hit as f64 / truth.notes.len().max(1) as f64;
            nt_n += 1;
        }
        rows.push(format!(
            "{name:55} true {tb:6.1} ih {b_ih:6.1}{} bt {b_bt:6.1}{} key {} / {} onsF {f:.2}",
            if ok_ih { " " } else { "x" },
            if tempo_ok(b_bt, tb) { " " } else { "x" },
            truth.key.name(),
            kd.name()
        ));
    }
    for r in &rows {
        println!("{r}");
    }
    let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
    println!("\n== simulated set: {count} files (seed {seed})");
    println!("onsets (50 ms): precision {:.3} recall {:.3} F {:.3} mean signed error {:+.1} ms", op / on as f64, or / on as f64, of / on as f64, 1000.0 * oerr / on as f64);
    for (lab, acc) in [("in-house", &ih), ("beat-this", &bth), ("auto", &auto)] {
        if acc.n == 0 {
            continue;
        }
        println!(
            "tempo {lab}: within 2% {:.1}% ({}/{}), right tempo in top-3 {:.1}%, half/double errors {}, within 2% or half/double {:.1}%",
            pct(acc.ok, acc.n), acc.ok, acc.n, pct(acc.in_alts, acc.n), acc.half_double, pct(acc.ok + acc.half_double, acc.n)
        );
    }
    println!("tempo by style (n, in-house ok, beat-this ok):");
    for (s, v) in &by_style {
        println!("  {s:14} {:3} {:3} {:3}", v.0, v.1, v.2);
    }
    println!("bar one correct (when tempo right): {:.1}% ({bar1_ok}/{bar1_n})", pct(bar1_ok, bar1_n));
    println!("key exact {:.1}% ({key_ok}/{count}), relative major/minor {:.1}%", pct(key_ok, count), pct(key_rel, count));
    println!(
        "chords per beat (in-house grid): exact {:.1}%, root {:.1}%, root+maj/min {:.1}% of {ch_total}",
        pct(ch_exact, ch_total), pct(ch_root, ch_total), pct(ch_mm, ch_total)
    );
    if ch_total_bt > 0 {
        println!("chords per beat (beat-this grid): exact {:.1}% of {ch_total_bt}", pct(ch_exact_bt, ch_total_bt));
    }
    println!("single-line detection {:.1}%", pct(sl_ok, sl_n));
    if nt_n > 0 {
        println!("single-line notes (onset 50 ms + exact pitch): precision {:.3} recall {:.3} over {nt_n} files", nt_p / nt_n as f64, nt_r / nt_n as f64);
    }
    println!("time: in-house analyse {:.3} s/file, beat-this analyse {:.3} s/file", t_ih / count as f64, t_bt / count.max(1) as f64);
    Ok(())
}
