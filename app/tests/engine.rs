//! The sound engine under the conditions that break engines: many blocks at
//! once, sliders moving all the time, and the whole mixer replaced while it
//! plays. No sound card is opened; the test calls the audio callback itself.

use serde_json::json;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;
use superjam_app::engine::{self, Msg};

const RATE: u32 = 48000;
const BUF: usize = 256;

fn session(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("superjam-engine-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Rig {
    ctx: sj::ctx::Ctx,
}

impl Rig {
    fn new(name: &str) -> Self {
        Self { ctx: sj::ctx::Ctx::new(sj::session::Session::open(Some(session(name))).unwrap()) }
    }
    fn call(&mut self, tool: &str, args: serde_json::Value) {
        let out = sj::tools::call(&mut self.ctx, tool, &args, Some("agent".into()));
        assert!(!out.is_error, "{tool}: {}", out.text);
    }
    fn mix(&mut self) -> Box<render::mix::Mix> {
        let st = self.ctx.session.load().unwrap();
        let loops = self.ctx.loops(&st).unwrap();
        let setup = self.ctx.setup(&st).unwrap();
        Box::new(render::mix::Mix::new(loops, &setup).unwrap())
    }
}

/// Largest step between neighbouring samples, the mark a click leaves.
fn worst_step(x: &[f32]) -> f32 {
    x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

#[test]
fn six_blocks_with_moving_sliders_and_swaps() {
    let mut rig = Rig::new("six");
    for r in ["transient-shaper", "body-lift", "glue-compress", "tape-juice", "amp-crunch", "room", "air"] {
        rig.call("create_block", json!({ "recipe": r }));
    }
    let st = rig.ctx.session.load().unwrap();
    let places: Vec<(u8, u8)> = render::sources::TARGETS
        .iter()
        .enumerate()
        .flat_map(|(c, t)| (0..st.chains.get(*t).map(|v| v.len()).unwrap_or(0)).map(move |b| (c as u8, b as u8)))
        .collect();
    assert!(places.len() >= 6, "only {} blocks installed", places.len());

    let (mut core, mut remote) = engine::new(RATE);
    remote.send(Msg::Swap(rig.mix())).ok().unwrap();
    remote.send(Msg::Play(true)).ok().unwrap();

    let seconds = 24.0;
    let callbacks = (seconds * RATE as f32 / BUF as f32) as usize;
    let mut buf = vec![0.0f32; BUF * 2];
    let mut left = Vec::with_capacity(callbacks * BUF);
    let (mut worst, mut total) = (0.0f64, 0.0f64);
    let deadline = BUF as f64 / RATE as f64;
    let mut swaps = 0;
    let mut spare = Some(rig.mix());
    for k in 0..callbacks {
        // Every slider moves on every callback, as if dragged.
        let t = k as f32 * BUF as f32 / RATE as f32;
        for (i, (c, b)) in places.iter().enumerate() {
            let v = (t * (0.7 + 0.31 * i as f32)).sin();
            let _ = remote.send(Msg::Slider { chain: *c, block: *b, value: v });
        }
        // A new mixer every two seconds, as when an agent changes a block.
        if k > 0 && k % (2 * RATE as usize / BUF) == 0 {
            if let Some(m) = spare.take() {
                remote.send(Msg::Swap(m)).ok().unwrap();
                swaps += 1;
            }
        }
        let started = Instant::now();
        core.fill(&mut buf, 2);
        let dt = started.elapsed().as_secs_f64();
        // Building the next mixer happens off the audio thread; do it here,
        // outside the timed part.
        if spare.is_none() {
            remote.empty_trash();
            spare = Some(rig.mix());
        }
        worst = worst.max(dt);
        total += dt;
        assert!(buf.iter().all(|x| x.is_finite()), "a broken sample came out at callback {k}");
        left.extend(buf.chunks(2).map(|f| f[0]));
    }
    remote.empty_trash();
    let peak = left.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    let step = worst_step(&left);
    let mean = total / callbacks as f64 / deadline;
    println!(
        "{} blocks, {swaps} swaps, {seconds} s: mean {:.1}% of the deadline, worst {:.1}%, peak {:.2}, largest step {:.3}, limiter held back {} samples",
        places.len(),
        mean * 100.0,
        worst / deadline * 100.0,
        peak,
        step,
        remote.shared.limiter_hits.load(Relaxed)
    );
    for i in 0..places.len() {
        assert_eq!(remote.shared.fault[i].load(Relaxed), 0, "block {i} was switched off by a guard");
    }
    assert!(swaps >= 10);
    assert!(peak > 0.05 && peak <= 1.0, "peak {peak}");
    assert!(mean < 0.25, "the engine uses {:.0}% of its time on average", mean * 100.0);

    // The same music with nothing moving and no swaps is the reference for
    // how large a step ordinary drum hits make. Swaps and slider moves must
    // not add clicks beyond that.
    let (mut core, mut remote) = engine::new(RATE);
    remote.send(Msg::Swap(rig.mix())).ok().unwrap();
    remote.send(Msg::Play(true)).ok().unwrap();
    let mut calm = Vec::with_capacity(callbacks * BUF);
    for _ in 0..callbacks {
        core.fill(&mut buf, 2);
        calm.extend(buf.chunks(2).map(|f| f[0]));
    }
    let calm_step = worst_step(&calm);
    println!("largest step with nothing moving: {calm_step:.3}");
    assert!(step < calm_step * 1.6 + 0.05, "moving sliders and swapping made a click: {step} against {calm_step}");
}

#[test]
fn stop_and_start_do_not_click() {
    let mut rig = Rig::new("stop");
    rig.call("create_block", json!({ "recipe": "tape-juice" }));
    let (mut core, mut remote) = engine::new(RATE);
    remote.send(Msg::Swap(rig.mix())).ok().unwrap();
    remote.send(Msg::Play(true)).ok().unwrap();
    let mut buf = vec![0.0f32; BUF * 2];
    let mut out = Vec::new();
    for k in 0..600 {
        if k % 40 == 20 {
            remote.send(Msg::Play(false)).ok().unwrap();
        }
        if k % 40 == 0 && k > 0 {
            remote.send(Msg::Play(true)).ok().unwrap();
        }
        core.fill(&mut buf, 2);
        out.extend(buf.chunks(2).map(|f| f[0]));
    }
    // While stopped the output is exactly silent.
    let stopped = &out[30 * BUF..39 * BUF];
    assert!(stopped.iter().all(|x| *x == 0.0));
    // The loudest step is no larger than the music's own.
    let (mut core, mut remote) = engine::new(RATE);
    remote.send(Msg::Swap(rig.mix())).ok().unwrap();
    remote.send(Msg::Play(true)).ok().unwrap();
    let mut calm = Vec::new();
    for _ in 0..600 {
        core.fill(&mut buf, 2);
        calm.extend(buf.chunks(2).map(|f| f[0]));
    }
    assert!(worst_step(&out) <= worst_step(&calm) * 1.2 + 0.02, "{} against {}", worst_step(&out), worst_step(&calm));
}

/// A microphone fixed at 44100 Hz still comes in at the right pitch and level.
#[test]
fn input_at_another_rate_is_converted() {
    use superjam_app::engine::Resampler;
    for (from, to) in [(44100u32, 48000u32), (24000, 48000), (96000, 48000)] {
        let mut r = Resampler::new(from, to);
        let mut out = Vec::new();
        for n in 0..from {
            let x = (2.0 * std::f32::consts::PI * 440.0 * n as f32 / from as f32).sin();
            r.push(x, |y| out.push(y));
        }
        assert!((out.len() as i64 - to as i64).abs() <= 2, "{from} to {to}: one second in gave {} samples", out.len());
        let body = &out[200..];
        // Pitch: rising zero crossings in the remaining part of the second.
        let ups = body.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32;
        let hz = ups / (body.len() as f32 / to as f32);
        assert!((hz - 440.0).abs() < 2.0, "{from} to {to}: pitch came out at {hz} Hz");
        let peak = body.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!((peak - 1.0).abs() < 0.03, "{from} to {to}: level came out at {peak}");
        // No clicks: a 440 Hz sine never jumps by more than its steepest slope allows.
        let steepest = 2.0 * std::f32::consts::PI * 440.0 / to as f32;
        let jump = body.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        assert!(jump < steepest * 1.2, "{from} to {to}: a jump of {jump} (slope allows {steepest})");
    }
}

/// Jumping around while it plays, and two new mixers arriving right after one
/// another, are the two places an engine most easily cuts the sound mid-wave.
#[test]
fn jumps_and_back_to_back_swaps_do_not_click() {
    let mut rig = Rig::new("jumps");
    rig.call("create_block", json!({ "recipe": "tape-juice" }));
    rig.call("create_block", json!({ "recipe": "room" }));
    let (mut core, mut remote) = engine::new(RATE);
    remote.send(Msg::Swap(rig.mix())).ok().unwrap();
    remote.send(Msg::Play(true)).ok().unwrap();
    let mut buf = vec![0.0f32; BUF * 2];
    let mut out = Vec::new();
    let frames = {
        let st = rig.ctx.session.load().unwrap();
        rig.ctx.loops(&st).unwrap().frames
    };
    let mut landed = 0;
    for k in 0..1500usize {
        if k % 40 == 10 {
            let to = (k * 7919 * 131) % frames;
            remote.send(Msg::Seek(to)).ok().unwrap();
            // Well after both fades (8 ms each) the playhead is where it was sent.
            for _ in 0..8 {
                core.fill(&mut buf, 2);
                out.extend(buf.chunks(2).map(|f| f[0]));
            }
            let pos = remote.shared.pos.load(Relaxed);
            let ahead = (pos + frames - to) % frames;
            assert!(ahead <= 8 * BUF, "sent to {to}, found at {pos}");
            landed += 1;
        }
        if k % 55 == 30 {
            // The second arrives while the first is still fading in.
            remote.send(Msg::Swap(rig.mix())).ok().unwrap();
            core.fill(&mut buf, 2);
            out.extend(buf.chunks(2).map(|f| f[0]));
            remote.send(Msg::Swap(rig.mix())).ok().unwrap();
        }
        core.fill(&mut buf, 2);
        out.extend(buf.chunks(2).map(|f| f[0]));
        remote.empty_trash();
    }
    assert!(landed > 30);
    let (mut core, mut remote) = engine::new(RATE);
    remote.send(Msg::Swap(rig.mix())).ok().unwrap();
    remote.send(Msg::Play(true)).ok().unwrap();
    let mut calm = Vec::new();
    for _ in 0..(frames / BUF + 2) * 2 {
        core.fill(&mut buf, 2);
        calm.extend(buf.chunks(2).map(|f| f[0]));
    }
    let (step, calm_step) = (worst_step(&out), worst_step(&calm));
    println!("{landed} jumps: largest step {step:.3}, with nothing happening {calm_step:.3}");
    assert!(step <= calm_step * 1.2 + 0.02, "a jump or a swap made a click: {step} against {calm_step}");
    assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
}

/// A note the editor sends is heard at once, also while the song is stopped, and then the engine is quiet again.
#[test]
fn a_preview_note_plays_while_stopped() {
    let (mut core, mut remote) = engine::new(RATE);
    let n = 2000;
    remote.send(Msg::Preview(Box::new(engine::Voice { l: vec![0.25; n], r: vec![0.5; n] }))).ok().unwrap();
    let mut out = vec![0f32; BUF * 2];
    let mut heard = Vec::new();
    for _ in 0..(n / BUF + 4) {
        core.fill(&mut out, 2);
        heard.extend(out.chunks(2).map(|f| (f[0], f[1])));
    }
    assert_eq!(heard[0], (0.25, 0.5), "heard in the first buffer");
    assert_eq!(heard.iter().filter(|(l, _)| *l != 0.0).count(), n);
    assert_eq!(*heard.last().unwrap(), (0.0, 0.0));
    remote.empty_trash();
}

/// A free track muted, brought back and turned down through `Msg::FreeGains` is heard in the very next buffer,
/// without waiting for a new mixer.
#[test]
fn free_track_gains_are_heard_within_one_buffer() {
    use render::mix::{FreeStem, Mix, Packed, Setup};
    use std::sync::Arc;
    let frames = RATE as usize * 4;
    let tone: Vec<f32> = (0..frames).map(|i| (i as f32 * 0.05).sin() * 0.25).collect();
    let st = kit::Stem { l: tone.clone(), r: tone.clone() };
    let mut tracks = vec![kit::Stem::default(); render::sources::SOURCES.len()];
    tracks.push(st.clone());
    let loops = Arc::new(render::sources::Loops { rate: RATE, frames, bpm: 120.0, beats: 8.0, tracks, about: String::new() });
    let mut mix = Mix::new(loops, &Setup::default()).unwrap();
    let stem = FreeStem { id: "t1".into(), bus: false, level_db: 0.0, pan: 0.0, level_moves: false, pan_moves: false, heard: true, sound: Packed::pack(&st, &[(0, frames)], |_| 1.0) };
    mix.set_free(Arc::new(vec![stem]));
    let (mut core, mut remote) = engine::new(RATE);
    remote.send(Msg::Swap(Box::new(mix))).ok().unwrap();
    remote.send(Msg::Play(true)).ok().unwrap();
    let mut buf = vec![0.0f32; BUF * 2];
    let rms = |b: &[f32]| (b.iter().map(|x| x * x).sum::<f32>() / b.len() as f32).sqrt();
    for _ in 0..20 {
        core.fill(&mut buf, 2);
    }
    let on = rms(&buf);
    assert!(on > 0.1, "{on}");
    let mut g = [[0.0f32; 2]; engine::MAX_FREE];
    remote.send(Msg::FreeGains(g)).ok().unwrap();
    core.fill(&mut buf, 2);
    // It slides down over about 3 ms (no click), then is silent for the rest of the buffer.
    assert!(rms(&buf[BUF + 64..]) < 1e-3, "muted, still {}", rms(&buf[BUF + 64..]));
    assert!(worst_step(&buf.chunks(2).map(|f| f[0]).collect::<Vec<_>>()) < 0.02);
    g[0] = [0.5, 0.5];
    remote.send(Msg::FreeGains(g)).ok().unwrap();
    core.fill(&mut buf, 2);
    assert!((rms(&buf[BUF + 64..]) - on * 0.5).abs() < on * 0.05, "half: {} against {on}", rms(&buf[BUF + 64..]));
}

/// A mixer playing `tone` as the song's free sum, `ready` frames of it made.
fn tone_mix(tone: &[f32], ready: usize, fixed: bool) -> render::mix::Mix {
    use std::sync::Arc;
    let frames = tone.len();
    let st = kit::Stem { l: tone.to_vec(), r: tone.to_vec() };
    let mut tracks = vec![kit::Stem::default(); render::sources::SOURCES.len()];
    tracks.push(st);
    let loops = Arc::new(render::sources::Loops { rate: RATE, frames, bpm: 120.0, beats: 8.0, tracks, about: String::new() });
    let mut m = render::mix::Mix::new_partial(loops, &render::mix::Setup::default(), ready).unwrap();
    m.limit = false;
    m.fixed = fixed;
    m
}

#[test]
fn the_saved_mix_hands_over_to_the_tracks_at_the_same_sample() {
    let frames = RATE as usize * 4;
    let tone: Vec<f32> = (0..frames).map(|i| (i as f32 * 0.013).sin() * 0.3).collect();
    let (mut core, mut remote) = engine::new(RATE);
    remote.send(Msg::Swap(Box::new(tone_mix(&tone, frames, true)))).ok().unwrap();
    remote.send(Msg::Play(true)).ok().unwrap();
    let mut buf = vec![0.0f32; BUF * 2];
    // Past the start-up fade.
    for _ in 0..40 {
        core.fill(&mut buf, 2);
    }
    let mut out = Vec::new();
    let start = remote.shared.pos.load(Relaxed);
    for k in 0..40 {
        if k == 5 {
            remote.send(Msg::Swap(Box::new(tone_mix(&tone, frames, false)))).ok().unwrap();
        }
        core.fill(&mut buf, 2);
        out.extend(buf.chunks(2).map(|f| f[0]));
    }
    // The same sound sample for sample, before, during and after the change.
    for (i, v) in out.iter().enumerate() {
        let want = tone[(start + i) % frames];
        assert!((v - want).abs() < 1e-4, "frame {i}: {v} against {want}");
    }
}

#[test]
fn playing_past_what_is_made_waits_there_and_goes_on_when_it_is_made() {
    let frames = RATE as usize * 4;
    let tone: Vec<f32> = (0..frames).map(|i| (i as f32 * 0.013).sin() * 0.3).collect();
    let ready = RATE as usize / 2;
    let (mut core, mut remote) = engine::new(RATE);
    remote.send(Msg::Swap(Box::new(tone_mix(&tone, ready, false)))).ok().unwrap();
    remote.send(Msg::Play(true)).ok().unwrap();
    let mut buf = vec![0.0f32; BUF * 2];
    for _ in 0..(ready / BUF + 10) {
        core.fill(&mut buf, 2);
    }
    assert!(remote.shared.waiting.load(Relaxed), "it should say it waits");
    let at = remote.shared.pos.load(Relaxed);
    assert_eq!(at, ready, "it waits at the end of what is made");
    assert!(buf.iter().all(|v| v.abs() < 1e-6), "silence while waiting, no noise");
    remote.send(Msg::Swap(Box::new(tone_mix(&tone, frames, false)))).ok().unwrap();
    let mut out = Vec::new();
    for _ in 0..40 {
        core.fill(&mut buf, 2);
        out.extend(buf.chunks(2).map(|f| f[0]));
    }
    assert!(!remote.shared.waiting.load(Relaxed));
    assert!(remote.shared.pos.load(Relaxed) > ready);
    // It goes on from where it waited (faded in, so no click), not from somewhere else.
    let tail = &out[out.len() - BUF..];
    let p = remote.shared.pos.load(Relaxed);
    for (i, v) in tail.iter().enumerate() {
        let want = tone[p - BUF + i];
        assert!((v - want).abs() < 1e-3, "frame {i}: {v} against {want}");
    }
    assert!(worst_step(&out) < 0.05);
}
