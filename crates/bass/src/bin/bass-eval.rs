//! Measures the three ways against the sampled bass and writes listening examples.
//!
//! `bass-eval [lines|owner|all] [--listen]`. Results go to stdout and to
//! `~/Library/Application Support/superjam/testdata/bass-from-guitar/results.json`.

use anyhow::Result;
use bass::dsp::{mono, stereo};
use bass::measure::{self, Target};
use bass::{live, read, replay, shift, testline};
use serde_json::json;
use std::path::PathBuf;

const RATE: u32 = 48000;

fn out_dir() -> PathBuf {
    render::sources::data_dir().join("testdata/bass-from-guitar")
}

fn write_matched(path: &PathBuf, x: &[f32], lufs: f32) -> Result<()> {
    let st = stereo(x.to_vec());
    let l = render::measure::lufs(&st, RATE);
    let g = if l.is_finite() { 10f32.powf((lufs - l) / 20.0) } else { 1.0 };
    let mut y: Vec<f32> = x.iter().map(|v| v * g).collect();
    let pk = bass::dsp::peak(&y);
    if pk > 0.98 {
        for v in y.iter_mut() {
            *v *= 0.98 / pk;
        }
    }
    render::sources::write_wav(path, &stereo(y), RATE)
}

struct Ways {
    dry: Vec<f32>,
    live: Vec<f32>,
    old: Vec<f32>,
    shifted: Vec<f32>,
    replayed: Vec<f32>,
    reference: Vec<f32>,
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let what = args.first().map(String::as_str).unwrap_or("all");
    let listen = args.iter().any(|a| a == "--listen");
    let dsp_path = std::env::var("BASS_DSP").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/recipes/bass-octave.dsp").into());
    let block = live::compile_block(&std::fs::read_to_string(&dsp_path)?)?;
    if what == "probe" {
        // raw block output plus the dry line and its truth, for offline diagnosis
        let dir = std::path::PathBuf::from(std::env::var("BASS_PROBE_DIR")?);
        std::fs::create_dir_all(&dir)?;
        let ins = inst::load("bass")?;
        for (li, line) in testline::lines().iter().enumerate() {
            let (dry, truth) = testline::render(line, RATE, 100 + li as u64, 8.0);
            let wl = live::run(&block, &dry, RATE, 1.0, &[])?;
            if std::env::var("BASS_PROBE_REF").is_ok() {
                let wr = reference(ins.as_ref(), &truth, dry.len() as f64 / RATE as f64);
                analyze::wav::write_mono(&dir.join(format!("{}-ref.wav", line.name)), &wr, RATE)?;
            }
            analyze::wav::write_mono(&dir.join(format!("{}-dry.wav", line.name)), &dry, RATE)?;
            analyze::wav::write_mono(&dir.join(format!("{}-out.wav", line.name)), &wl, RATE)?;
            std::fs::write(dir.join(format!("{}-truth.json", line.name)), serde_json::to_string(&truth)?)?;
        }
        return Ok(());
    }
    if what == "live" {
        return live_only(&block);
    }
    let old_code = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../sj/recipes/octave-bass.dsp"))?;
    let old_block = {
        let dir = std::env::temp_dir().join(format!("superjam-bass-old-{}", std::process::id()));
        let c = pedal::compile(&old_code, "octave_bass", &dir).map_err(|e| anyhow::anyhow!("{}", e.message))?;
        let m: pedal::Manifest = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../sj/recipes/octave-bass.json"))?)?;
        pedal::BlockDef::from_parts(m, &c)?
    };
    let ins = inst::load("bass")?;
    eprintln!("instrument: {} range {:?}", ins.name(), ins.range());
    if what == "readdbg" {
        return read_debug();
    }
    if what == "tone" {
        return tone_report(&block, ins.as_ref());
    }
    std::fs::create_dir_all(out_dir().join("listen"))?;
    let mut results = vec![];
    if what == "lines" || what == "all" {
        for (li, line) in testline::lines().iter().enumerate() {
            let (dry, truth) = testline::render(line, RATE, 100 + li as u64, 8.0);
            let targets: Vec<Target> = truth.iter().filter(|t| !t.dead).map(|t| Target { start: t.start, dur: t.dur, midi: t.midi - 12 }).collect();
            // note reading
            let tr = shift::track(&dry, RATE);
            let found = read::read(&dry, RATE, &tr);
            let tt: Vec<(f64, u8, bool, bool)> = truth.iter().map(|t| (t.start, t.midi, t.dead, t.slid)).collect();
            let sc = read::score(&found, &tt, 0.05);
            // ways
            let wl = live::run(&block, &dry, RATE, 1.0, &[])?;
            let wo = live::run(&old_block, &dry, RATE, 1.0, &[])?;
            let take = bass::from_take(&dry, RATE, &bass::Options::default())?;
            let ws = mono(&take.shifted);
            let wr = mono(&take.replayed);
            let ref_notes: Vec<inst::Note> = truth
                .iter()
                .map(|t| inst::Note {
                    start_s: t.start,
                    dur_s: if t.dead { 0.035 } else { t.dur },
                    key: replay::bass_key(t.midi, ins.range()),
                    vel: ((if t.dead { 0.7 } else { 1.0 }) * (40.0 + 80.0 * t.vel)) as u8,
                })
                .collect();
            // the reference plays slides as new notes (the instrument has no glide)
            let wref = mono(&ins.render(&ref_notes, RATE, dry.len() as f64 / RATE as f64, 3));
            let ways = Ways { dry, live: wl, old: wo, shifted: ws, replayed: wr, reference: wref };
            let r = evaluate(&line.name, &ways, &targets, &truth, &sc);
            summary(&r);
            results.push(r);
            if listen && ["walking-120", "slides-80", "dead-notes-100", "sixteenths-110"].contains(&line.name.as_str()) {
                write_listen(&line.name, &ways)?;
                if line.name == "walking-120" {
                    let t0 = truth.iter().map(|t| t.start).fold(f64::INFINITY, f64::min);
                    if let Err(e) = write_with_drums(&line.name, &ways, line.bpm, t0) {
                        eprintln!("drums skipped: {e:#}");
                    }
                }
            }
        }
    }
    if what == "owner" || what == "all" {
        for (name, path, from, to) in owner_takes() {
            let (x, sr) = analyze::wav::read_mono(&path)?;
            let x = if sr == RATE { x } else { resample(&x, sr, RATE) };
            let a = (from * RATE as f64) as usize;
            let b = ((to * RATE as f64) as usize).min(x.len());
            let mut dry = x[a.min(b)..b].to_vec();
            if let Ok(g) = std::env::var("BASS_GAIN") {
                let g: f32 = g.parse().unwrap_or(1.0);
                dry.iter_mut().for_each(|v| *v *= g);
            }
            let tr = shift::track(&dry, RATE);
            let found = read::read(&dry, RATE, &tr);
            let targets: Vec<Target> = found.iter().filter(|n| !n.dead).map(|n| Target { start: n.start_s, dur: n.dur_s, midi: n.midi - 12 }).collect();
            let wl = live::run(&block, &dry, RATE, 1.0, &[])?;
            let wo = live::run(&old_block, &dry, RATE, 1.0, &[])?;
            let take = bass::from_take(&dry, RATE, &bass::Options::default())?;
            let ws = mono(&take.shifted);
            let wr = mono(&take.replayed);
            let dead = found.iter().filter(|n| n.dead).count();
            let slid = found.iter().filter(|n| n.slid).count();
            let r = json!({
                "take": name, "seconds": dry.len() as f64 / RATE as f64, "notes": found.len(), "dead": dead, "slid": slid,
                "notes_list": found.iter().take(40).map(|n| (format!("{:.3}", n.start_s), n.midi, n.vel)).collect::<Vec<_>>(),
                "live": measure::pitch_report(&wl, RATE, &targets),
                "old": measure::pitch_report(&wo, RATE, &targets),
                "shifted": measure::pitch_report(&ws, RATE, &targets),
                "replayed": measure::pitch_report(&wr, RATE, &targets),
                "live_delay_ms": measure::onset_delay_ms(&dry, &wl, RATE, &targets.iter().map(|t| t.start).collect::<Vec<_>>()),
            });
            let pr = |k: &str| {
                let v = &r[k];
                format!("{k} right {:.0} up {:.0} uncl {:.0} warble {:.1}", 100.0 * v["right"].as_f64().unwrap_or(0.0), 100.0 * v["octave_up"].as_f64().unwrap_or(0.0), 100.0 * v["unclear"].as_f64().unwrap_or(0.0), v["warble_cents"].as_f64().unwrap_or(0.0))
            };
            println!("== owner {name} {:.1}s notes {} dead {} slid {} | {} | {} | {} | {} | live delay {:.1} ms", r["seconds"].as_f64().unwrap_or(0.0), found.len(), dead, slid, pr("live"), pr("old"), pr("shifted"), pr("replayed"), r["live_delay_ms"].as_f64().unwrap_or(0.0));
            println!("   notes {}", r["notes_list"]);
            if listen {
                let ways = Ways { reference: wr.clone(), dry, live: wl, old: wo, shifted: ws, replayed: wr };
                write_listen(&format!("owner-{name}"), &ways)?;
            }
            results.push(r);
        }
    }
    std::fs::write(out_dir().join("results.json"), serde_json::to_string_pretty(&results)?)?;
    Ok(())
}

