//! Test A experiment 7: copy guitar tones whose truth is known.
//!
//! Dry riffs are played through hidden amp chains that are not the template (tube stages from
//! tubes.lib, tone stacks from tonestacks.lib, comb-filter and elliptic speaker filters, other
//! clipping shapes, another order). The reference is one riff through a hidden chain; the fit sees
//! a different dry riff; the score is on a third, held-out riff played through both the hidden chain
//! (the truth) and the fitted block.
//!
//!     cargo run --release -p tone --bin tone_experiment [-- --quick]
//!     cargo run --release -p tone --bin tone_experiment -- describe <file.wav>

use analyze::chords::Quality;
use analyze::key::{Key, Mode};
use analyze::sim::{Rng, Style, Timing, make_score, progressions, render as sim_render};
use anyhow::{Context, Result};
use serde_json::json;
use std::path::{Path, PathBuf};
use tone::describe::{Frames, Tone, centres, describe, flat_err, spec_dist};
use tone::filt::{Biquad, Chain};
use tone::fit::fit_bands;
use tone::template::Runner;

const RATE: u32 = 48000;

const HEAD: &str = "import(\"stdfaust.lib\");\ntu = library(\"tubes.lib\");\nts = library(\"tonestacks.lib\");\n";

/// The hidden chains: (id, words, Faust body).
fn hidden() -> Vec<(&'static str, &'static str, String)> {
    vec![
        (
            "clean-chimey",
            "clean and chimey: an AC30 tone stack first, a gentle cubic stage, a bright open-back speaker made of a comb filter and a resonant low-pass",
            format!(
                "{HEAD}spk = _ <: _, (@(31) : *(0.3)) :> fi.highpass(2, 75) : fi.peak_eq(5, 2600, 1800) : fi.resonlp(7500, 1.2, 1);\n\
                 soft(x) = x - 0.12 * x * x * x + 0.04 * x * x;\n\
                 process = ts.ac30(0.85, 0.5, 0.4) : *(2.2) : max(-1.3) : min(1.3) : soft : spk;\n"
            ),
        ),
        (
            "crunch",
            "edge-of-breakup crunch: a 12AX7 tube stage (tubes.lib), a Bassman tone stack, a 6V6 power stage, a closed-back speaker with a comb and a 6th-order elliptic low-pass",
            format!(
                "{HEAD}spk = _ <: _, (@(53) : *(0.25)) :> fi.highpass(2, 90) : fi.peak_eq(4, 120, 60) : fi.peak_eq(3, 1800, 1200) : fi.lowpass6e(5500);\n\
                 process = *(5) : tu.T1_12AX7 : *(4) : ts.bassman(0.6, 0.6, 0.35) : *(3) : tu.T2_6V6 : spk;\n"
            ),
        ),
        (
            "brown",
            "hot-rodded Marshall-style brown sound: a mid boost, three cascaded 12AX7 stages with coupling high-passes, a JCM800 tone stack, a 4x12 speaker (low resonance, comb, presence peak, elliptic roll-off)",
            format!(
                "{HEAD}spk = fi.highpass(2, 85) : fi.peak_eq(6, 105, 45) : (_ <: _, (@(41) : *(0.3)) :> _) : fi.peak_eq(5, 2400, 1600) : fi.peak_eq(-4, 450, 300) : fi.lowpass6e(4800);\n\
                 process = fi.peak_eq(8, 900, 900) : *(12) : tu.T1_12AX7 : fi.highpass(1, 160) : *(6) : tu.T2_12AX7 : fi.highpass(1, 60) : *(4) : tu.T3_12AX7 : ts.jcm800(0.7, 0.65, 0.35) : spk;\n"
            ),
        ),
        (
            "scooped",
            "scooped high gain: a tight high-pass, hard clipping, an arctangent stage, a Mesa tone stack with the mids down, a deep mid scoop, a big speaker with a comb and an elliptic low-pass",
            format!(
                "{HEAD}spk = fi.highpass(2, 70) : fi.peak_eq(5, 95, 40) : (_ <: _, (@(67) : *(0.35)) :> _) : fi.peak_eq(6, 3200, 2000) : fi.lowpass6e(6200);\n\
                 process = fi.highpass(1, 250) : *(40) : max(-0.6) : min(0.6) : fi.lowpass(1, 4500) : *(12) : atan : ts.mesa(0.9, 0.1, 0.9) : fi.peak_eq(-12, 650, 700) : spk;\n"
            ),
        ),
    ]
}

