//! The promises the host makes about any block, whatever its code does:
//! slider at zero is the untouched sound, slider moves never click, and a
//! block that misbehaves is switched off instead of reaching the speakers.

use pedal::block::{BlockDef, BlockRt, Fault};
use pedal::manifest::Manifest;

const RATE: u32 = 48000;

fn block(name: &str, code: &str, manifest: &str) -> BlockDef {
    // Tests run side by side and several build the same small program: each build gets a folder of its own,
    // or one test can read the file while another is rewriting it.
    static BUILDS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nth = BUILDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("superjam-pedal-test-{}-{name}-{nth}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let c = pedal::faust::compile(code, name, &dir).unwrap_or_else(|e| panic!("{name} did not compile: {}", e.message));
    let m: Manifest = serde_json::from_str(manifest).unwrap();
    BlockDef::from_parts(m, &c).unwrap()
}

fn gain() -> BlockDef {
    block(
        "gain",
        r#"import("stdfaust.lib");
process = _ * (hslider("gain_db", 0, -24, 24, 0.1) : ba.db2linear);"#,
        r#"{"id":"gain","name":"Gain","description":"Louder or quieter.","target":"kick","match_loudness":false,
            "slider":{"bipolar":true},"params":[{"param":"gain_db","points":[[-1,-12],[0,0],[1,12]]}]}"#,
    )
}

fn tone(seconds: f32) -> Vec<f32> {
    (0..(seconds * RATE as f32) as usize).map(|i| 0.4 * (i as f32 * 220.0 * std::f32::consts::TAU / RATE as f32).sin()).collect()
}

fn run(rt: &mut BlockRt, x: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(x.len());
    for chunk in x.chunks(256) {
        let mut l = chunk.to_vec();
        let mut r = chunk.to_vec();
        rt.process(&mut l, &mut r);
        out.extend(l);
    }
    out
}

fn worst_step(x: &[f32]) -> f32 {
    x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

#[test]
fn slider_at_zero_is_the_untouched_sound() {
    let def = gain();
    let mut rt = BlockRt::new(&def, RATE, true).unwrap();
    rt.set_slider(0.0);
    rt.snap();
    let x = tone(0.5);
    let y = run(&mut rt, &x);
    assert!(x.iter().zip(&y).all(|(a, b)| a.to_bits() == b.to_bits()), "slider 0 changed the samples");

    // Coming back to zero from somewhere else ends in the same place.
    rt.set_slider(0.8);
    run(&mut rt, &x);
    rt.set_slider(0.0);
    run(&mut rt, &tone(0.3));
    let y = run(&mut rt, &x);
    assert!(x.iter().zip(&y).all(|(a, b)| a.to_bits() == b.to_bits()), "returning to 0 did not restore the untouched sound");
    assert!(rt.fault.is_none());
}

#[test]
fn the_slider_does_what_the_manifest_says() {
    let def = gain();
    let x = tone(1.0);
    let level = |v: f32| {
        let mut rt = BlockRt::new(&def, RATE, true).unwrap();
        rt.set_slider(v);
        rt.snap();
        let y = run(&mut rt, &x);
        let tail = &y[y.len() / 2..];
        20.0 * (tail.iter().map(|s| s * s).sum::<f32>() / tail.len() as f32).sqrt().log10()
    };
    let base = level(0.0);
    for (v, want) in [(-1.0, -12.0), (-0.5, -6.0), (0.5, 6.0), (1.0, 12.0)] {
        let got = level(v) - base;
        assert!((got - want).abs() < 0.2, "slider {v}: {got:.2} dB, wanted {want}");
    }
}

#[test]
fn a_jumping_slider_does_not_click() {
    let def = gain();
    let mut rt = BlockRt::new(&def, RATE, true).unwrap();
    rt.set_slider(-1.0);
    rt.snap();
    let x = tone(2.0);
    let mut out = Vec::new();
    for (k, chunk) in x.chunks(256).enumerate() {
        // The worst a person or an agent can do: end to end, many times a second.
        if k % 12 == 0 {
            rt.set_slider(if (k / 12) % 3 == 0 { 1.0 } else if (k / 12) % 3 == 1 { 0.0 } else { -1.0 });
        }
        let mut l = chunk.to_vec();
        let mut r = chunk.to_vec();
        rt.process(&mut l, &mut r);
        out.extend(l);
    }
    // A 220 Hz tone at the loudest setting steps 0.046 between samples.
    let loudest = 0.4 * 3.98 * (220.0 * std::f32::consts::TAU / RATE as f32);
    assert!(worst_step(&out) < loudest * 1.5, "largest step {} against {} for the plain tone", worst_step(&out), loudest);
}

#[test]
fn the_same_input_gives_the_same_output() {
    let def = block(
        "comp",
        r#"import("stdfaust.lib");
process = co.compressor_mono(4, hslider("thresh", -20, -40, 0, 0.1), 0.005, 0.1);"#,
        r#"{"id":"comp","name":"C","description":"x","target":"kick","match_loudness":false,
            "slider":{"bipolar":false},"params":[{"param":"thresh","points":[[0,0],[1,-30]]}]}"#,
    );
    let x = tone(0.7);
    let once = |def: &BlockDef| {
        let mut rt = BlockRt::new(def, RATE, true).unwrap();
        rt.set_slider(0.7);
        rt.snap();
        run(&mut rt, &x)
    };
    let (a, b) = (once(&def), once(&def));
    assert!(a.iter().zip(&b).all(|(p, q)| p.to_bits() == q.to_bits()));
}