fn evaluate(name: &str, w: &Ways, targets: &[Target], truth: &[testline::Truth], sc: &read::Score) -> serde_json::Value {
    let starts: Vec<f64> = truth.iter().filter(|t| !t.slid).map(|t| t.start).collect();
    let rp = measure::profile(&w.reference, RATE, targets);
    let mut ways = serde_json::Map::new();
    for (k, x) in [("live", &w.live), ("old_recipe", &w.old), ("shifted", &w.shifted), ("replayed", &w.replayed), ("reference", &w.reference)] {
        let p = measure::profile(x, RATE, targets);
        ways.insert(
            k.into(),
            json!({
                "pitch": measure::pitch_report(x, RATE, targets),
                "distance": measure::distance(&p, &rp),
                "profile": p,
                "onset_delay_ms": measure::onset_delay_ms(&w.dry, x, RATE, &starts),
            }),
        );
    }
    json!({ "line": name, "reading": sc, "ways": ways })
}

/// Prints the notes read from each test line next to the truth, for finding misreadings.
fn read_debug() -> Result<()> {
    for (li, line) in testline::lines().iter().enumerate() {
        let (dry, truth) = testline::render(line, RATE, 100 + li as u64, 8.0);
        let tr = bass::shift::track(&dry, RATE);
        let found = bass::read::read(&dry, RATE, &tr);
        println!("== {}", line.name);
        for f in &found {
            let m = truth.iter().any(|t| (t.start - f.start_s).abs() < 0.05 && (t.dead || t.midi == f.midi));
            if !m {
                let near: Vec<String> = truth.iter().filter(|t| (t.start - f.start_s).abs() < 0.3).map(|t| format!("{:.3}:{}", t.start, t.midi)).collect();
                println!("  extra {:.3} +{:.3} midi {} dead {} slid {} lvl {:.1} | truth near {:?}", f.start_s, f.dur_s, f.midi, f.dead, f.slid, f.level_db, near);
            }
        }
    }
    Ok(())
}

