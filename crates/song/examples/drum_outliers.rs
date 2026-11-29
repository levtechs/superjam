//! Counts drum hits that stick out in a song's performance: a hit at least
//! twice its lane's median velocity in that section, or more than 35 ms off the
//! sixteenth grid on a lane whose median distance is under 20 ms. Also prints
//! each lane's median timing spread, and (with `--raw`) the same counts on the
//! recorded bars the sections were cut from. Never plays anything.
//!
//! cargo run -q -p song --example drum_outliers -- SONG_DIR [--list] [--clips OUT_DIR TAG]
//!
//! A lane is a drum class (kick, snare and rim, hat, ride, tom, crash, pedal).
//! Sparse lanes (under 4 hits in a section: crashes, a few toms) are compared
//! with the median of every hit in the section instead.

use band::pattern::Inst;
use std::collections::BTreeMap;

fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn lane(k: u8) -> &'static str {
    Inst::of(k).map(|i| i.name()).unwrap_or("other")
}

/// (loud, off-grid) outliers among one section's hits (beat, key, vel).
fn count(hs: &[(f64, u8, u8)], tempo: f64) -> (usize, usize) {
    let ms = 60_000.0 / tempo;
    let mut vels: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    let mut offs: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for (b, k, v) in hs {
        vels.entry(lane(*k)).or_default().push(*v as f64);
        offs.entry(lane(*k)).or_default().push(((b * 4.0 - (b * 4.0).round()) / 4.0 * ms).abs());
    }
    let mut all: Vec<f64> = hs.iter().map(|h| h.2 as f64).collect();
    let all_med = median(&mut all);
    let med_v: BTreeMap<&str, f64> = vels.iter_mut().map(|(k, v)| (*k, if v.len() >= 4 { median(v) } else { all_med })).collect();
    let med_t: BTreeMap<&str, f64> = offs.iter_mut().map(|(k, v)| (*k, median(v))).collect();
    let mut c = (0, 0);
    for (b, k, v) in hs {
        let off = (b * 4.0 - (b * 4.0).round()) / 4.0 * ms;
        c.0 += (*v as f64 >= 2.0 * med_v[lane(*k)]) as usize;
        c.1 += (off.abs() > 35.0 && med_t[lane(*k)] < 20.0) as usize;
    }
    c
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&args[0]);
    let list = args.iter().any(|a| a == "--list");
    let song = song::store::load(&dir)?.expect("a song");
    let perf = song::perform::perform(&song)?;
    let mut by_sec: BTreeMap<usize, Vec<(f64, u8, u8)>> = BTreeMap::new();
    for (i, b, k, v) in &perf.drum_beats {
        by_sec.entry(*i).or_default().push((*b, *k, *v));
    }
    if let Some(p) = args.iter().position(|a| a == "--dump") {
        let mut s = String::new();
        for (i, b, k, v) in &perf.drum_beats {
            s += &format!("{} {} {b:.4} {k} {v}\n", perf.placed[*i].id, perf.placed[*i].tempo);
        }
        std::fs::write(&args[p + 1], s)?;
    }
    let (mut tot, mut tv, mut tt) = (0usize, 0usize, 0usize);
    // lane -> (sum of medians, sections) of absolute ms off the grid
    let mut spread: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    println!("{:<10} {:>5} {:>5} {:>5}  lane medians (vel / ms off grid)", "section", "hits", "loud", "late");
    for pl in &perf.placed {
        let Some(hs) = by_sec.get(&pl.index) else { continue };
        let ms = 60_000.0 / pl.tempo;
        let qpb = pl.meter[0] as f64 * 4.0 / pl.meter[1] as f64;
        let mut vels: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
        let mut offs: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
        for (b, k, v) in hs {
            vels.entry(lane(*k)).or_default().push(*v as f64);
            offs.entry(lane(*k)).or_default().push(((b * 4.0 - (b * 4.0).round()) / 4.0 * ms).abs());
        }
        let mut all: Vec<f64> = hs.iter().map(|h| h.2 as f64).collect();
        let all_med = median(&mut all);
        let med_v: BTreeMap<&str, f64> = vels.iter_mut().map(|(k, v)| (*k, if v.len() >= 4 { median(v) } else { all_med })).collect();
        let med_t: BTreeMap<&str, f64> = offs.iter_mut().map(|(k, v)| (*k, median(v))).collect();
        let (mut nv, mut nt) = (0, 0);
        for (b, k, v) in hs {
            let l = lane(*k);
            let off = (b * 4.0 - (b * 4.0).round()) / 4.0 * ms;
            let loud = *v as f64 >= 2.0 * med_v[l];
            let late = off.abs() > 35.0 && med_t[l] < 20.0;
            nv += loud as usize;
            nt += late as usize;
            if list && (loud || late) {
                let bar = (b / qpb).floor();
                println!("    {} bar {} beat {:.2} key {} vel {} (lane median {:.0}) {:+.0} ms{}{}", pl.id, bar as i64 + 1, b - bar * qpb + 1.0, k, v, med_v[l], off, if loud { " LOUD" } else { "" }, if late { " OFF" } else { "" });
            }
        }
        for (l, v) in &med_t {
            if offs[l].len() >= 4 {
                spread.entry(l).or_default().push(*v);
            }
        }
        tot += hs.len();
        tv += nv;
        tt += nt;
        let lanes: Vec<String> = med_v.iter().map(|(l, v)| format!("{l} {v:.0}/{:.0}", med_t[l])).collect();
        println!("{:<10} {:>5} {:>5} {:>5}  {}", pl.id, hs.len(), nv, nt, lanes.join(", "));
    }
    let sp: Vec<String> = spread.iter_mut().map(|(l, v)| format!("{l} {:.1}", median(v))).collect();
    println!("TOTAL hits {tot} loud {tv} off-grid {tt} outliers {}", tv + tt);
    println!("SPREAD median ms off grid per lane: {}", sp.join(", "));

    if args.iter().any(|a| a == "--steps") {
        // The same section built step by step: the recorded bars alone, then
        // with the part's fills, then its edits, then the crash.
        println!("\nby step (loud/off): raw bars | +fills | +edits | +crash (= as played)");
        let mut sums = [(0usize, 0usize); 4];
        for (i, id) in song.order.iter().enumerate() {
            let sec = song.section(id).unwrap();
            let Some(d) = &sec.drums else { continue };
            let nth = song.order[..i].iter().filter(|x| *x == id).count();
            let next_other = song.order.get(i + 1).map(|n| n != id).unwrap_or(song.ending == "ring");
            let after_other = i > 0 && song.order[i - 1] != *id;
            let seed = song::perform::seed_for(song.seed, i, "drums");
            let mut row = Vec::new();
            for st in 0..4 {
                let mut q = d.clone();
                if st < 1 {
                    q.fill = "none".into();
                }
                if st < 2 {
                    q.edits.clear();
                }
                if st < 3 {
                    q.crash = false;
                }
                let (p, _) = song::perform::section_drums(&song, sec, &q, nth, next_other, after_other, seed)?;
                let hs: Vec<(f64, u8, u8)> = p.hits.iter().map(|h| (h.beat, h.key, h.vel)).collect();
                let c = count(&hs, sec.tempo);
                sums[st].0 += c.0;
                sums[st].1 += c.1;
                row.push(format!("{:>2}/{:<2}", c.0, c.1));
            }
            println!("{:<10} {}", id, row.join(" | "));
        }
        println!("{:<10} {}", "sum", sums.iter().map(|c| format!("{:>2}/{:<2}", c.0, c.1)).collect::<Vec<_>>().join(" | "));
    }

    if let Some(p) = args.iter().position(|a| a == "--clips") {
        let out = std::path::PathBuf::from(&args[p + 1]);
        let tag = &args[p + 2];
        let r = song::render::render_song(&song, &render::mix::Setup::default())?;
        let rate = render::RATE;
        let n = r.loops.tracks[0].l.len();
        let mut drums = kit::Stem { l: vec![0.0; n], r: vec![0.0; n] };
        for t in r.loops.tracks.iter().take(6) {
            for i in 0..n {
                drums.l[i] += t.l[i];
                drums.r[i] += t.r[i];
            }
        }
        for id in ["verse", "chorus"] {
            let Some(pl) = perf.placed.iter().find(|p| p.id == id) else { continue };
            let a = ((pl.start_s - 0.5).max(0.0) * rate as f64) as usize;
            let b = (((pl.start_s + pl.len_s + 1.0) * rate as f64) as usize).min(n);
            let cut = |s: &kit::Stem| kit::Stem { l: s.l[a..b].to_vec(), r: s.r[a..b].to_vec() };
            render::sources::write_wav(&out.join(format!("{id}-drums-{tag}.wav")), &cut(&drums), rate)?;
            render::sources::write_wav(&out.join(format!("{id}-mix-{tag}.wav")), &cut(&r.audio), rate)?;
        }
        println!("clips written to {}", out.display());
    }
    Ok(())
}
