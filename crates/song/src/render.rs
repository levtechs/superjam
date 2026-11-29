//! The performance to sound: a straight stem per source, then the session's mixer.

use crate::model::Song;
use crate::perform::{Performance, Placed, lane_of, perform, seed_for, voice_db};
use anyhow::{Context, Result};
use kit::{Kit, Stem};
use render::mix::Setup;
use render::sources::{DRUM_BUSES, LoopSpec, Loops, SOURCES};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

pub fn kit() -> Result<&'static Kit> {
    static KIT: OnceLock<std::result::Result<Kit, String>> = OnceLock::new();
    KIT.get_or_init(|| {
        let root = LoopSpec::standard().kit_root;
        Kit::naked_drums(&root).map_err(|e| format!("drum kit not found at {}: {e:#}", root.display()))
    })
    .as_ref()
    .map_err(|e| anyhow::anyhow!("{e}"))
}

/// How far apart the two guitar takes are panned (-1..1 each side).
const GUITAR_SPREAD: f32 = 0.7;

fn add_into(t: &mut Stem, s: &Stem) {
    for (dst, src) in [(&mut t.l, &s.l), (&mut t.r, &s.r)] {
        if dst.len() < src.len() {
            dst.resize(src.len(), 0.0);
        }
        dst.iter_mut().zip(src).for_each(|(a, b)| *a += b);
    }
}

fn scale(st: &mut Stem, db: f32) {
    if db != 0.0 {
        let g = 10f32.powf(db / 20.0);
        st.l.iter_mut().chain(st.r.iter_mut()).for_each(|v| *v *= g);
    }
}

fn scale_all(m: &mut BTreeMap<String, Stem>, db: f32) {
    m.values_mut().for_each(|s| scale(s, db));
}