/// Quick loop for tuning the live block: tracking and delay only.
fn live_only(block: &pedal::BlockDef) -> Result<()> {
    let (mut tr, mut tu, mut tn, mut n) = (0.0, 0.0, 0.0, 0.0);
    for (li, line) in testline::lines().iter().enumerate() {
        let (dry, truth) = testline::render(line, RATE, 100 + li as u64, 8.0);
        let targets: Vec<Target> = truth.iter().filter(|t| !t.dead).map(|t| Target { start: t.start, dur: t.dur, midi: t.midi - 12 }).collect();
        let starts: Vec<f64> = truth.iter().filter(|t| !t.slid).map(|t| t.start).collect();
        let wl = live::run(block, &dry, RATE, 1.0, &[])?;
        let p = measure::pitch_report(&wl, RATE, &targets);
        let d = measure::onset_delay_ms(&dry, &wl, RATE, &starts);
        let d20 = measure::first_sound_ms(&dry, &wl, RATE, &starts);
        println!(
            "{:<20} right {:>3.0} up {:>3.0} other {:>3.0} uncl {:>3.0} warble {:>4.1} lock {:>4.0} never {:>2} delay50 {:>5.1} delay-20dB {:>5.1}",
            line.name, 100.0 * p.right, 100.0 * p.octave_up, 100.0 * p.other, 100.0 * p.unclear, p.warble_cents, p.lock_ms, p.never_locked, d, d20
        );
        tr += p.right;
        tu += p.octave_up;
        tn += p.unclear;
        n += 1.0;
        if std::env::var("BASS_WAV").is_ok() {
            write_matched(&out_dir().join(format!("debug-live-{}.wav", line.name)), &wl, -20.0)?;
        }
    }
    println!("MEAN right {:.1} up {:.1} unclear {:.1}", 100.0 * tr / n, 100.0 * tu / n, 100.0 * tn / n);
    Ok(())
}

