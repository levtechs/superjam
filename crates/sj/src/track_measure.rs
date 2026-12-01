//! `measure_tracks`: the song's own tracks rendered in memory (no WAV written) and measured one by one in every
//! section: loudness, peak, crest, width and six bands, then the places where two tracks fight for the same band.

use crate::ctx::Ctx;
use crate::tools::{Out, ToolDef};
use anyhow::{Result, anyhow, bail};
use render::measure::{lufs, mid, rms, spectrum};
use serde_json::{Value, json};
use song::tracks::Track;
use song::{Song, store};
use std::collections::BTreeSet;

pub const BANDS: [(&str, f32, f32); 6] = [("sub", 20.0, 60.0), ("low", 60.0, 250.0), ("low-mid", 250.0, 1000.0), ("mid", 1000.0, 4000.0), ("high", 4000.0, 10000.0), ("air", 10000.0, 20000.0)];

/// A band carries this much of a track's own sound before the track counts as loud there.
const SHARE: f32 = 0.2;
/// Two tracks are both loud in a band when the quieter one is within this of the louder one there.
const NEAR_DB: f32 = 6.0;

pub fn defs() -> Vec<ToolDef> {
    vec![ToolDef {
        name: "measure_tracks",
        description: "Renders the song's own tracks in memory (no file) and measures each track in each section: loudness (LUFS over the section), peak, crest (peak over average, dB), width (0 mono, 1 wide) and six bands (sub <60 Hz, low 60-250, low-mid 250-1k, mid 1-4k, high 4-10k, air >10k) in dB against the track's own mean band. Then lists clashes: two tracks loud in the same band in the same section, with the usual fix. Measures the first time each section plays. Use it instead of your own analysis loop.",
        schema: json!({"type": "object", "properties": {
            "section": {"description": "A section id or a list of them; all when left out."},
            "tracks": {"type": "array", "items": {"type": "string"}, "description": "Track names; all when left out."},
            "as": {"type": "string", "description": "Your short name."}
        }}),
    }]
}

pub fn has(name: &str) -> bool {
    name == "measure_tracks"
}

fn names(v: Option<&Value>) -> Option<BTreeSet<String>> {
    match v? {
        Value::String(s) if !s.is_empty() => Some([s.clone()].into()),
        Value::Array(a) if !a.is_empty() => Some(a.iter().filter_map(|x| x.as_str().map(String::from)).collect()),
        _ => None,
    }
}

/// One track in one section.
#[derive(Clone, Debug)]
pub struct Meter {
    pub track: String,
    pub lufs: f32,
    pub peak_db: f32,
    pub crest_db: f32,
    pub width: f32,
    /// Each band against the mean of the six, dB.
    pub bands: [f32; 6],
    /// Each band's share of the track's sound (0-1).
    pub share: [f32; 6],
    /// Each band's own level, dB full scale, to compare tracks.
    pub level: [f32; 6],
}

fn pdb(p: f32) -> f32 {
    if p > 1e-12 { 10.0 * p.log10() } else { -120.0 }
}

fn measure(l: &[f32], r: &[f32], rate: u32, track: &str) -> Option<Meter> {
    let st = kit::Stem { l: l.to_vec(), r: r.to_vec() };
    let pk = l.iter().chain(r).fold(0f32, |m, v| m.max(v.abs()));
    if pk < 1e-5 {
        return None;
    }
    // Loudness over the whole section: gated loudness scaled by how much of it sounds (as render_song reads it).
    let win = (rate / 10) as usize;
    let all = l.len().div_ceil(win).max(1);
    let on = l.chunks(win).zip(r.chunks(win)).filter(|(a, b)| a.iter().chain(*b).map(|v| v * v).sum::<f32>() / (2 * a.len()) as f32 > 1e-6).count();
    let loud = if on == 0 { -70.0 } else { (lufs(&st, rate) + 10.0 * (on as f32 / all as f32).log10()).max(-70.0) };
    let avg = (0.5 * (rms(l).powi(2) + rms(r).powi(2))).sqrt();
    let m = mid(&st);
    let side: Vec<f32> = l.iter().zip(r).map(|(a, b)| 0.5 * (a - b)).collect();
    let (pm, ps) = (rms(&m).powi(2), rms(&side).powi(2));
    let sp = spectrum(&m, rate);
    let p: Vec<f32> = BANDS.iter().map(|(_, lo, hi)| sp.band(*lo, hi.min(rate as f32 * 0.49))).collect();
    let total: f32 = p.iter().sum::<f32>().max(1e-18);
    let mean = total / 6.0;
    let mut out = Meter { track: track.to_string(), lufs: loud, peak_db: 20.0 * pk.log10(), crest_db: 20.0 * (pk / avg.max(1e-9)).log10(), width: if pm + ps > 0.0 { 2.0 * ps / (pm + ps) } else { 0.0 }, bands: [0.0; 6], share: [0.0; 6], level: [0.0; 6] };
    // The spectrum's power is per sample of the mid signal; scaled to the section's loudness so tracks compare.
    let scale = 10f32.powf(loud / 10.0) / total;
    for i in 0..6 {
        out.bands[i] = pdb(p[i]) - pdb(mean);
        out.share[i] = p[i] / total;
        out.level[i] = pdb(p[i] * scale);
    }
    Some(out)
}

