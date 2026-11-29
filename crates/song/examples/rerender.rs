//! How long a song takes to render, whole and piece by piece, and to re-render after
//! a change. Reads the song folder only; writes nothing.
//!
//!   cargo run --release -p song --example rerender -- "<folder with song.json>"
//!   cargo run --release -p song --example rerender -- --tails
//!
//! `--tails` measures how long the drum kit and the instruments ring after a hit or a
//! note ends (what `render::PIECE_TAIL_S` is set from).

use song::perform::perform;
use song::render::{StemCache, stems, stems_cached};
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let arg = std::env::args().nth(1).unwrap_or_else(|| {
        let home = std::env::var("HOME").unwrap();
        format!("{home}/Library/Application Support/superjam/songs/bossa/session-v2")
    });
    if arg == "--tails" {
        return tails();
    }
    let dir = std::path::PathBuf::from(&arg);
    let song = song::store::load(&dir)?.ok_or_else(|| anyhow::anyhow!("no song in {}", dir.display()))?;
    let rate = render::RATE;
    let perf = perform(&song)?;
    println!("'{}': {} places in the order, {:.1} s long", song.title, perf.placed.len(), perf.total_s);

    let t = Instant::now();
    let whole = stems(&song, &perf, rate)?;
    println!("stems() (whole song at once):           {:.2} s", t.elapsed().as_secs_f64());

    let mut cache = StemCache::default();
    let t = Instant::now();
    let first = stems_cached(&song, &perf, rate, &mut cache)?;
    println!("stems_cached, first render:            {:.2} s  ({} pieces, {:.0} MB held)", t.elapsed().as_secs_f64(), cache.renders, cache.bytes() as f64 / 1e6);
    assert_eq!(first.len(), whole.len());
    assert_eq!(first[0].l.len(), whole[0].l.len());

    let t = Instant::now();
    let p = perform(&song)?;
    stems_cached(&song, &p, rate, &mut cache)?;
    println!("same song again (perform + assemble):  {:.2} s  ({} rendered)", t.elapsed().as_secs_f64(), cache.last_rendered.len());

    // One section's groove changed.
    let mut changed = song.clone();
    let id = changed.sections.iter().filter(|s| s.drums.is_some()).map(|s| s.id.clone()).find(|id| id == "chorus").or_else(|| changed.sections.iter().find(|s| s.drums.is_some()).map(|s| s.id.clone())).unwrap();
    let sec = changed.sections.iter_mut().find(|s| s.id == id).unwrap();
    let d = sec.drums.as_mut().unwrap();
    let other = song.sections.iter().filter_map(|s| s.drums.as_ref()?.groove.clone()).find(|g| Some(g) != d.groove.as_ref());
    match other {
        Some(g) => d.groove = Some(g),
        None => d.intensity = (d.intensity + 0.3).min(1.0),
    }
    let t = Instant::now();
    let p = perform(&changed)?;
    stems_cached(&changed, &p, rate, &mut cache)?;
    println!("'{id}' groove changed:                 {:.2} s  rendered {:?}", t.elapsed().as_secs_f64(), cache.last_rendered);

    // One section taken out of the order (from the middle, then the last one).
    for pick in ["middle", "last"] {
        let mut less = song.clone();
        let k = if pick == "middle" { less.order.len() / 2 } else { less.order.len() - 1 };
        let gone = less.order.remove(k);
        let t = Instant::now();
        let p = perform(&less)?;
        stems_cached(&less, &p, rate, &mut cache)?;
        println!("'{gone}' removed ({pick}):            {:.2} s  rendered {} pieces {:?}", t.elapsed().as_secs_f64(), cache.last_rendered.len(), cache.last_rendered);
    }
    println!("cache: {} pieces, {:.0} MB, {} rendered, {} reused", cache.len(), cache.bytes() as f64 / 1e6, cache.renders, cache.hits);
    Ok(())
}

/// Seconds after the sound's start (drums) or end (notes) until the stem stays under -90 dBFS.
fn ring(st: &kit::Stem, rate: u32, from_s: f64, db: f32) -> f64 {
    let thr = 10f32.powf(db / 20.0);
    let last = st.l.iter().zip(&st.r).rposition(|(l, r)| l.abs() > thr || r.abs() > thr).unwrap_or(0);
    last as f64 / rate as f64 - from_s
}

fn tails() -> anyhow::Result<()> {
    let rate = render::RATE;
    let kit = song::render::kit()?;
    let mut worst = (0.0, String::new());
    for key in 26..=66u8 {
        let m = kit.render_straight(&[kit::TimedHit { time_s: 0.0, key, vel: 127 }], 30.0, rate, 1)?;
        for (bus, st) in &m {
            // To the end of the sample: under -140 dB is silence (what a piece keeps).
            let r = ring(st, rate, 0.0, -140.0);
            if r > worst.0 {
                worst = (r, format!("drum key {key} on {bus}"));
            }
        }
    }
    println!("drums: longest {:.2} s until silence ({})", worst.0, worst.1);
    for name in ["bass", "keys", "organ", "guitar", "lead", "acoustic-guitar", "nylon-guitar", "voice"] {
        let i = inst::load(name)?;
        let (lo, hi) = i.range();
        let mut w: f64 = 0.0;
        for key in [lo, (lo + hi) / 2, hi] {
            let st = i.render(&[inst::Note { start_s: 0.0, dur_s: 1.0, key, vel: 127 }], rate, 12.0, 1);
            w = w.max(ring(&st, rate, 1.0, -140.0));
        }
        println!("{name}: rings {w:.2} s after the note ends");
    }
    Ok(())
}