fn reference(ins: &dyn inst::Instrument, truth: &[testline::Truth], total_s: f64) -> Vec<f32> {
    let notes: Vec<inst::Note> = truth
        .iter()
        .map(|t| inst::Note {
            start_s: t.start,
            dur_s: if t.dead { 0.035 } else { t.dur },
            key: replay::bass_key(t.midi, ins.range()),
            vel: ((if t.dead { 0.7 } else { 1.0 }) * (40.0 + 80.0 * t.vel)) as u8,
        })
        .collect();
    mono(&ins.render(&notes, RATE, total_s, 3))
}

/// Tone loop: the live block and the shifted way against the sampled bass, averaged over the lines.
fn tone_report(block: &pedal::BlockDef, ins: &dyn inst::Instrument) -> Result<()> {
    let mut acc: std::collections::BTreeMap<&str, Vec<measure::Profile>> = Default::default();
    for (li, line) in testline::lines().iter().enumerate() {
        let (dry, truth) = testline::render(line, RATE, 100 + li as u64, 8.0);
        let targets: Vec<Target> = truth.iter().filter(|t| !t.dead).map(|t| Target { start: t.start, dur: t.dur, midi: t.midi - 12 }).collect();
        let wl = live::run(block, &dry, RATE, 1.0, &[])?;
        let ws = mono(&bass::from_take(&dry, RATE, &bass::Options { skip_replay: true, ..Default::default() })?.shifted);
        let wref = reference(ins, &truth, dry.len() as f64 / RATE as f64);
        for (k, x) in [("live", &wl), ("shifted", &ws), ("reference", &wref)] {
            acc.entry(k).or_default().push(measure::profile(x, RATE, &targets));
        }
    }
    let med = |v: Vec<f64>| measure::median(v.into_iter().filter(|x| x.is_finite()).collect());
    let r = &acc["reference"];
    for k in ["live", "shifted", "reference"] {
        let ps = &acc[k];
        let mut th = vec![0.0; measure::THIRDS.len()];
        for (p, q) in ps.iter().zip(r) {
            let d: Vec<f64> = p.thirds_db.iter().zip(&q.thirds_db).map(|(a, b)| a - b).collect();
            let m = d.iter().sum::<f64>() / d.len() as f64;
            for (t, v) in th.iter_mut().zip(d) {
                *t += (v - m) / ps.len() as f64;
            }
        }
        let harm: Vec<f64> = (0..7).map(|h| med(ps.iter().map(|p| p.harmonics_db.get(h).copied().unwrap_or(f64::NAN)).collect())).collect();
        println!(
            "{k:<9} att {:>4.0} d100 {:>5.1} d300 {:>5.1} fund {:>5.1} cent {:>4.0}->{:>4.0}  harm2-8 {}",
            med(ps.iter().map(|p| p.attack_ms).collect()),
            med(ps.iter().map(|p| p.drop100_db).collect()),
            med(ps.iter().map(|p| p.drop300_db).collect()),
            med(ps.iter().map(|p| p.fundamental_db).collect()),
            med(ps.iter().map(|p| p.centroid_early_hz).collect()),
            med(ps.iter().map(|p| p.centroid_late_hz).collect()),
            harm.iter().map(|v| format!("{v:+.0}")).collect::<Vec<_>>().join(" ")
        );
        let rms = (th.iter().map(|v| v * v).sum::<f64>() / th.len() as f64).sqrt();
        println!("          thirds vs ref (rms {rms:.1}): {}", measure::THIRDS.iter().zip(&th).map(|(f, v)| format!("{f}:{v:+.0}")).collect::<Vec<_>>().join(" "));
    }
    Ok(())
}