#[derive(Clone, Debug)]
pub struct Clash {
    pub section: String,
    /// The bands they share, low to high.
    pub bands: Vec<&'static str>,
    pub a: String,
    pub b: String,
    pub fix: String,
}

fn is_kick(t: &Track) -> bool {
    let n = t.name.to_lowercase();
    n.contains("kick") || n.contains("bd") || (t.role == "drums" && n.contains("drum"))
}

fn is_bass(t: &Track) -> bool {
    let n = t.name.to_lowercase();
    t.role == "bass" || n.contains("bass") || n.contains("sub") || n.contains("808") || n.contains("reese") || n.contains("wobble")
}

fn ducks(t: &Track, by: &Track) -> bool {
    t.duck.as_ref().is_some_and(|d| d.by == by.name || d.by == by.id)
}

/// The usual fix for two tracks loud in one band. `x` is the one the band matters less to.
fn fix(band: usize, x: &Track, y: &Track) -> String {
    let (kick, bass) = if is_kick(y) && is_bass(x) {
        (Some(y), Some(x))
    } else if is_kick(x) && is_bass(y) {
        (Some(x), Some(y))
    } else {
        (None, None)
    };
    match band {
        0 | 1 => match (kick, bass) {
            (Some(k), Some(b)) if ducks(b, k) => format!("{} already ducks under {}: duck it deeper, or cut the lowest end of one of them", b.name, k.name),
            (Some(k), Some(b)) => format!("duck {} under {} (set_track duck), or cut the lowest end of one of them", b.name, k.name),
            _ if ducks(x, y) => format!("{} already ducks under {}: cut low on {}, or duck it deeper", x.name, y.name, x.name),
            _ => format!("cut low on {} (a filter block), or move it an octave up, or duck it under {}", x.name, y.name),
        },
        2 => format!("cut a little low-mid on {}, or move it an octave up so they don't stack", x.name),
        3 => format!("pan {} and {} apart, or move {} an octave, or give them turns", x.name, y.name, x.name),
        _ => format!("pan {} and {} apart, or take some top off {}", x.name, y.name, x.name),
    }
}

/// Pairs of tracks both loud in the same band of one section.
pub fn clashes(song: &Song, section: &str, ms: &[Meter]) -> Vec<Clash> {
    let mut out = vec![];
    let tr = |n: &str| song.tracks.iter().find(|t| t.name == n);
    for (bi, (band, _, _)) in BANDS.iter().enumerate() {
        let loud: Vec<&Meter> = ms.iter().filter(|m| m.share[bi] >= SHARE && m.lufs > -50.0).collect();
        for i in 0..loud.len() {
            for j in i + 1..loud.len() {
                let (p, q) = (loud[i], loud[j]);
                if (p.level[bi] - q.level[bi]).abs() > NEAR_DB {
                    continue;
                }
                let (Some(tp), Some(tq)) = (tr(&p.track), tr(&q.track)) else { continue };
                // The fix goes to the track that is neither the kick nor the bass, else to the one the band
                // matters less to (the smaller share of its sound there).
                let main = |t: &Track| is_kick(t) || is_bass(t);
                let (x, y) = if main(tp) != main(tq) {
                    if main(tp) { (tq, tp) } else { (tp, tq) }
                } else if p.share[bi] < q.share[bi] {
                    (tp, tq)
                } else {
                    (tq, tp)
                };
                // One line per pair: the lowest band they share names the fix.
                match out.iter_mut().find(|c: &&mut Clash| c.a == p.track && c.b == q.track) {
                    Some(c) => c.bands.push(band),
                    None => out.push(Clash { section: section.to_string(), bands: vec![band], a: p.track.clone(), b: q.track.clone(), fix: fix(bi, x, y) }),
                }
            }
        }
    }
    out
}