fn norm_peak(mut x: Vec<f32>, peak: f32) -> Vec<f32> {
    let p = x.iter().fold(0f32, |a, v| a.max(v.abs())).max(1e-9);
    for v in x.iter_mut() {
        *v *= peak / p;
    }
    x
}

fn sim_riff(style: Style, key: Key, prog: usize, bpm: f64, bars: usize, seed: u64) -> Vec<f32> {
    let p = progressions(key);
    let mut rng = Rng::new(seed);
    let score = make_score(style, key, &p[prog % p.len()].1, bpm, bars, &mut rng);
    let (x, _) = sim_render(&score, &Timing::tight(seed), RATE, 0.2);
    norm_peak(x, 0.3)
}

/// A synthetic band to put around the guitar: kick, snare, hats and a bass line.
fn band(len: usize, bpm: f64, seed: u64) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    let mut out = vec![0f32; len];
    let beat = (60.0 / bpm * RATE as f64) as usize;
    let roots = [41.2f64, 36.7, 32.7, 36.7];
    let mut t = 0;
    let mut n = 0;
    while t < len {
        for i in 0..(beat / 2).min(len - t) {
            let s = i as f64 / RATE as f64;
            let mut v = 0.0;
            if n % 2 == 0 {
                v += (2.0 * std::f64::consts::PI * (50.0 + 80.0 * (-s * 30.0).exp()) * s).sin() * (-s * 12.0).exp() * 0.9;
            }
            if n % 4 == 2 {
                v += (rng.uniform() as f64 * 2.0 - 1.0) * (-s * 20.0).exp() * 0.5 + (2.0 * std::f64::consts::PI * 190.0 * s).sin() * (-s * 25.0).exp() * 0.3;
            }
            v += (rng.uniform() as f64 * 2.0 - 1.0) * (-s * 80.0).exp() * 0.12;
            out[t + i] += v as f32;
        }
        t += beat / 2;
        n += 1;
    }
    // Bass: a filtered saw on the roots, one bar each.
    let bar = beat * 4;
    let mut lp = 0f64;
    let mut ph = 0f64;
    for i in 0..len {
        let f = roots[(i / bar) % 4];
        ph = (ph + f / RATE as f64) % 1.0;
        let saw = 2.0 * ph - 1.0;
        lp += 0.02 * (saw - lp);
        let env = 1.0 - 0.5 * ((i % beat) as f64 / beat as f64);
        out[i] += (lp * 0.5 * env) as f32;
    }
    out
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// Third-octave graphic equaliser matching (what commercial "tone match" does): 25 bands, +-24 dB.
fn eq_only(dry: &[f32], reference: &Tone) -> Chain {
    let rate = RATE as f64;
    let d = describe(dry, RATE);
    let hz = centres();
    let (g, _) = fit_bands(rate, &hz, 4.3, &reference.bands_db, &d.bands_db, 24.0);
    Chain(hz.iter().zip(&g).map(|(f, g)| Biquad::peak(rate, *f, 4.3, *g)).collect())
}

fn level(mut x: Vec<f32>) -> Vec<f32> {
    // Same loudness for every listening file (RMS of the playing), no clipping.
    let fr = Frames::new(&x, RATE);
    let _ = fr;
    let r = rms(&x).max(1e-9);
    let mut g = 0.1 / r;
    let p = x.iter().fold(0f32, |a, v| a.max(v.abs()));
    if p * g > 0.98 {
        g = 0.98 / p;
    }
    for v in x.iter_mut() {
        *v *= g;
    }
    x
}