fn f(v: &serde_json::Value) -> String {
    v.as_f64().map(|x| format!("{x:.1}")).unwrap_or("-".into())
}

fn summary(r: &serde_json::Value) {
    let rd = &r["reading"];
    println!(
        "== {}  reading P {:.2} R {:.2} F1 {:.2} oct {} start {:.1} ms slides {}/{} dead {}/{} false dead {} false slides {}",
        r["line"].as_str().unwrap_or(""),
        rd["precision"].as_f64().unwrap_or(0.0),
        rd["recall"].as_f64().unwrap_or(0.0),
        rd["f1"].as_f64().unwrap_or(0.0),
        rd["octave_errors"],
        rd["mean_start_err_ms"].as_f64().unwrap_or(0.0),
        rd["slides_found"],
        rd["slides_truth"],
        rd["dead_found"],
        rd["dead_truth"],
        rd["false_dead"],
        rd["false_slides"]
    );
    println!("   {:<11} {:>5} {:>5} {:>5} {:>6} {:>6} {:>6} | {:>6} {:>6} {:>6} {:>6} {:>6}", "way", "right", "up", "uncl", "warbl", "lock", "delay", "spec", "harm", "fund", "dec300", "att");
    for k in ["live", "old_recipe", "shifted", "replayed", "reference"] {
        let w = &r["ways"][k];
        let p = &w["pitch"];
        let d = &w["distance"];
        println!(
            "   {:<11} {:>5.0} {:>5.0} {:>5.0} {:>6} {:>6} {:>6} | {:>6} {:>6} {:>6} {:>6} {:>6}",
            k,
            100.0 * p["right"].as_f64().unwrap_or(0.0),
            100.0 * p["octave_up"].as_f64().unwrap_or(0.0),
            100.0 * p["unclear"].as_f64().unwrap_or(0.0),
            f(&p["warble_cents"]),
            f(&p["lock_ms"]),
            f(&w["onset_delay_ms"]),
            f(&d["spectrum_db"]),
            f(&d["harmonics_db"]),
            f(&d["fundamental_db"]),
            f(&d["decay300_db"]),
            f(&d["attack_ms"])
        );
    }
}

fn write_listen(name: &str, w: &Ways) -> Result<()> {
    let d = out_dir().join("listen");
    for (k, x) in [("1-dry-guitar", &w.dry), ("2-way1-live", &w.live), ("2b-old-recipe", &w.old), ("3-way2-shifted", &w.shifted), ("4-way3-replayed", &w.replayed), ("5-sampled-bass", &w.reference)] {
        write_matched(&d.join(format!("{name}-{k}.wav")), x, -20.0)?;
    }
    Ok(())
}