#[test]
fn values_that_are_not_numbers_never_come_out() {
    let def = block(
        "divide",
        r#"process = _ / hslider("d", 1, 0, 1, 0.001);"#,
        r#"{"id":"divide","name":"D","description":"x","target":"kick","match_loudness":false,
            "slider":{"bipolar":false},"params":[{"param":"d","points":[[0,1],[1,0]]}]}"#,
    );
    let mut rt = BlockRt::new(&def, RATE, true).unwrap();
    rt.set_slider(1.0);
    rt.snap();
    let x = tone(0.5);
    let y = run(&mut rt, &x);
    assert_eq!(rt.fault, Some(Fault::NotANumber));
    assert!(y.iter().all(|s| s.is_finite()), "a value that is not a number reached the output");
    assert!(y.iter().all(|s| s.abs() <= 1.0), "the output blew up before the guard caught it");
    // After the guard trips, the sound passes untouched.
    let z = run(&mut rt, &x);
    assert!(x.iter().zip(&z).all(|(a, b)| a.to_bits() == b.to_bits()));
}

#[test]
fn a_crash_in_the_code_switches_the_block_off() {
    let def = block(
        "crash",
        r#"process = _ <: _, (int(_ * 1000) % int(hslider("m", 3, 0, 4, 1)) : float : *(0.00001)) :> _;"#,
        r#"{"id":"crash","name":"X","description":"x","target":"kick","match_loudness":false,
            "slider":{"bipolar":false},"params":[{"param":"m","points":[[0,3],[1,0]]}]}"#,
    );
    let mut rt = BlockRt::new(&def, RATE, true).unwrap();
    rt.set_slider(1.0);
    rt.snap();
    let x = tone(0.5);
    let y = run(&mut rt, &x);
    assert_eq!(rt.fault, Some(Fault::Trap), "dividing a whole number by zero should crash the block's code");
    assert!(y.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    let z = run(&mut rt, &x);
    assert!(x.iter().zip(&z).all(|(a, b)| a.to_bits() == b.to_bits()));
}

#[test]
fn a_block_that_is_too_slow_is_switched_off() {
    let def = gain();
    let mut rt = BlockRt::new(&def, RATE, true).unwrap();
    rt.set_slider(1.0);
    rt.snap();
    // No block can meet a budget of nothing.
    rt.budget = 0.0;
    let x = tone(0.5);
    run(&mut rt, &x);
    assert_eq!(rt.fault, Some(Fault::TooSlow));
    let z = run(&mut rt, &x);
    assert!(x.iter().zip(&z).all(|(a, b)| a.to_bits() == b.to_bits()));
}

/// A tiny hand-made program whose `compute` never returns. Faust cannot write
/// one, but nothing else stops a broken or hostile module from doing it.
fn never_returns() -> Vec<u8> {
    let mut w: Vec<u8> = vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
    // types: (i32,i32), (i32,i32,i32,i32), (i32,i32,f32), all returning nothing
    w.extend([0x01, 0x13, 0x03, 0x60, 0x02, 0x7f, 0x7f, 0x00, 0x60, 0x04, 0x7f, 0x7f, 0x7f, 0x7f, 0x00, 0x60, 0x03, 0x7f, 0x7f, 0x7d, 0x00]);
    // three functions of those types, one page of memory
    w.extend([0x03, 0x04, 0x03, 0x00, 0x01, 0x02]);
    w.extend([0x05, 0x03, 0x01, 0x00, 0x01]);
    // exports: memory, init, compute, setParamValue
    w.extend([0x07, 0x2b, 0x04]);
    w.extend([0x06]);
    w.extend(b"memory");
    w.extend([0x02, 0x00, 0x04]);
    w.extend(b"init");
    w.extend([0x00, 0x00, 0x07]);
    w.extend(b"compute");
    w.extend([0x00, 0x01, 0x0d]);
    w.extend(b"setParamValue");
    w.extend([0x00, 0x02]);
    // bodies: init does nothing, compute loops forever, setParamValue does nothing
    w.extend([0x0a, 0x0f, 0x03, 0x02, 0x00, 0x0b, 0x07, 0x00, 0x03, 0x40, 0x0c, 0x00, 0x0b, 0x0b, 0x02, 0x00, 0x0b]);
    w
}

#[test]
fn a_program_that_never_returns_is_stopped() {
    let json = r#"{"name":"hang","inputs":1,"outputs":1,"size":8,"ui":[],"meta":[]}"#;
    let module = pedal::DspModule::load(&never_returns(), json).expect("the hand-made module loads");
    let mut dsp = pedal::Dsp::new(&module, 48000).expect("it starts");
    dsp.set_ticks(pedal::host::LIVE_TICKS);
    let x = vec![0.1f32; 64];
    let mut y = vec![0.0f32; 64];
    let t = std::time::Instant::now();
    let ok = dsp.process(&[&x[..]], &mut [&mut y[..]]);
    let took = t.elapsed().as_secs_f32();
    println!("stopped after {:.0} ms", took * 1000.0);
    assert!(!ok, "a program that never returns must be reported as crashed");
    assert!(took < 1.0, "it must be stopped within a second in front of a sound card, took {took} s");
}

#[test]
fn a_control_that_points_outside_the_program_is_refused() {
    let json = r#"{"name":"bad","inputs":1,"outputs":1,"size":8,"ui":[{"type":"vgroup","label":"bad","items":[{"type":"hslider","label":"g","shortname":"g","address":"/bad/g","index":4096,"init":0,"min":0,"max":1,"step":0.01}]}],"meta":[]}"#;
    let r = pedal::DspModule::load(&never_returns(), json);
    assert!(r.is_err(), "a control placed outside the program's state must be refused");
}