fn write(path: &Path, x: &[f32]) -> Result<()> {
    let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec)?;
    for v in x {
        w.write_sample((v.clamp(-1.0, 1.0) * 32767.0) as i16)?;
    }
    w.finalize()?;
    Ok(())
}

struct Scores {
    spec: f64,
    flat: f64,
    dyn_d: f64,
    decay_d: f64,
}

fn score(a: &Tone, truth: &Tone) -> Scores {
    Scores {
        spec: spec_dist(&a.bands_db, &truth.bands_db),
        flat: flat_err(a.flatness, truth.flatness),
        dyn_d: a.dyn_db - truth.dyn_db,
        decay_d: a.decay_db - truth.decay_db,
    }
}

fn sj(s: &Scores) -> serde_json::Value {
    json!({"spec_db": s.spec, "flat_err": s.flat, "dyn_diff_db": s.dyn_d, "decay_diff_db": s.decay_d})
}

struct Ctx {
    work: PathBuf,
    crunch: Runner,
    max_evals: usize,
}

/// One trial: fit on `dry` against `reference`, score on `held` against `truth_held`.
fn trial(cx: &Ctx, oracle: Option<&Runner>, name: &str, reference: &[f32], dry: &[f32], held: &[f32], truth_held: &[f32], listen: Option<&Path>) -> Result<serde_json::Value> {
    let rt = describe(reference, RATE);
    let m = tone::match_tone(dry, reference, RATE, &cx.work, name, cx.max_evals)?;
    let block = Runner::compile(&m.code, "tone_block", &cx.work, RATE)?;
    let matched = block.run(held, &[("mix", 1.0)])?;
    let crunch = cx.crunch.run(held, &[("mix", 1.0), ("gain_db", 21.5), ("tone", 0.5)])?;
    let eqc = eq_only(dry, &rt);
    let mut eqd = held.to_vec();
    eqc.run(&mut eqd);
    let truth = describe(truth_held, RATE);
    let s_dry = score(&describe(held, RATE), &truth);
    let s_match = score(&describe(&matched, RATE), &truth);
    let s_crunch = score(&describe(&crunch, RATE), &truth);
    let s_eq = score(&describe(&eqd, RATE), &truth);
    // Slider 0 must be the dry signal exactly.
    let zero = block.run(held, &[("mix", 0.0)])?;
    let zero_err = zero.iter().zip(held).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
    if let Some(dir) = listen {
        std::fs::create_dir_all(dir)?;
        write(&dir.join("1-reference.wav"), &level(reference.to_vec()))?;
        write(&dir.join("2-dry-heldout.wav"), &level(held.to_vec()))?;
        write(&dir.join("3-truth-heldout.wav"), &level(truth_held.to_vec()))?;
        write(&dir.join("4-match.wav"), &level(matched.clone()))?;
        write(&dir.join("5-amp-crunch.wav"), &level(crunch.clone()))?;
        write(&dir.join("6-eq-only.wav"), &level(eqd.clone()))?;
        std::fs::write(dir.join("block.dsp"), &m.code)?;
    }
    // The hidden chain itself, judged the way the fit judges (its output on the fit's dry riff
    // against the reference): how far the fit's target is from the truth because the riffs differ.
    let oracle_v = match oracle {
        Some(o) => {
            let t = describe(&o.run(dry, &[])?, RATE);
            json!({"spec_db": spec_dist(&t.bands_db, &rt.bands_db), "flat_err": flat_err(t.flatness, rt.flatness), "cost": tone::fit::distance(&t, &rt), "fit_cost": tone::fit::distance(&m.matched, &rt)})
        }
        None => serde_json::Value::Null,
    };
    let pass_spec = s_match.spec <= 0.4 * s_dry.spec && s_match.spec < 2.5;
    let pass_flat = s_match.flat <= 0.25;
    println!(
        "{name:<22} fit {:>5.1}s {:>3} runs | held-out spectrum dB: dry {:>5.2} match {:>5.2} crunch {:>5.2} eq-only {:>5.2} | flatness err: dry {:>4.0}% match {:>4.0}% crunch {:>4.0}% eq {:>4.0}% | dyn diff {:+.1} decay diff {:+.1} | {}{}",
        m.ms as f64 / 1000.0,
        m.evals,
        s_dry.spec,
        s_match.spec,
        s_crunch.spec,
        s_eq.spec,
        s_dry.flat * 100.0,
        s_match.flat * 100.0,
        s_crunch.flat * 100.0,
        s_eq.flat * 100.0,
        s_match.dyn_d,
        s_match.decay_d,
        if pass_spec { "spec PASS" } else { "spec fail" },
        if pass_flat { ", flat PASS" } else { ", flat fail" },
    );
    Ok(json!({
        "name": name, "fit_ms": m.ms, "evals": m.evals,
        "fit_seen": {"spec_before": m.spec_before_db, "spec_after": m.spec_after_db, "flat_err_before": m.flat_err_before, "flat_err_after": m.flat_err_after},
        "heldout": {"dry": sj(&s_dry), "match": sj(&s_match), "amp_crunch": sj(&s_crunch), "eq_only": sj(&s_eq)},
        "truth_flatness": truth.flatness, "reference_flatness": rt.flatness, "match_flatness": describe(&matched, RATE).flatness,
        "pass_spec": pass_spec, "pass_flat": pass_flat, "slider0_max_abs_err": zero_err, "oracle_in_sample": oracle_v,
        "core": m.core, "post": m.post, "limits": m.limits, "words": m.words(),
    }))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|s| s == "describe").unwrap_or(false) {
        for f in &args[1..] {
            let x = render::sources::load_wav_mono(Path::new(f), RATE)?;
            let t = describe(&x, RATE);
            println!("{f}\n  {}\n  bands {:?}", t.words(), t.bands_db.iter().map(|v| v.round() as i32).collect::<Vec<_>>());
        }
        return Ok(());
    }
    let quick = args.iter().any(|a| a == "--quick");
    let home = std::env::var("HOME")?;
    let base = PathBuf::from(home).join("Library/Application Support/superjam/testdata/tone-match");
    let work = base.join("work");
    let listen = base.join("listen");
    std::fs::create_dir_all(&work)?;
    let crunch_code = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../sj/recipes/amp-crunch.dsp"))
        .context("amp-crunch recipe")?;
    let cx = Ctx { crunch: Runner::compile(&crunch_code, "amp_crunch", &work, RATE)?, work: work.clone(), max_evals: if quick { 60 } else { 160 } };

    let em = Key { tonic: 4, mode: Mode::Minor };
    let g = Key { tonic: 7, mode: Mode::Major };
    let a = Key { tonic: 9, mode: Mode::Minor };
    // The reference riff (power chords, sim guitarist), the dry riff the fit sees (plucked riff),
    // the held-out riff (strummed chords, sim guitarist, another key).
    let ref_riff = sim_riff(Style::PowerRiff, em, 3, 100.0, 4, 11);
    let d = Key { tonic: 2, mode: Mode::Major };
    let dry_riff = sim_riff(Style::StrumQuarters, d, 1, 120.0, 5, 31);
    let plucked = norm_peak(render::sources::guitar_riff(RATE as usize * 10, RATE as f32, 112.0, 112.0 / 6.0), 0.3);
    let held = sim_riff(Style::StrumEighths, g, 0, 92.0, 4, 5);
    let _ = Quality::Major;
    println!("riffs: reference {:.1} s, dry {:.1} s, held-out {:.1} s", ref_riff.len() as f64 / 48e3, dry_riff.len() as f64 / 48e3, held.len() as f64 / 48e3);

    if args.iter().any(|a| a == "probe") {
        let lead = sim_riff(Style::SingleLine, a, 0, 120.0, 4, 21);
        let arp = sim_riff(Style::Arpeggio, em, 1, 90.0, 4, 8);
        let riffs = [("ref", &ref_riff), ("dry", &dry_riff), ("pluck", &plucked), ("held", &held), ("lead", &lead), ("arp", &arp)];
        println!("{:<14} {:<5} {:>7} {:>7} {:>7} {:>7} {:>7}  spec-vs-held", "chain", "riff", "flat", "fcrest", "dyn", "decay", "kurt");
        let mut all: Vec<(String, Runner)> = vec![];
        all.push(("none".into(), Runner::compile(&format!("{HEAD}process = _;\n"), "hidden_none", &work, RATE)?));
        for (id, _, code) in hidden() {
            all.push((id.to_string(), Runner::compile(&code, &format!("hidden_{}", id.replace('-', "_")), &work, RATE)?));
        }
        for (id, r) in &all {
            let th = describe(&r.run(&held, &[])?, RATE);
            for (rn, x) in &riffs {
                let y = r.run(x, &[])?;
                let t = describe(&y, RATE);
                println!(
                    "{id:<14} {rn:<5} {:>7.3} {:>7.2} {:>7.2} {:>7.2} {:>7.2}  {:.2}",
                    t.flatness,
                    t.frame_crest_db,
                    t.dyn_db,
                    t.decay_db,
                    t.kurtosis,
                    spec_dist(&t.bands_db, &th.bands_db)
                );
            }
        }
        return Ok(());
    }
    let mut results = vec![];
    let mut chains = vec![];
    for (id, words, code) in hidden() {
        let r = Runner::compile(&code, &format!("hidden_{}", id.replace('-', "_")), &work, RATE)?;
        let reference = norm_peak(r.run(&ref_riff, &[])?, 0.5);
        let truth = norm_peak(r.run(&held, &[])?, 0.5);
        let rt = describe(&reference, RATE);
        println!("hidden {id}: {}", rt.words());
        let mut v = trial(&cx, Some(&r), id, &reference, &dry_riff, &held, &truth, Some(&listen.join(id)))?;
        v["chain"] = json!(words);
        v["chain_code"] = json!(code);
        results.push(v);
        chains.push((id, r));
    }

    // Hard cases, all on the brown sound.
    let brown = &chains.iter().find(|c| c.0 == "brown").unwrap().1;
    let truth = norm_peak(brown.run(&held, &[])?, 0.5);
    let ref_brown = brown.run(&ref_riff, &[])?;
    let mut hard = vec![];
    {
        // Full band mix: the guitar with drums and bass around it, guitar about as loud as the band.
        let b = band(ref_brown.len(), 100.0, 3);
        let gl = rms(&ref_brown) / rms(&b).max(1e-9);
        let mix: Vec<f32> = ref_brown.iter().zip(&b).map(|(x, y)| x + y * gl).collect();
        hard.push(trial(&cx, Some(brown), "hard: full band mix", &norm_peak(mix, 0.5), &dry_riff, &held, &truth, Some(&listen.join("hard-band-mix")))?);
    }
    {
        let fx = Runner::compile(
            &format!("{HEAD}process = _ <: _, (re.mono_freeverb(0.88, 0.6, 0.3, 0) : *(0.9)) :> (+ ~ (@(17280) : *(0.35)));\n"),
            "hidden_space",
            &work,
            RATE,
        )?;
        let wet = fx.run(&ref_brown, &[])?;
        hard.push(trial(&cx, None, "hard: reverb + delay", &norm_peak(wet, 0.5), &dry_riff, &held, &truth, Some(&listen.join("hard-reverb-delay")))?);
    }
    for secs in [2.0, 1.0] {
        let n = (secs * RATE as f64) as usize;
        let start = (0.2 * RATE as f64) as usize;
        let clip = ref_brown[start..start + n].to_vec();
        hard.push(trial(&cx, Some(brown), &format!("hard: {secs:.0} s clip"), &norm_peak(clip, 0.5), &dry_riff, &held, &truth, None)?);
    }
    {
        // A single-note lead line as the reference, chords and riffs on the dry side.
        let lead = sim_riff(Style::SingleLine, a, 0, 120.0, 4, 21);
        let r = norm_peak(brown.run(&lead, &[])?, 0.5);
        hard.push(trial(&cx, Some(brown), "hard: lead line reference", &r, &dry_riff, &held, &truth, Some(&listen.join("hard-lead-line")))?);
    }
    // The dry side a plucked single-note riff (render::sources::guitar_riff) instead of chords.
    hard.push(trial(&cx, Some(brown), "hard: single-note dry riff", &norm_peak(ref_brown.clone(), 0.5), &plucked, &held, &truth, None)?);
    // The owner's own takes, if present: through the brown chain as reference and held-out.
    let owner = [
        "/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/rocky-groove.media/track-1-take-1.wav",
        "/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/rocky-groove.media/track-2-take-1.wav",
        "/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/jam-5.media/track-2-take-1.wav",
    ];
    let mut own = vec![];
    if owner.iter().all(|p| Path::new(p).exists()) {
        let o1 = norm_peak(render::sources::load_wav_mono(Path::new(owner[0]), RATE)?, 0.3);
        let o2_full = norm_peak(render::sources::load_wav_mono(Path::new(owner[1]), RATE)?, 0.3);
        // Same guitar throughout: the reference is the first half of his second take through a
        // hidden chain, the fit sees his first take, the held-out is the second half of the second take.
        let half = o2_full.len() / 2;
        let (r_part, h_part) = (o2_full[..half].to_vec(), o2_full[half..].to_vec());
        for (id, _, _) in hidden() {
            let r = &chains.iter().find(|c| c.0 == id).unwrap().1;
            let reference = norm_peak(r.run(&r_part, &[])?, 0.5);
            let truth = norm_peak(r.run(&h_part, &[])?, 0.5);
            let mut v = trial(&cx, Some(r), &format!("owner: {id}"), &reference, &o1, &h_part, &truth, Some(&listen.join(format!("owner-{id}"))))?;
            v["note"] = json!("same guitar: reference from the first half of rocky-groove track 2 through the hidden chain, fit on rocky-groove track 1, scored on the second half of track 2");
            own.push(v);
        }
        {
            // The guitar of the reference is not his: the sim guitarist's riff through the brown chain.
            let reference = norm_peak(brown.run(&ref_riff, &[])?, 0.5);
            let truth = norm_peak(brown.run(&h_part, &[])?, 0.5);
            let mut v = trial(&cx, Some(brown), "owner: brown, sim-guitar reference", &reference, &o1, &h_part, &truth, None)?;
            v["note"] = json!("reference played on another (simulated) guitar; truth is the same chain on his guitar");
            own.push(v);
        }
        // The same fit scored on a take from another session (another guitar or tone setting).
        let o3 = norm_peak(render::sources::load_wav_mono(Path::new(owner[2]), RATE)?, 0.3);
        let o3 = tone::busiest(&o3, RATE, 12.0).to_vec();
        let reference = norm_peak(brown.run(&ref_riff, &[])?, 0.5);
        let truth3 = norm_peak(brown.run(&o3, &[])?, 0.5);
        let mut v = trial(&cx, Some(brown), "owner: brown, other guitar", &reference, &o1, &o3, &truth3, None)?;
        v["note"] = json!("fit on the rocky-groove take, scored on the jam-5 track 2 take, whose dry spectrum is 9.5 dB RMS different");
        own.push(v);
    }
    let passed = results.iter().filter(|r| r["pass_spec"].as_bool().unwrap()).count();
    let flat = results.iter().filter(|r| r["pass_flat"].as_bool().unwrap()).count();
    println!("pass mark: spectrum {passed}/4 (need 3), distortion within 25% {flat}/4");
    let out = json!({"characters": results, "hard": hard, "owner": own, "pass_spec": passed, "pass_flat": flat});
    std::fs::write(base.join("results.json"), serde_json::to_string_pretty(&out)?)?;
    println!("wrote {}", base.join("results.json").display());
    Ok(())
}