/// Folds a stem to mono and places it with a constant-power pan (-1 left .. 1 right).
fn pan(s: &Stem, p: f32) -> Stem {
    let a = (p.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    let (gl, gr) = (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2);
    let m: Vec<f32> = s.l.iter().zip(&s.r).map(|(l, r)| 0.5 * (l + r)).collect();
    Stem { l: m.iter().map(|v| v * gl).collect(), r: m.iter().map(|v| v * gr).collect() }
}

/// Level trims so the dry instruments sit like a band before any block (dB),
/// on top of the mixer's default levels (`render::sources::default_gain_db`).
/// Set on a rock section (drums, bass, strummed guitar, held keys) so that with
/// no blocks the mix is within about 4 dB of pink noise per octave from 63 Hz
/// to 4 kHz, the 8 kHz octave about 5 dB under, and kick and bass level below
/// 120 Hz (`tests/balance.rs` holds it there). The dry guitar is the loudest
/// thing the instruments make and the cymbals the quietest, hence the spread.
pub fn trim_db(src: &str) -> f32 {
    match src {
        "kick" => 2.5,
        "snare" => -2.0,
        "hats" => 9.0,
        "toms" => -3.0,
        "overheads" => 7.0,
        "room" => -5.0,
        "bass" => -4.5,
        "guitar" => -10.0,
        "keys" => -7.0,
        "lead" => -5.0,
        _ => 0.0,
    }
}

pub struct SongRender {
    pub perf: Performance,
    /// One stem per source (`SOURCES` order), the whole song.
    pub loops: Arc<Loops>,
    pub audio: Stem,
    pub limiter_hits: u64,
    pub faults: Vec<String>,
    /// Where each source plays, in seconds.
    pub lanes: Vec<(String, Vec<(f64, f64)>)>,
    pub seconds_to_render: f64,
}

/// Renders the performance to one stem per source, at `rate`.
pub fn stems(song: &Song, perf: &Performance, rate: u32) -> Result<Vec<Stem>> {
    let frames = (perf.total_s * rate as f64).ceil() as usize;
    let mut tracks: BTreeMap<String, Stem> = BTreeMap::new();
    let drums = std::thread::scope(|sc| -> Result<BTreeMap<String, Stem>> {
        let dh = if perf.drums.is_empty() {
            None
        } else {
            Some(sc.spawn(|| -> Result<BTreeMap<String, Stem>> {
                // Sections whose drums have their own level are rendered as their own group
                // and scaled; one group (and one straight pass) when every level is 0 dB.
                let mut dbs: Vec<f32> = perf.drum_db.clone();
                dbs.sort_by(|a, b| a.partial_cmp(b).unwrap());
                dbs.dedup();
                if dbs.len() <= 1 {
                    let mut m = kit()?.render_straight(&perf.drums, perf.total_s, rate, seed_for(song.seed, 0, "kit"))?;
                    scale_all(&mut m, dbs.first().copied().unwrap_or(0.0));
                    return Ok(m);
                }
                let mut out: BTreeMap<String, Stem> = BTreeMap::new();
                for db in dbs {
                    let hits: Vec<kit::TimedHit> = perf.drums.iter().zip(&perf.drum_db).filter(|(_, d)| **d == db).map(|(h, _)| *h).collect();
                    let mut m = kit()?.render_straight(&hits, perf.total_s, rate, seed_for(song.seed, 0, "kit"))?;
                    scale_all(&mut m, db);
                    for (k, v) in m {
                        match out.get_mut(&k) {
                            Some(t) => add_into(t, &v),
                            None => {
                                out.insert(k, v);
                            }
                        }
                    }
                }
                Ok(out)
            }))
        };
        let mut hs = Vec::new();
        for (voice, (iname, notes)) in &perf.notes {
            hs.push((voice.clone(), sc.spawn(move || -> Result<Stem> {
                let i = inst::load(iname)?;
                let seed = seed_for(song.seed, 0, voice);
                if voice.starts_with("guitar") && matches!(i.name(), "guitar" | "acoustic-guitar") {
                    // Rock rhythm guitar is tracked twice and panned apart: two takes of the
                    // same part, each with its own small timing and touch differences.
                    let a = i.render(notes, rate, perf.total_s, seed);
                    let b = i.render(notes, rate, perf.total_s, seed ^ 0x9e37_79b9_7f4a_7c15);
                    let mut st = pan(&a, -GUITAR_SPREAD);
                    add_into(&mut st, &pan(&b, GUITAR_SPREAD));
                    st.l.iter_mut().chain(st.r.iter_mut()).for_each(|v| *v *= std::f32::consts::FRAC_1_SQRT_2);
                    return Ok(st);
                }
                Ok(i.render(notes, rate, perf.total_s, seed))
            })));
        }
        for (voice, h) in hs {
            let mut st = h.join().map_err(|_| anyhow::anyhow!("the {voice} render panicked"))??;
            scale(&mut st, voice_db(&voice));
            let lane = lane_of(&voice).to_string();
            match tracks.get_mut(&lane) {
                Some(t) => add_into(t, &st),
                None => {
                    tracks.insert(lane, st);
                }
            }
        }
        match dh {
            Some(h) => h.join().map_err(|_| anyhow::anyhow!("the drum render panicked"))?,
            None => Ok(BTreeMap::new()),
        }
    })?;
    tracks.extend(drums);
    // The trims balance what the band plays; recorded takes keep their own level.
    for (src, st) in tracks.iter_mut() {
        scale(st, trim_db(src));
    }
    crate::takes::render_into(&mut tracks, &perf.takes, rate, frames)?;
    // The hi-hat sits to the drummer's left of centre, as an engineer would pan it.
    if let Some(h) = tracks.get_mut("hats") {
        *h = pan(h, -0.3);
    }
    let mut out = Vec::new();
    for s in SOURCES {
        let mut st = tracks.remove(s).unwrap_or_default();
        st.l.resize(frames, 0.0);
        st.r.resize(frames, 0.0);
        out.push(st);
    }
    if song.ending == "fade" {
        let r = rate as f64;
        let fade_s = 8f64.min(perf.end_s * 0.3);
        let a = ((perf.end_s - fade_s) * r) as usize;
        let b = (perf.end_s * r) as usize;
        for st in &mut out {
            for ch in [&mut st.l, &mut st.r] {
                for (i, v) in ch.iter_mut().enumerate().skip(a) {
                    let g = if i >= b { 0.0 } else { (1.0 - (i - a) as f32 / (b - a) as f32).powi(2) };
                    *v *= g;
                }
            }
        }
    }
    Ok(out)
}

fn lanes(perf: &Performance) -> Vec<(String, Vec<(f64, f64)>)> {
    let mut out = Vec::new();
    let merge = |mut v: Vec<(f64, f64)>| {
        v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let mut m: Vec<(f64, f64)> = Vec::new();
        for (a, b) in v {
            match m.last_mut() {
                Some(l) if a <= l.1 + 0.35 => l.1 = l.1.max(b),
                _ => m.push((a, b)),
            }
        }
        m
    };
    out.push(("drums".to_string(), merge(perf.drums.iter().map(|h| (h.time_s, h.time_s + 0.3)).collect())));
    for src in ["bass", "guitar", "keys", "lead", "voice"] {
        let v = perf.notes.iter().filter(|(k, _)| lane_of(k) == src).flat_map(|(_, (_, n))| n.iter().map(|n| (n.start_s, n.start_s + n.dur_s))).collect();
        let mut v: Vec<(f64, f64)> = v;
        v.extend(perf.takes.iter().filter(|t| t.lane == src).map(|t| (t.start_s, t.start_s + t.dur_s)));
        out.push((src.to_string(), merge(v)));
    }
    // Only what sounds: a lane with nothing in it is not drawn.
    out.retain(|(_, v)| !v.is_empty());
    out
}

/// Renders the whole song (or the order it has) through the mixer setup.
pub fn render_song(song: &Song, setup: &Setup) -> Result<SongRender> {
    let t0 = std::time::Instant::now();
    let perf = perform(song)?;
    let tracks = stems(song, &perf, render::RATE)?;
    let frames = tracks[0].l.len();
    let first = &perf.placed[0];
    let beats: f64 = perf.placed.iter().map(|p| p.len_s * p.tempo / 60.0).sum();
    let loops = Arc::new(Loops { rate: render::RATE, frames, bpm: first.tempo, beats, tracks, about: format!("song '{}'", song.title) });
    let r = render::mix::render(&loops, setup, None, 1, true).context("the mixer failed")?;
    Ok(SongRender {
        lanes: lanes(&perf),
        perf,
        loops,
        audio: r.audio,
        limiter_hits: r.limiter_hits,
        faults: r.faults.iter().map(|(t, b, f)| format!("{t}/{b}: {f:?}")).collect(),
        seconds_to_render: t0.elapsed().as_secs_f64(),
    })
}

/// One section as a loop for building blocks: it plays twice in a row and the
/// second pass is kept, so the tails of the bar before ring into its start.
pub fn section_loops(song: &Song, id: &str) -> Result<Loops> {
    let sec = song.section(id).with_context(|| format!("no section '{id}' in the song"))?;
    let mut s = song.clone();
    s.order = vec![id.to_string(), id.to_string()];
    s.ending = "stop".into();
    for x in &mut s.sections {
        if let Some(d) = &mut x.drums {
            // No crash on the loop's downbeat: it is the same section going round.
            d.crash = false;
        }
    }
    let perf = perform(&s)?;
    let tracks = stems(&s, &perf, render::RATE)?;
    let p: &Placed = &perf.placed[1];
    let a = (p.start_s * render::RATE as f64).round() as usize;
    let n = (p.len_s * render::RATE as f64).round() as usize;
    let tracks: Vec<Stem> = tracks
        .into_iter()
        .map(|t| {
            let take = |x: &Vec<f32>| -> Vec<f32> { (0..n).map(|i| x.get(a + i).copied().unwrap_or(0.0)).collect() };
            Stem { l: take(&t.l), r: take(&t.r) }
        })
        .collect();
    let _ = DRUM_BUSES;
    Ok(Loops {
        rate: render::RATE,
        frames: n,
        bpm: sec.tempo,
        beats: sec.ticks() as f64 / crate::model::TPQ as f64,
        tracks,
        about: format!("section '{id}' of song '{}' ({} bars at {} bpm)", song.title, sec.bars, sec.tempo),
    })
}

/// What each source sounds like as heard: after its own block chain and its mixer level
/// (before the drum group and the master), one stem per source in `SOURCES` order. A
/// source with no blocks is its dry stem times its level; one with blocks runs its chain
/// alone over the song. Muted sources come back silent.
pub fn heard(loops: &Arc<Loops>, setup: &Setup) -> Result<Vec<Stem>> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = SOURCES
            .iter()
            .enumerate()
            .map(|(i, src)| {
                sc.spawn(move || -> Result<Stem> {
                    let muted = setup.mute.contains(*src) || (DRUM_BUSES.contains(src) && setup.mute.contains("drums")) || setup.solo.as_deref().is_some_and(|s| s != *src && !(s == "drums" && DRUM_BUSES.contains(src)));
                    if muted {
                        return Ok(Stem::default());
                    }
                    match setup.chains.get(*src).filter(|c| !c.is_empty()) {
                        Some(chain) => {
                            let one = Setup { chains: [(src.to_string(), chain.clone())].into_iter().collect(), gains_db: setup.gains_db.clone(), mute: Default::default(), solo: None };
                            Ok(render::mix::render(loops, &one, Some(src), 1, false)?.audio)
                        }
                        None => {
                            let mut st = loops.tracks[i].clone();
                            scale(&mut st, setup.gain_db(src));
                            Ok(st)
                        }
                    }
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().map_err(|_| anyhow::anyhow!("a level render panicked"))?).collect()
    })
}
