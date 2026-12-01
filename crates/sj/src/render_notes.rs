//! What `render_song` says about a song's free tracks beyond each track's own meter: how much the safety
//! limiter took off, each bus's peak and loudness per section, the curves that moved and how far, and how
//! deep each duck went. Buses and ducks are measured by rendering the free tracks again with one thing changed
//! (a bus muted, the ducks off) and comparing, so these numbers are what was heard, not what was set.

use std::collections::BTreeMap;

use anyhow::Result;
use kit::Stem;
use serde_json::{json, Value};
use song::Song;
use song::Performance;

/// The song as it was just before the safety limiter (its soft clip worked backwards).
pub fn before_limiter(audio: &Stem) -> Stem {
    const KNEE: f32 = 0.89;
    let undo = |y: f32| -> f32 {
        let a = y.abs();
        if a <= KNEE {
            return y;
        }
        let u = ((a - KNEE) / (1.0 - KNEE)).min(0.999_999) as f64;
        let x = (KNEE as f64 + (1.0 - KNEE as f64) * u.atanh()) as f32;
        x.copysign(y)
    };
    Stem { l: audio.l.iter().map(|y| undo(*y)).collect(), r: audio.r.iter().map(|y| undo(*y)).collect() }
}

/// How far apart the sections are in loudness before and after the safety limiter, and the pair whose gap
/// the limiter closed the most. `secs` is (label, start_s, len_s). Returns a short text (empty when the
/// limiter took less than 0.5 dB of difference) and the numbers.
pub fn contrast(audio: &Stem, rate: u32, secs: &[(String, f64, f64)]) -> (String, Value) {
    let pre = before_limiter(audio);
    let lu = |s: &Stem, a: f64, l: f64| -> f32 {
        let a0 = (a * rate as f64).round() as usize;
        let a1 = ((a + l) * rate as f64).round() as usize;
        let v = song::balance::lufs_of(s, rate, a0, a1);
        if v.is_finite() { v } else { -120.0 }
    };
    let rows: Vec<(String, f32, f32)> = secs.iter().map(|(n, a, l)| (n.clone(), lu(&pre, *a, *l), lu(audio, *a, *l))).collect();
    let data = json!(rows.iter().map(|(n, b, a)| json!({"section": n, "before_limiter_lufs": b, "after_lufs": a})).collect::<Vec<_>>());
    let Some(top) = rows.iter().filter(|r| r.1 > -60.0).max_by(|x, y| x.1.total_cmp(&y.1)) else { return (String::new(), data) };
    let worst = rows
        .iter()
        .filter(|r| r.0 != top.0 && r.1 > -60.0 && top.1 - r.1 > 0.5)
        .map(|r| (r, (top.1 - r.1) - (top.2 - r.2)))
        .max_by(|x, y| x.1.total_cmp(&y.1));
    let Some((other, lost)) = worst else { return (String::new(), data) };
    if lost < 0.5 {
        return (String::new(), data);
    }
    let (most, _) = limiter(audio, rate);
    let pinned = if most > 4.4 { " (it was working at its limit, so the real difference is likely larger)" } else { "" };
    let text = format!(
        "\nContrast: {} is {:.1} dB louder than {} before the safety limiter, {:.1} dB after: the limiter took {:.1} dB of the difference{pinned}. To keep it, lower the master level (set_bus master level_db) by about {:.0} dB so the limiter lets go, or bring the loudest tracks in {} down rather than the rest up.\n",
        top.0,
        top.1 - other.1,
        other.0,
        top.2 - other.2,
        lost,
        most.max(lost).max(1.0).ceil(),
        top.0
    );
    (text, data)
}

/// The safety limiter at the very end is a soft clip that remembers nothing, so the level before it can be
/// worked out from the level after it. Returns the most it took off (dB) and for how long it took off more
/// than half a dB (seconds).
pub fn limiter(audio: &Stem, rate: u32) -> (f32, f64) {
    const KNEE: f32 = 0.89;
    let undo = |y: f32| -> f32 {
        let y = y.abs();
        if y <= KNEE {
            return 0.0;
        }
        let u = ((y - KNEE) / (1.0 - KNEE)).min(0.999_999) as f64;
        let a = KNEE as f64 + (1.0 - KNEE as f64) * u.atanh();
        (20.0 * (a / y as f64).log10()) as f32
    };
    let (mut most, mut frames) = (0f32, 0usize);
    for (l, r) in audio.l.iter().zip(&audio.r) {
        let db = undo(*l).max(undo(*r));
        most = most.max(db);
        if db > 0.5 {
            frames += 1;
        }
    }
    (most, frames as f64 / rate as f64)
}