fn r1(x: f32) -> f64 {
    (x as f64 * 10.0).round() / 10.0
}

pub fn call(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let t0 = std::time::Instant::now();
    let song = store::load(&ctx.session.dir)?.ok_or_else(|| anyhow!("there is no song yet. Start with set_song and set_section, or send a whole song with apply_song_change"))?;
    if song.tracks.is_empty() {
        bail!("the song has no free tracks yet; add_track or apply_song_change puts some in. render_song measures the band parts");
    }
    let want_secs = names(a.get("section"));
    let want_tracks = names(a.get("tracks"));
    if let Some(w) = &want_secs {
        for s in w {
            if song.section(s).is_none() {
                bail!("no section '{s}'. Sections: {}", crate::track_check::sec_ids(&song));
            }
        }
    }
    if let Some(w) = &want_tracks {
        for n in w {
            if !song.tracks.iter().any(|t| &t.name == n) {
                bail!("no track '{n}'. Tracks: {}", song.tracks.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", "));
            }
        }
    }
    let perf = song::perform(&song)?;
    let dir = ctx.session.dir.clone();
    let resolve = move |id: &str| crate::song_tools::track_block(&dir, id);
    let rate = render::RATE;
    let mix = song::track_render::render(&song, &perf, rate, Some(&resolve))?.ok_or_else(|| anyhow!("the song has no free tracks"))?;
    let t_render = t0.elapsed().as_secs_f32();
    let places: Vec<&song::Placed> = perf.placed.iter().filter(|p| p.nth == 0 && want_secs.as_ref().is_none_or(|w| w.contains(&p.id))).collect();
    if places.is_empty() {
        bail!("none of those sections is in the order, so none of them plays");
    }
    let stems: Vec<(String, &kit::Stem)> = mix
        .tracks
        .iter()
        .filter_map(|(id, s)| song.tracks.iter().find(|t| &t.id == id).map(|t| (t.name.clone(), s.as_ref())))
        .filter(|(n, _)| want_tracks.as_ref().is_none_or(|w| w.contains(n)))
        .collect();
    // Every (section, track) measured on its own thread.
    let jobs: Vec<(usize, usize)> = (0..places.len()).flat_map(|p| (0..stems.len()).map(move |t| (p, t))).collect();
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(jobs.len().max(1));
    let mut results: Vec<Option<Meter>> = vec![None; jobs.len()];
    std::thread::scope(|sc| {
        let chunks: Vec<_> = results.chunks_mut(jobs.len().div_ceil(threads)).enumerate().collect();
        let size = jobs.len().div_ceil(threads);
        for (ci, chunk) in chunks {
            let (jobs, places, stems) = (&jobs, &places, &stems);
            sc.spawn(move || {
                for (k, slot) in chunk.iter_mut().enumerate() {
                    let (p, t) = jobs[ci * size + k];
                    let pl = places[p];
                    let s = stems[t].1;
                    let a = ((pl.start_s * rate as f64) as usize).min(s.l.len());
                    let b = (((pl.start_s + pl.len_s) * rate as f64) as usize).min(s.l.len());
                    *slot = measure(&s.l[a..b], &s.r[a..b], rate, &stems[t].0);
                }
            });
        }
    });
    let mut text = String::new();
    let mut secs_json = vec![];
    let mut all_clashes = vec![];
    for (pi, pl) in places.iter().enumerate() {
        let ms: Vec<Meter> = (0..stems.len()).filter_map(|t| results[pi * stems.len() + t].clone()).collect();
        text.push_str(&format!("{} ({} bars at {:.0} bpm):\n", pl.id, pl.bars, pl.tempo));
        if ms.is_empty() {
            text.push_str("  silent\n");
        }
        let w = ms.iter().map(|m| m.track.chars().count()).max().unwrap_or(0);
        for m in &ms {
            let bands: Vec<String> = BANDS.iter().zip(m.bands).map(|((n, _, _), v)| format!("{n} {v:+.0}")).collect();
            text.push_str(&format!("  {:w$}  {:.1} LUFS, peak {:.1}, crest {:.0}, width {:.2} | {}\n", m.track, m.lufs, m.peak_db, m.crest_db, m.width, bands.join(" ")));
        }
        let quiet: Vec<&str> = stems.iter().map(|(n, _)| n.as_str()).filter(|n| !ms.iter().any(|m| &m.track == n)).collect();
        if !quiet.is_empty() && !ms.is_empty() {
            text.push_str(&format!("  silent here: {}\n", quiet.join(", ")));
        }
        let cl = clashes(&song, &pl.id, &ms);
        secs_json.push(json!({
            "id": pl.id, "start_s": pl.start_s, "len_s": pl.len_s,
            "tracks": ms.iter().map(|m| json!({
                "name": m.track, "lufs": r1(m.lufs), "peak_db": r1(m.peak_db), "crest_db": r1(m.crest_db), "width": (m.width as f64 * 100.0).round() / 100.0,
                "bands": BANDS.iter().zip(m.bands).map(|((n, _, _), v)| (n.to_string(), json!(r1(v)))).collect::<serde_json::Map<_, _>>(),
                "band_share": BANDS.iter().zip(m.share).map(|((n, _, _), v)| (n.to_string(), json!((v as f64 * 100.0).round() / 100.0))).collect::<serde_json::Map<_, _>>(),
            })).collect::<Vec<_>>(),
        }));
        all_clashes.extend(cl);
    }
    if all_clashes.is_empty() {
        text.push_str("Clashes: none (no two tracks loud in the same band of a section).\n");
    } else {
        text.push_str("Clashes:\n");
        // The same clash in several sections is one line naming them all.
        let mut lines: Vec<(Vec<&str>, &Clash)> = vec![];
        for c in &all_clashes {
            match lines.iter_mut().find(|(_, x)| x.a == c.a && x.b == c.b && x.bands == c.bands && x.fix == c.fix) {
                Some((secs, _)) => secs.push(&c.section),
                None => lines.push((vec![&c.section], c)),
            }
        }
        for (secs, c) in lines {
            text.push_str(&format!("- {}, {}: {} and {} are both loud. Try: {}.\n", secs.join(", "), c.bands.join(" and "), c.a, c.b, c.fix));
        }
    }
    if !mix.notes.is_empty() {
        text.push_str(&format!("Notes: {}\n", mix.notes.join("; ")));
    }
    text.push_str(&format!("Bands are dB against the track's own mean band. First time each section plays; measured in {:.1} s ({:.1} s rendering).", t0.elapsed().as_secs_f32(), t_render));
    let data = json!({
        "rev": song.rev,
        "sections": secs_json,
        "clashes": all_clashes.iter().map(|c| json!({"section": c.section, "bands": c.bands, "tracks": [c.a, c.b], "fix": c.fix})).collect::<Vec<_>>(),
        "notes": mix.notes,
        "seconds": t0.elapsed().as_secs_f32(),
    });
    Ok(Out { text, data: Some(data), ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, secs: f32, amp: f32) -> Vec<f32> {
        let n = (secs * 48000.0) as usize;
        (0..n).map(|i| amp * (2.0 * std::f32::consts::PI * hz * i as f32 / 48000.0).sin()).collect()
    }

    #[test]
    fn bands_and_clash() {
        let low = sine(45.0, 2.0, 0.5);
        let m = measure(&low, &low, 48000, "Kick").unwrap();
        assert!(m.share[0] > 0.8, "{m:?}");
        assert!(m.width < 0.01);
        let m2 = measure(&low, &low, 48000, "Bass").unwrap();
        let hi = sine(3000.0, 2.0, 0.5);
        let m3 = measure(&hi, &hi, 48000, "Lead").unwrap();
        assert!(m3.share[3] > 0.8, "{m3:?}");
        let mut song = Song::default();
        for (n, role) in [("Kick", "drums"), ("Bass", "bass"), ("Lead", "lead")] {
            song.tracks.push(Track { id: n.to_lowercase(), name: n.into(), role: role.into(), ..Default::default() });
        }
        let c = clashes(&song, "drop", &[m, m2, m3]);
        assert_eq!(c.len(), 1, "{c:?}");
        assert_eq!(c[0].bands, vec!["sub"]);
        assert!(c[0].fix.contains("duck Bass under Kick"), "{}", c[0].fix);
    }
}
