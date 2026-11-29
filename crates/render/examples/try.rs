//! Compiles one block, checks it on its target and writes a comparison picture.
use pedal::block::BlockDef;
use pedal::chain::ChainSlot;
use pedal::manifest::Manifest;
use render::mix::{Setup, render};
use render::sources::{LoopSpec, build, mono_target, write_wav};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let code = std::fs::read_to_string(&a[1])?;
    let manifest: Manifest = serde_json::from_str(&std::fs::read_to_string(&a[2])?)?;
    let out = PathBuf::from(&a[3]);
    std::fs::create_dir_all(&out)?;
    let t = std::time::Instant::now();
    let loops = Arc::new(build(&LoopSpec::standard(), render::RATE)?);
    println!("loops: {} frames in {:.2}s; {}", loops.frames, t.elapsed().as_secs_f32(), loops.about);
    let compiled = pedal::faust::compile(&code, "block", &out).map_err(|e| anyhow::anyhow!("{e}"))?;
    println!("compiled in {} ms", compiled.ms);
    let def = BlockDef::from_parts(manifest.clone(), &compiled)?;
    match manifest.validate(def.info()) {
        Ok(w) => println!("manifest ok, warnings: {w:?}"),
        Err(e) => anyhow::bail!("manifest: {e:?}"),
    }
    let setup = Setup::default();
    let target = manifest.target.clone();
    let dry = render(&loops, &setup, Some(&target), 1, false)?.audio;
    let rep = render::check::check_block(&def, &dry, mono_target(&target), render::RATE)?;
    println!("check: passed={} in {:.2}s latency {} ms", rep.passed, rep.seconds, rep.latency_ms);
    for f in &rep.fails {
        println!("  FAIL {f}");
    }
    for w in &rep.warns {
        println!("  warn {w}");
    }
    for p in &rep.points {
        println!(
            "  s={:+.2} level {:+.1} band {:.1} punch {:+.1} crest {:+.1} sustain {:+.0} intent {:?} load {:.3}",
            p.slider,
            p.level_change_db,
            p.max_band_change_db,
            p.delta.get("punch_db").copied().unwrap_or(0.0),
            p.delta.get("crest_db").copied().unwrap_or(0.0),
            p.delta.get("sustain_ms").copied().unwrap_or(0.0),
            p.intent_value,
            p.load
        );
    }
    println!("comp {:?}", rep.comp_db);
    let mut m2 = manifest.clone();
    m2.comp_db = rep.comp_db.clone();
    let def2 = BlockDef { manifest: m2, module: def.module.clone() };
    let mut s2 = Setup::default();
    s2.chains.insert(target.clone(), vec![ChainSlot { def: def2.clone(), slider: 1.0, options: BTreeMap::new() }]);
    let t = std::time::Instant::now();
    let wet = render(&loops, &s2, Some(&target), 2, false)?;
    println!("render 2 passes {:.2}s, loads {:?}, faults {}", t.elapsed().as_secs_f32(), wet.loads, wet.faults.len());
    let cmp = render::measure::compare(&dry, &wet.audio, render::RATE);
    println!("level change with compensation {:+.2} dB", cmp.level_change_db);
    let png = render::picture::compare_png(&dry, &cmp.matched, render::RATE, loops.bpm, &format!("{target}: {} at +100%", manifest.name), "before", "after");
    std::fs::write(out.join("compare.png"), png)?;
    write_wav(&out.join("dry.wav"), &dry, render::RATE)?;
    write_wav(&out.join("wet.wav"), &wet.audio, render::RATE)?;
    let mix = render(&loops, &s2, None, 2, true)?;
    println!("full mix: peak {:.2} limiter hits {}", render::measure::peak(&mix.audio.l), mix.limiter_hits);
    write_wav(&out.join("mix.wav"), &mix.audio, render::RATE)?;
    let pr = render::probe::probe(&def, render::RATE, 1.0, &BTreeMap::new(), false)?;
    println!("probe: {}", serde_json::to_string(&pr)?);
    Ok(())
}