/// The same line with a plain rock beat (Naked Drums): drums at -20 LUFS, the bass 3 dB under.
fn write_with_drums(name: &str, w: &Ways, bpm: f64, t0: f64) -> Result<()> {
    let root = render::sources::data_dir().join("kits/naked-drums/Wilkinson Audio/Naked Drums");
    let kit = kit::Kit::naked_drums(&root)?;
    let len = w.dry.len();
    let total_s = len as f64 / RATE as f64;
    let beat = 60.0 / bpm;
    let mut hits = vec![];
    let mut b = 0usize;
    loop {
        let t = t0 + b as f64 * beat;
        if t > total_s - 0.5 {
            break;
        }
        let in_bar = b % 4;
        hits.push(kit::TimedHit { time_s: t, key: if in_bar % 2 == 0 { 36 } else { 38 }, vel: if in_bar % 2 == 0 { 105 } else { 100 } });
        for h in 0..2 {
            hits.push(kit::TimedHit { time_s: t + h as f64 * beat / 2.0, key: 42, vel: if h == 0 { 90 } else { 70 } });
        }
        if in_bar == 3 {
            hits.push(kit::TimedHit { time_s: t + beat / 2.0, key: 36, vel: 85 });
        }
        b += 1;
    }
    let buses = kit.render_straight(&hits, total_s, RATE, 7)?;
    let mut drums = vec![0.0f32; len];
    for st in buses.values() {
        for (i, v) in mono(st).iter().enumerate().take(len) {
            drums[i] += v;
        }
    }
    let gain_to = |x: &[f32], target: f32| {
        let l = render::measure::lufs(&stereo(x.to_vec()), RATE);
        if l.is_finite() { 10f32.powf((target - l) / 20.0) } else { 1.0 }
    };
    let gd = gain_to(&drums, -20.0);
    let d = out_dir().join("listen");
    for (k, x) in [("1-dry-guitar", &w.dry), ("2-way1-live", &w.live), ("3-way2-shifted", &w.shifted), ("4-way3-replayed", &w.replayed), ("5-sampled-bass", &w.reference)] {
        let gx = gain_to(x, -23.0);
        let mut y: Vec<f32> = (0..len).map(|i| drums[i] * gd + x.get(i).copied().unwrap_or(0.0) * gx).collect();
        let pk = bass::dsp::peak(&y);
        if pk > 0.98 {
            y.iter_mut().for_each(|v| *v *= 0.98 / pk);
        }
        render::sources::write_wav(&d.join(format!("{name}-with-drums-{k}.wav")), &stereo(y), RATE)?;
    }
    Ok(())
}

/// Linear-phase-free simple resampler (windowed sinc), for owner takes at other rates.
fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    let ratio = from as f64 / to as f64;
    let n = (x.len() as f64 / ratio) as usize;
    let cut = (1.0f64).min(1.0 / ratio) * 0.95;
    (0..n)
        .map(|i| {
            let c = i as f64 * ratio;
            let c0 = c.floor() as i64;
            let mut acc = 0.0f64;
            for k in (c0 - 16)..=(c0 + 16) {
                if k < 0 || k as usize >= x.len() {
                    continue;
                }
                let t = c - k as f64;
                let s = if t.abs() < 1e-9 { cut } else { (std::f64::consts::PI * cut * t).sin() / (std::f64::consts::PI * t) };
                let w = 0.5 + 0.5 * (std::f64::consts::PI * t / 17.0).cos();
                acc += x[k as usize] as f64 * s * w;
            }
            acc as f32
        })
        .collect()
}

/// Single-note stretches of the owner's takes (name, file, from s, to s). Filled in after
/// listening through the files' measurements; see docs/bass-results.md.
fn owner_takes() -> Vec<(String, PathBuf, f64, f64)> {
    let root = PathBuf::from("/Users/lev/Library/Application Support/superjam/recordings/lupe-takes");
    // Picked with a YIN periodicity scan of every take (50 ms steps): these are the stretches
    // that are mostly one clear pitch at a time. The rest of the takes are chords.
    let list: &[(&str, &str, f64, f64)] = &[
        ("bassa", "bassa.media/track-3-take-1.wav", 0.0, 6.7),
        ("jam4-line", "jam-4.media/track-2-take-1.wav", 0.3, 2.2),
        ("jam7-lead", "jam-7.media/track-2-take-1.wav", 0.0, 11.8),
    ];
    list.iter().map(|(n, f, a, b)| (n.to_string(), root.join(f), *a, *b)).collect()
}