pub fn limiter_text(audio: &Stem, rate: u32) -> (String, Value) {
    let (db, s) = limiter(audio, rate);
    let text = if db < 0.05 {
        ", nothing reached the safety limiter".to_string()
    } else if s < 0.01 {
        format!(", the safety limiter took off at most {db:.1} dB, only on single peaks")
    } else {
        format!(", the safety limiter took off up to {db:.1} dB and more than half a dB for {s:.1} s in all{}", if db > 3.0 || s > 5.0 { " (turn the master or the loudest track down, or put a limiter block on the master)" } else { "" })
    };
    (text, json!({"limiter_max_db": db, "limiter_s": s}))
}

fn sec_label(p: &song::perform::Placed) -> String {
    song::picture::repeat_label(&p.id, p.nth)
}

fn range(p: &song::perform::Placed, rate: u32, len: usize) -> (usize, usize) {
    let a = ((p.start_s * rate as f64).round() as usize).min(len);
    let b = (((p.start_s + p.len_s) * rate as f64).round() as usize).min(len);
    (a, b)
}

fn peak_db(s: &Stem) -> f32 {
    20.0 * s.l.iter().chain(&s.r).fold(0f32, |m, x| m.max(x.abs())).max(1e-9).log10()
}

/// Curves that play in this render, one line per track or bus: "Lead: fx:filter.cutoff 300->16000 in build".
pub fn curve_lines(song: &Song, perf: &Performance) -> (Vec<String>, Value) {
    let mut lines = vec![];
    let mut data = vec![];
    let fmt = |v: f32| if v.abs() >= 100.0 { format!("{v:.0}") } else { format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').to_string() };
    let owners: Vec<(String, &BTreeMap<String, Vec<song::tracks::Curve>>)> =
        song.tracks.iter().map(|t| (t.name.clone(), &t.curves)).chain(song.buses.iter().map(|b| (format!("bus {}", b.name), &b.curves))).collect();
    for (name, curves) in owners {
        let mut said = vec![];
        let mut seen = std::collections::BTreeSet::new();
        for p in &perf.placed {
            if !seen.insert(p.id.clone()) {
                continue;
            }
            for c in curves.get(&p.id).into_iter().flatten() {
                let vals: Vec<f32> = c.points.iter().map(|x| x.value).collect();
                let (Some(first), Some(last)) = (vals.first(), vals.last()) else { continue };
                let lo = vals.iter().cloned().fold(f32::MAX, f32::min);
                let hi = vals.iter().cloned().fold(f32::MIN, f32::max);
                let moved = if lo == hi {
                    format!("held at {}", fmt(lo))
                } else if (first - lo).abs() < 1e-6 && (last - hi).abs() < 1e-6 || (first - hi).abs() < 1e-6 && (last - lo).abs() < 1e-6 {
                    format!("{}->{}", fmt(*first), fmt(*last))
                } else {
                    format!("{}->{} (between {} and {})", fmt(*first), fmt(*last), fmt(lo), fmt(hi))
                };
                said.push(format!("{} {moved} in {}", c.param, p.id));
                data.push(json!({"owner": name, "param": c.param, "section": p.id, "first": first, "last": last, "min": lo, "max": hi}));
            }
        }
        if !said.is_empty() {
            lines.push(format!("{name}: {}", said.join("; ")));
        }
    }
    (lines, json!(data))
}

/// Bus sounds and duck depths, measured. Empty when the song has neither buses nor ducks.
pub struct Measured {
    pub buses: Vec<(String, Stem)>,
    pub text: String,
    pub data: Value,
}

fn free(dir: &std::path::Path, song: &Song, perf: &Performance, rate: u32) -> Result<Option<song::track_render::FreeMix>> {
    let d = dir.to_path_buf();
    let resolve = move |id: &str| crate::song_tools::track_block(&d, id);
    song::track_render::render(song, perf, rate, Some(&resolve))
}

fn minus(a: &Stem, b: &Stem) -> Stem {
    let n = a.l.len().min(b.l.len());
    Stem { l: (0..n).map(|i| a.l[i] - b.l[i]).collect(), r: (0..n).map(|i| a.r[i] - b.r[i]).collect() }
}

pub fn measure(dir: &std::path::Path, song: &Song, perf: &Performance, rate: u32) -> Result<Measured> {
    let ducked: Vec<&song::tracks::Track> = song.tracks.iter().filter(|t| t.duck.is_some() && !t.mute).collect();
    let buses: Vec<&song::tracks::Bus> = song.buses.iter().filter(|b| !b.mute).collect();
    if buses.is_empty() && ducked.is_empty() && song.buses.is_empty() {
        return Ok(Measured { buses: vec![], text: String::new(), data: json!({}) });
    }
    // One render as it is, one per bus with that bus muted, one with the ducks off; all at once.
    let mut variants: Vec<Song> = vec![song.clone()];
    for b in &buses {
        let mut s = song.clone();
        s.buses.iter_mut().filter(|x| x.name == b.name).for_each(|x| x.mute = true);
        variants.push(s);
    }
    if !ducked.is_empty() {
        let mut s = song.clone();
        s.tracks.iter_mut().for_each(|t| t.duck = None);
        variants.push(s);
    }
    let mixes: Vec<Result<Option<song::track_render::FreeMix>>> = std::thread::scope(|sc| {
        let hs: Vec<_> = variants.iter().map(|v| sc.spawn(move || free(dir, v, perf, rate))).collect();
        hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a measuring render crashed")))).collect()
    });
    let mut mixes = mixes.into_iter();
    let Some(base) = mixes.next().transpose()?.flatten() else { return Ok(Measured { buses: vec![], text: String::new(), data: json!({}) }) };
    let mut text = String::new();
    let mut out_buses = vec![];
    let mut bus_data = vec![];
    if !song.buses.is_empty() {
        text.push_str("\nBuses (what each adds to the mix, after its own blocks and level; peak in dBFS, then LUFS per section, '-' = silent there):\n");
        for b in &song.buses {
            if b.mute {
                text.push_str(&format!("  {}: muted\n", b.name));
                continue;
            }
            let Some(without) = mixes.next().transpose()?.flatten() else { continue };
            let st = minus(&base.stereo, &without.stereo);
            let secs: Vec<(String, f32)> = perf
                .placed
                .iter()
                .map(|p| {
                    let (a, z) = range(p, rate, st.l.len());
                    (sec_label(p), if z > a { song::balance::lufs_of(&st, rate, a, z) } else { -70.0 })
                })
                .collect();
            let pk = peak_db(&st);
            let feeds: Vec<String> = song
                .tracks
                .iter()
                .filter_map(|t| if t.out == b.name { Some(format!("{} (through it)", t.name)) } else { t.sends.get(&b.name).map(|db| format!("{} ({db:+.0} dB send)", t.name)) })
                .collect();
            text.push_str(&format!(
                "  {}: peak {pk:.1} | {}{}\n",
                b.name,
                secs.iter().map(|(s, l)| format!("{s} {}", if !l.is_finite() || *l <= -69.9 { "-".to_string() } else { format!("{l:.1}") })).collect::<Vec<_>>().join(", "),
                if feeds.is_empty() { "  (nothing feeds it)".to_string() } else { format!("  <- {}", feeds.join(", ")) }
            ));
            bus_data.push(json!({"name": b.name, "peak_db": pk, "sections": secs.iter().map(|(s, l)| json!({"section": s, "lufs": l})).collect::<Vec<_>>(), "fed_by": feeds}));
            out_buses.push((b.name.clone(), st));
        }
    }
    let mut duck_data = vec![];
    if !ducked.is_empty() {
        if let Some(open) = mixes.next().transpose()?.flatten() {
            text.push_str("\nDucks (the deepest each track was pushed down, per section; set depth in brackets):\n");
            let win = (rate / 100) as usize;
            for t in &ducked {
                let d = t.duck.as_ref().unwrap();
                let (Some(a), Some(b)) = (base.tracks.iter().find(|x| x.0 == t.id), open.tracks.iter().find(|x| x.0 == t.id)) else { continue };
                let (a, b) = (a.1.as_ref(), b.1.as_ref());
                let mut per = vec![];
                for p in &perf.placed {
                    let (s0, s1) = range(p, rate, a.l.len().min(b.l.len()));
                    let mut deepest = 0f32;
                    let mut i = s0;
                    while i + win <= s1 {
                        let e = |s: &Stem| (i..i + win).map(|j| (s.l[j] as f64).powi(2) + (s.r[j] as f64).powi(2)).sum::<f64>();
                        let (ea, eb) = (e(a), e(b));
                        if eb > 1e-8 * win as f64 {
                            deepest = deepest.min((10.0 * (ea.max(1e-20) / eb).log10()) as f32);
                        }
                        i += win;
                    }
                    if deepest < -0.1 {
                        per.push((sec_label(p), deepest));
                    }
                }
                let set = 20.0 * (1.0 - d.depth.clamp(0.0, 0.999)).log10();
                text.push_str(&format!(
                    "  {} under {} [{set:.0} dB]: {}\n",
                    t.name,
                    d.by,
                    if per.is_empty() { "never moved (does the track it ducks under play at the same time?)".to_string() } else { per.iter().map(|(s, db)| format!("{s} {db:.1}")).collect::<Vec<_>>().join(", ") }
                ));
                duck_data.push(json!({"track": t.name, "by": d.by, "set_db": set, "sections": per.iter().map(|(s, db)| json!({"section": s, "deepest_db": db})).collect::<Vec<_>>()}));
            }
        }
    }
    for b in song.buses.iter().filter(|b| b.duck.is_some()) {
        let d = b.duck.as_ref().unwrap();
        text.push_str(&format!("  bus {} ducks under {} by up to {:.0} dB (set, not measured)\n", b.name, d.by, 20.0 * (1.0 - d.depth.clamp(0.0, 0.999)).log10()));
    }
    Ok(Measured { buses: out_buses, text, data: json!({"buses": bus_data, "ducks": duck_data}) })
}
