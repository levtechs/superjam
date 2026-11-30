//! Runs the engine on the real sound output for a few seconds WITHOUT MAKING
//! A SOUND: every block and the mixer do their work, and silence is what is
//! handed to the device. Shows whether the sound card path holds up: how many
//! frames it asks for, how late it ever was, how much of each deadline was
//! used. No input is opened, so macOS asks for nothing.
//!
//!   cargo run --release -p app --example soundcard [-- SECONDS]

use serde_json::json;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use superjam_app::engine::{self, Msg};

fn main() -> anyhow::Result<()> {
    let seconds: f32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(10.0);
    let dir = std::env::temp_dir().join(format!("superjam-soundcard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let mut ctx = sj::ctx::Ctx::new(sj::session::Session::open(Some(dir.clone()))?);
    for r in ["transient-shaper", "body-lift", "glue-compress", "tape-juice", "amp-crunch", "room", "air"] {
        let out = sj::tools::call(&mut ctx, "create_block", &json!({ "recipe": r }), Some("agent".into()));
        anyhow::ensure!(!out.is_error, "{r}: {}", out.text);
    }
    let st = ctx.session.load()?;
    let chains: Vec<(u8, usize)> = render::sources::TARGETS.iter().enumerate().map(|(c, t)| (c as u8, st.chains.get(*t).map(|v| v.len()).unwrap_or(0))).filter(|c| c.1 > 0).collect();
    let mix = Box::new(render::mix::Mix::new(ctx.loops(&st)?, &ctx.setup(&st)?)?);

    let rate = render::RATE;
    let (mut core, mut remote) = engine::new(rate);
    core.silent = true;
    remote.send(Msg::Swap(mix)).ok();
    remote.send(Msg::Play(true)).ok();
    let out = engine::open_output(core, rate, None)?;
    println!("device: {} at {rate} Hz, silence sent to it", out.device);

    let started = Instant::now();
    let (mut peak, mut worst, mut n) = (0.0f32, 0.0f32, 0u32);
    let mut xruns = 0u64;
    while started.elapsed().as_secs_f32() < seconds {
        std::thread::sleep(Duration::from_millis(20));
        n += 1;
        // Sliders moving all the time, as a hand on them would.
        let x = ((n as f32) * 0.05).sin();
        for (chain, blocks) in &chains {
            for b in 0..*blocks {
                remote.send(Msg::Slider { chain: *chain, block: b as u8, value: x }).ok();
            }
        }
        remote.empty_trash();
        let p = remote.shared.take_peak();
        peak = peak.max(p[0]).max(p[1]);
        worst = worst.max(f32::from_bits(remote.shared.callback_load.swap(0, Relaxed)));
        let x = remote.shared.xruns.load(Relaxed);
        if x != xruns {
            println!("the device reported running dry or over at {:.2} s (count {x})", started.elapsed().as_secs_f32());
            xruns = x;
        }
    }
    let sh = &remote.shared;
    let frames = sh.buffer.load(Relaxed);
    let calls = sh.callbacks.load(Relaxed);
    let gap = sh.longest_gap_us.load(Relaxed) as f32 / 1000.0;
    let due = frames as f32 / rate as f32 * 1000.0;
    println!("the device asks for {frames} frames at a time ({due:.1} ms); asked {calls} times in {:.1} s", started.elapsed().as_secs_f32());
    println!("worst share of a deadline used: {:.0}%", worst * 100.0);
    println!("longest wait between two asks: {gap:.1} ms (one buffer is {due:.1} ms)");
    println!("the device says its sound comes out {:.1} ms after each ask", sh.out_latency_us.load(Relaxed) as f64 / 1000.0);
    println!("loudest sample computed: {peak:.2} (so the mixer really ran); limiter held back {} samples", sh.limiter_hits.load(Relaxed));
    let faults = (0..engine::MAX_BLOCKS).filter(|i| sh.fault[*i].load(Relaxed) != 0).count();
    println!("blocks switched off by a guard: {faults}");
    let played = sh.pos.load(Relaxed);
    println!("playhead at frame {played}");
    drop(out);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
