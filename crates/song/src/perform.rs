//! From the song to what the band plays: drum hits and notes in seconds,
//! straight through the order, as one performance.

use crate::model::{BassPart, DrumPart, NOTE_PARTS, NotePart, Section, Song, TPQ, WNote, chord_at};
use crate::theory::{Chord, guitar_voicing, key_chord, keys_voicing};
use anyhow::{Context, Result, bail};
use band::pattern::{DrumHit, Inst, Pattern, fill_bars};
use band::{FileInfo, Index};
use inst::Note;
use kit::TimedHit;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// One occurrence of a section in the order.
#[derive(Clone, Debug)]
pub struct Placed {
    pub id: String,
    /// Position in the order.
    pub index: usize,
    /// How many times this section played before.
    pub nth: usize,
    pub start_s: f64,
    pub len_s: f64,
    pub bars: u32,
    pub tempo: f64,
    pub meter: [u8; 2],
}

#[derive(Clone, Debug, Default)]
pub struct Performance {
    pub placed: Vec<Placed>,
    pub drums: Vec<TimedHit>,
    /// The level in dB of each drum hit's part (parallel to `drums`).
    pub drum_db: Vec<f32>,
    /// Drum hits with their position: (order index, beat in section, key, vel).
    pub drum_beats: Vec<(usize, f64, u8, u8)>,
    /// Notes by source (bass, guitar, keys, lead), with the instrument name.
    /// Notes per voice: the key is the lane ("bass", "guitar", "keys", "lead"), or
    /// "lane/instrument" when a lane switches instrument; the value is (instrument, notes).
    /// A part with a level other than 0 dB gets "@<dB>" on its voice ("keys@-3",
    /// "keys/organ@-3"); `lane_of` and `voice_db` read the key.
    pub notes: BTreeMap<String, (String, Vec<Note>)>,
    /// Recorded takes on the timeline.
    pub takes: Vec<crate::takes::PlacedTake>,
    /// End of the last bar, and of the whole thing with the ending.
    pub end_s: f64,
    pub total_s: f64,
    /// Things worth telling (a groove in another meter, a part out of range).
    pub notes_for_agent: Vec<String>,
}

/// The lane (bass, guitar, keys, lead) of a voice key in `Performance::notes`.
pub fn lane_of(voice: &str) -> &str {
    voice.split(['/', '@']).next().unwrap_or(voice)
}

/// The level in dB carried by a voice key ("keys@-3" is -3 dB).
pub fn voice_db(voice: &str) -> f32 {
    voice.split_once('@').and_then(|(_, d)| d.parse().ok()).unwrap_or(0.0)
}

fn with_db(voice: String, db: f32) -> String {
    if db == 0.0 { voice } else { format!("{voice}@{db}") }
}

pub fn index() -> Result<&'static Index> {
    static IX: OnceLock<std::result::Result<Index, String>> = OnceLock::new();
    IX.get_or_init(|| {
        Index::load_or_build(&band::dataset::default_groove_dir(), &band::dataset::default_cache_dir()).map(|(i, _)| i).map_err(|e| format!("{e:#}"))
    })
    .as_ref()
    .map_err(|e| anyhow::anyhow!("the groove library cannot be read: {e}"))
}

fn mix(a: u64, b: u64) -> u64 {
    let mut x = a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^ (x >> 29)
}

/// The seed for one part of one placement. Placements are told apart by their part's name and which
/// time it plays (not by their place in the order), so moving or repeating a part leaves the others'
/// humanizing as it was and their sound can be reused from the cache.
pub fn seed_for(song: u64, idx: usize, what: &str) -> u64 {
    let mut h = song;
    for b in what.bytes() {
        h = mix(h, b as u64);
    }
    mix(h, idx as u64 + 1)
}

/// The recorded groove as bars to tile from: its ordinary bars from the
/// starting bar on, and its fill bars.
struct Recording {
    pat: Pattern,
    bpb: f64,
    plain: Vec<u32>,
    fills: Vec<u32>,
    /// The drummer's overall lean against the grid, in beats.
    lean: f64,
}

fn recording(fi: &FileInfo, start: Option<u32>) -> Result<Recording> {
    let ix = index()?;
    let pat = ix.load_pattern(fi)?;
    let bpb = pat.beats_per_bar();
    let fb = fill_bars(&pat);
    let n = pat.bars();
    let s = start.unwrap_or(fi.loop_start).min(n.saturating_sub(1));
    let mut plain: Vec<u32> = (s..n).chain(0..s).filter(|b| !fb[*b as usize]).collect();
    // The last bar of a take is often the drummer stopping.
    if plain.len() > 4 && plain.last() == Some(&(n - 1)) {
        plain.pop();
    }
    // Takes can have near-empty bars in the middle (the drummer stopping,
    // a break): leave those out of the tiling.
    let count = |b: u32| pat.hits.iter().filter(|h| h.beat >= b as f64 * bpb - 0.08 && h.beat < (b + 1) as f64 * bpb - 0.08).count();
    let mut counts: Vec<usize> = plain.iter().map(|b| count(*b)).collect();
    counts.sort_unstable();
    let median = counts.get(counts.len() / 2).copied().unwrap_or(0);
    let full: Vec<u32> = plain.iter().copied().filter(|b| count(*b) * 100 >= median * 35).collect();
    if full.len() >= 2 {
        plain = full;
    }
    if plain.is_empty() {
        plain = (0..n).collect();
    }
    // Fills: the drummer's own, at the end of a phrase (the last bar of four)
    // when the take has such; any fill bar otherwise.
    let any: Vec<u32> = (0..n).filter(|b| fb[*b as usize] && *b + 1 < n).collect();
    let ends: Vec<u32> = any.iter().copied().filter(|b| (b + 1) % 4 == 0).collect();
    let fills = if ends.is_empty() { any } else { ends };
    // Of those, the ones played as steadily as the groove itself: a fill whose
    // strokes scatter far more around their own bar than the ordinary bars do
    // sounds like a stumble once it is lifted out of its take.
    let bar_hits = |b: u32| -> Vec<DrumHit> { pat.hits.iter().filter(|h| h.beat >= b as f64 * bpb - 0.08 && h.beat < (b + 1) as f64 * bpb - 0.08).copied().collect() };
    let scatter = |b: u32| -> f64 {
        let hs = bar_hits(b);
        let c = mean_offset(&hs, pat.grid);
        let g = pat.grid.max(1) as f64;
        let mut d: Vec<f64> = hs.iter().map(|h| { let o = h.beat - c; (o - (o * g).round() / g).abs() }).collect();
        band::edit::quantile(&mut d, 0.5).unwrap_or(0.0)
    };
    let mut plain_sc: Vec<f64> = plain.iter().map(|b| scatter(*b)).collect();
    let usual = band::edit::quantile(&mut plain_sc, 0.5).unwrap_or(0.0);
    let mut ranked: Vec<(f64, u32)> = fills.iter().map(|b| (scatter(*b), *b)).collect();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
    let steady: Vec<u32> = ranked.iter().filter(|x| x.0 <= usual * 1.25).map(|x| x.1).collect();
    let fills: Vec<u32> = if steady.len() >= 2 { steady } else { ranked.iter().take(ranked.len().div_ceil(2)).map(|x| x.1).collect() };
    let mut fills = fills;
    fills.sort_unstable();
    // Takes drift a little against the click from bar to bar; bars tiled from
    // different places would jump. Each bar keeps its own feel but sits at the
    // drummer's overall lean (kept within 8 ms ahead to 4 ms behind).
    let ms = 60_000.0 / pat.bpm;
    let all: Vec<f64> = pat.hits.iter().map(|h| pat.offset_beats(h.beat)).collect();
    let lean = (all.iter().sum::<f64>() / all.len().max(1) as f64).clamp(-8.0 / ms, 4.0 / ms);
    Ok(Recording { pat, bpb, plain, fills, lean })
}

/// Hits of one bar of a pattern, moved to start at `to` beats.
fn copy_bar(p: &Pattern, bpb: f64, bar: u32, to: f64, out: &mut Vec<DrumHit>) {
    copy_bar_at(p, bpb, bar, to, None, out)
}

/// With `lean`, the bar's mean offset from the grid is moved to it.
fn copy_bar_at(p: &Pattern, bpb: f64, bar: u32, to: f64, lean: Option<f64>, out: &mut Vec<DrumHit>) {
    copy_bar_span(p, bpb, bar, to, lean, (f64::NEG_INFINITY, f64::INFINITY), out)
}

/// Where a set of hits sits against the grid on average, in beats: the plain
/// mean of each hit's offset from its nearest grid line, with "nearest" taken
/// around the bar's own centre (found as a mean angle around the grid cell).
/// A bar played about half a cell early then reads as early, instead of as
/// on time because half its hits round to the cell before and half to the
/// cell after.
pub fn mean_offset(hits: &[DrumHit], grid: u32) -> f64 {
    let g = grid.max(1) as f64;
    if hits.is_empty() {
        return 0.0;
    }
    let (mut s, mut c) = (0.0, 0.0);
    for h in hits {
        let a = std::f64::consts::TAU * h.beat * g;
        s += a.sin();
        c += a.cos();
    }
    let centre = if s == 0.0 && c == 0.0 { 0.0 } else { s.atan2(c) / std::f64::consts::TAU / g };
    let d: f64 = hits
        .iter()
        .map(|h| {
            let o = h.beat - centre;
            o - (o * g).round() / g
        })
        .sum::<f64>()
        / hits.len() as f64;
    centre + d
}

/// Like `copy_bar_at`, keeping only hits whose place in the bar (in beats from
/// its start) is in `span` [from, to). The lean shift is measured on the whole bar.
fn copy_bar_span(p: &Pattern, bpb: f64, bar: u32, to: f64, lean: Option<f64>, span: (f64, f64), out: &mut Vec<DrumHit>) {
    let early = 0.08;
    let (a, b) = (bar as f64 * bpb - early, (bar + 1) as f64 * bpb - early);
    let hs: Vec<DrumHit> = p.hits.iter().filter(|h| h.beat >= a && h.beat < b).copied().collect();
    let shift = match lean {
        Some(l) if !hs.is_empty() => {
            // The bar keeps half of its own push or drag against the drummer's
            // lean, up to 10 ms either way: tiled bars do not jump, yet they do
            // not all sit at one place either.
            let own = mean_offset(&hs, p.grid);
            let ms = 60_000.0 / p.bpm;
            let keep = (0.7 * (own - l)).clamp(-14.0 / ms, 14.0 / ms);
            l + keep - own
        }
        _ => 0.0,
    };
    for h in hs {
        let at = h.beat - bar as f64 * bpb;
        if at >= span.0 && at < span.1 {
            out.push(DrumHit { beat: at + to + shift, key: h.key, vel: h.vel });
        }
    }
}

/// Styles played softly, where a cymbal crash at every new section sticks out.
fn soft_style(words: &str) -> bool {
    let w = words.to_lowercase();
    ["bossa", "jazz", "latin", "brazil"].iter().any(|s| w.contains(s))
}

/// Intensity as stroke loudness: a plain gain (0.72 at 0, 1.19 at 1, so every
/// stroke, accents too, moves with it), rounded off near the top so a loud
/// part keeps its accents instead of all landing on 127.
pub fn intensity_vel(v: u8, intensity: f32) -> u8 {
    let x = v as f64 * (0.72 + 0.47 * intensity.clamp(0.0, 1.0) as f64);
    let knee = 104.0;
    let y = if x > knee { knee + 23.0 * (1.0 - (-(x - knee) / 23.0).exp()) } else { x };
    y.round().clamp(1.0, 127.0) as u8
}

/// Bars where the drummer fills: the last bar before a different section,
/// and every N bars when asked.
fn fill_bars_for(part: &DrumPart, bars: u32, leads_elsewhere: bool) -> Vec<u32> {
    let f = part.fill.to_lowercase();
    let mut out = Vec::new();
    if f.contains("none") {
        return out;
    }
    if let Some(n) = f.split("every").nth(1).and_then(|r| r.trim().split(|c: char| !c.is_ascii_digit()).next()).and_then(|x| x.parse::<u32>().ok()) {
        if n >= 1 {
            let mut b = n;
            while b < bars {
                out.push(b - 1);
                b += n;
            }
        }
    }
    if (f.contains("end") || f.is_empty()) && leads_elsewhere {
        out.push(bars - 1);
    }
    out.sort();
    out.dedup();
    out
}

/// The drum pattern for one occurrence, in quarter-note beats from the section start.
pub fn section_drums(song: &Song, sec: &Section, part: &DrumPart, nth: usize, leads_elsewhere: bool, after_other: bool, seed: u64) -> Result<(Pattern, Vec<String>)> {
    let qpb = sec.quarters_per_bar();
    let mut p = Pattern::new(sec.tempo, (sec.meter[0], sec.meter[1]), sec.bars);
    p.beats = qpb * sec.bars as f64;
    let mut said = Vec::new();
    let fills = fill_bars_for(part, sec.bars, leads_elsewhere);
    let mut real_fill_used = vec![false; sec.bars as usize];
    let mut style_words = format!("{} {}", song.style, part.words);
    if let Some(id) = &part.groove {
        let ix = index()?;
        let fi = ix.find(id).with_context(|| format!("no groove '{id}' in the library; find one with find_grooves"))?;
        let rec = recording(fi, part.start_bar)?;
        if (rec.bpb - qpb).abs() > 1e-6 {
            bail!("groove '{id}' is in {}/{} but section '{}' is in {}/{}; pick a groove in the section's meter", fi.meter.0, fi.meter.1, sec.id, sec.meter[0], sec.meter[1]);
        }
        let mut hits = Vec::new();
        let base = nth * sec.bars as usize;
        style_words.push(' ');
        style_words.push_str(&fi.entry.full_style);
        let mut fill_k = mix(seed, 7) as usize;
        for b in 0..sec.bars {
            let to = b as f64 * qpb;
            if fills.contains(&b) && !rec.fills.is_empty() {
                // The drummer's own fill; a quiet part plays only its end
                // (the last beat, or two) after its ordinary bar.
                let fb = rec.fills[fill_k % rec.fills.len()];
                fill_k += 1;
                let tail = if part.intensity < 0.35 { 1.0 } else if part.intensity < 0.6 { 2.0 } else { qpb };
                let cut = (qpb - tail.min(qpb)).max(0.0) - 0.08;
                if cut > 0.0 {
                    let src = rec.plain[(base + b as usize) % rec.plain.len()];
                    copy_bar_span(&rec.pat, rec.bpb, src, to, Some(rec.lean), (f64::NEG_INFINITY, cut), &mut hits);
                }
                copy_bar_span(&rec.pat, rec.bpb, fb, to, Some(rec.lean), (if cut > 0.0 { cut } else { f64::NEG_INFINITY }, f64::INFINITY), &mut hits);
                real_fill_used[b as usize] = true;
            } else {
                let src = rec.plain[(base + b as usize) % rec.plain.len()];
                copy_bar_at(&rec.pat, rec.bpb, src, to, Some(rec.lean), &mut hits);
            }
        }
        p.hits = hits;
        p.grid = rec.pat.grid;
        if part.tightness.is_some() || part.dynamics.is_some() || part.feel.is_some() {
            let c = controls(part);
            p = band::feel::humanize(&band::flatten(&p), &fi.entry.full_style, &c, seed);
        }
        if (fi.bpm - sec.tempo).abs() > fi.bpm * 0.2 {
            said.push(format!("groove '{id}' was recorded at {:.0} bpm and plays here at {:.0}", fi.bpm, sec.tempo));
        }
    } else if let Some(tab) = &part.tab {
        let t = band::tab::from_tab(tab).map_err(|e| anyhow::anyhow!("section '{}': the drum tab cannot be read: {e:#}", sec.id))?;
        let tbpb = t.beats_per_bar();
        if (tbpb - qpb).abs() > 1e-6 {
            bail!("section '{}': the tab is in {}/{} but the section is in {}/{}", sec.id, t.meter.0, t.meter.1, sec.meter[0], sec.meter[1]);
        }
        let tb = t.bars().max(1);
        let mut hits = Vec::new();
        for b in 0..sec.bars {
            copy_bar(&t, tbpb, b % tb, b as f64 * qpb, &mut hits);
        }
        p.hits = hits;
        p.grid = t.grid;
        p.sort();
        if band::feel::off_grid(&p, 0.01).is_empty() {
            p = band::feel::humanize(&p, &song.style, &controls(part), seed);
        }
    } else {
        bail!("section '{}': the drum part needs a groove or a tab", sec.id);
    }
    p.sort();
    for e in &part.edits {
        match band::edit::apply(&p, e, seed) {
            Some(q) => p = q,
            None => bail!("section '{}': no drum edit called '{e}'; edits: half time, double time, ride, simpler, busier, swing, swing 16, softer", sec.id),
        }
    }
    let ln = (sec.tempo / 60.0) / 1000.0; // beats per ms
    for b in &fills {
        if !real_fill_used[*b as usize] {
            let beats = if part.intensity < 0.35 { 1.0 } else if part.intensity < 0.8 { 2.0 } else { qpb.min(4.0) };
            p = band::edit::add_fill(&p, *b, beats, mix(seed, *b as u64));
        }
    }
    // Loudness: intensity scales the strokes, so the kit's velocity layers change.
    for h in &mut p.hits {
        h.vel = intensity_vel(h.vel, part.intensity);
    }
    // No stroke far louder or far off the grid next to the drummer's own.
    p = band::edit::keep_in_range(&p, &fills, part.intensity.clamp(0.0, 1.0) as f64);
    let groove_crashes = p.hits.iter().any(|h| h.beat.abs() < 0.12 && matches!(h.key, 49 | 52 | 55 | 57));
    // A soft style played quietly marks a new section without a cymbal; the
    // part's `crash` is on by default, so it does not ask for one there.
    let wants_crash = part.crash && !(soft_style(&style_words) && part.intensity < 0.5);
    if wants_crash && after_other && !groove_crashes {
        // The right hand moves to the crash: the hat or ride on the one goes.
        // The crash is as loud as the groove's strong strokes, never louder than its loudest.
        let (q, top) = band::edit::groove_level(&p, None).unwrap_or((90.0, 110.0));
        let cv = (q * (1.05 + 0.25 * part.intensity as f64)).min(top).round().clamp(1.0, 127.0) as u8;
        let mut kv: Vec<f64> = p.hits.iter().filter(|h| Inst::of(h.key) == Some(Inst::Kick)).map(|h| h.vel as f64).collect();
        let kick_v = band::edit::quantile(&mut kv, 0.8).unwrap_or(cv as f64).min(cv as f64) as u8;
        p.hits.retain(|h| !(h.beat.abs() < 0.12 && matches!(Inst::of(h.key), Some(Inst::Hat | Inst::Ride))));
        let off = ((mix(seed, 55) % 1000) as f64 / 1000.0 - 0.6) * 8.0 * ln;
        p.hits.push(DrumHit { beat: off.max(-0.02), key: 55, vel: cv });
        if !p.hits.iter().any(|h| h.key == 36 && h.beat.abs() < 0.1) {
            p.hits.push(DrumHit { beat: off.max(-0.02) + 2.0 * ln, key: 36, vel: kick_v.max(1) });
        }
    }
    p.sort();
    // Fill hits from a recording can spill past the bar; keep inside the section (with a little lead-in).
    let end = p.beats;
    p.hits.retain(|h| h.beat < end - 0.06 && h.beat > -0.1);
    Ok((p, said))
}

fn controls(part: &DrumPart) -> band::feel::Controls {
    let mut c = band::feel::Controls::default();
    if let Some(t) = part.tightness {
        c.tightness = t.clamp(0.0, 1.0);
    }
    if let Some(d) = part.dynamics {
        c.dynamics = d.clamp(0.0, 1.0);
    }
    if let Some(f) = part.feel {
        c.feel = f.clamp(-1.0, 1.0);
    }
    c
}

/// Bass notes for one occurrence, in section ticks (start may be a little negative: pushed).
/// Bass styles with a steady pulse of their own (they do not thin out to a sparse kick).
pub const PULSE_STYLES: [&str; 4] = ["root8", "root5", "walking", "waltz"];

/// The bass notes of one occurrence. With `follow_kick`, a pulse style over a
/// sparse kick (under 3 notes a bar) keeps its own pulse instead.
pub fn section_bass(sec: &Section, part: &BassPart, drums: Option<&Pattern>, chords: &[(u64, Chord)], seed: u64) -> Result<Vec<(f64, f64, u8, u8)>> {
    // (start_tick, len_ticks, key, vel), ticks as f64 to keep human offsets.
    if !part.notes.is_empty() {
        let sc = part.vel as f64 / 90.0;
        let oct = 12 * part.octave as i32;
        return Ok(part.notes.iter().map(|n| (n.at as f64, n.len as f64, (n.key as i32 + oct).clamp(0, 127) as u8, (n.vel as f64 * sc).round().clamp(1.0, 127.0) as u8)).collect());
    }
    let name = part.style.clone().unwrap_or_else(|| "root8".into());
    let styles = band::bass::builtin_styles();
    let Some(style) = styles.iter().find(|s| s.name == name) else {
        bail!("no bass style '{name}'; styles: {}", styles.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", "))
    };
    if chords.is_empty() {
        bail!("section '{}' has no chords, so the bass style has nothing to follow; set chords or write bass notes", sec.id);
    }
    let bt = sec.bar_ticks();
    // band wants one chord per bar: the chord on each downbeat.
    let per_bar: Vec<band::bass::Chord> = (0..sec.bars as u64)
        .map(|b| {
            let c = chord_at(chords, b * bt).unwrap();
            let name = format!("{}{}", pc_name(c.root), if c.third() == Some(3) { "m" } else { "" });
            let slash = if c.bass != c.root { format!("/{}", pc_name(c.bass)) } else { String::new() };
            band::bass::parse_chord(&format!("{name}{slash}")).unwrap()
        })
        .collect();
    let mut o = band::bass::BassOptions::default();
    o.busier = part.busier;
    o.simpler = part.simpler;
    o.octave_jumps = part.octave_jumps;
    o.follow_kick = part.follow_kick && drums.is_some();
    let qpb = sec.quarters_per_bar();
    let mut notes = band::bass::generate_with_kick(style, &per_bar, sec.tempo, qpb, sec.bars, &o, if o.follow_kick { drums } else { None }, seed);
    // A steady-pulse style over a sparse kick (a half-time groove) would play
    // only a note or two a bar: keep the style's own pulse then.
    if o.follow_kick && PULSE_STYLES.contains(&name.as_str()) && (notes.len() as f64) < 3.0 * sec.bars as f64 {
        o.follow_kick = false;
        notes = band::bass::generate_with_kick(style, &per_bar, sec.tempo, qpb, sec.bars, &o, None, seed);
    }
    let mut out = Vec::new();
    let tq = TPQ as f64;
    let vscale = part.vel as f64 / 90.0;
    for n in notes {
        let t = n.beat * tq;
        // A chord that changes inside the bar: move the note with it. Notes
        // pushed just ahead of a barline belong to the bar after it.
        let on_grid = (t.max(0.0) + tq / 8.0) as u64;
        let bar = (on_grid / bt).min(sec.bars as u64 - 1);
        let at_bar = chord_at(chords, bar * bt).unwrap();
        let now = chord_at(chords, on_grid).unwrap();
        let mut key = n.key as i32;
        if now.name != at_bar.name {
            let shift = (now.bass as i32 - at_bar.bass as i32).rem_euclid(12);
            key += if shift > 6 { shift - 12 } else { shift };
            while key < 28 {
                key += 12;
            }
            while key > 55 {
                key -= 12;
            }
        }
        key += 12 * part.octave as i32;
        while key < 24 {
            key += 12;
        }
        while key > 67 {
            key -= 12;
        }
        let vel = (n.vel as f64 * vscale).round().clamp(1.0, 127.0) as u8;
        out.push((t, n.len * tq, key as u8, vel));
    }
    Ok(out)
}

fn pc_name(pc: u8) -> &'static str {
    ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"][pc as usize % 12]
}

/// A comping event: start and length in ticks, accent 0..1, strum direction
/// (1 down, -1 up, 0 played together).
struct Ev {
    at: u64,
    len: u64,
    acc: f32,
    dir: i8,
    arp: Option<usize>,
}

fn comp_events(name: &str, sec: &Section, bar: u32) -> Result<Vec<Ev>> {
    let bt = sec.bar_ticks();
    let e8 = TPQ / 2;
    let n8 = (bt / e8) as usize;
    let beat = sec.beat_ticks();
    let nb = sec.meter[0] as u64;
    let ev = |at: u64, len: u64, acc: f32, dir: i8| Ev { at, len, acc, dir, arp: None };
    let mut v: Vec<Ev> = Vec::new();
    match name {
        "strum8" => {
            for i in 0..n8 {
                let down = i % 2 == 0;
                let acc = if i == 0 { 1.0 } else if down { 0.85 } else { 0.62 };
                v.push(ev(i as u64 * e8, e8 - 30, acc, if down { 1 } else { -1 }));
            }
        }
        "ballad" => {
            let pos: Vec<usize> = if n8 == 8 { vec![0, 2, 3, 5, 6, 7] } else { (0..n8).filter(|i| i % 2 == 0 || *i == n8 - 1).collect() };
            for (j, i) in pos.iter().enumerate() {
                let down = i % 2 == 0;
                let next = pos.get(j + 1).copied().unwrap_or(n8);
                v.push(ev(*i as u64 * e8, (next - i) as u64 * e8 - 30, if *i == 0 { 1.0 } else if down { 0.8 } else { 0.6 }, if down { 1 } else { -1 }));
            }
        }
        "power8" => {
            for i in 0..n8 {
                let acc = if i == 0 { 1.0 } else if i % 2 == 0 { 0.85 } else { 0.72 };
                v.push(ev(i as u64 * e8, e8 * 6 / 10, acc, 1));
            }
        }
        "held" => v.push(ev(0, bt, 0.85, 1)),
        "halves" => {
            let half = if nb % 2 == 0 { bt / 2 } else { bt };
            let mut t = 0;
            while t < bt {
                v.push(ev(t, half - 20, if t == 0 { 0.95 } else { 0.8 }, 1));
                t += half;
            }
        }
        "stabs" => {
            for b in 0..nb {
                if b % 2 == 1 || (nb == 3 && b == 2) {
                    v.push(ev(b * beat, beat / 3, 0.85, 0));
                }
            }
        }
        "offbeat" => {
            for i in 0..n8 {
                if i % 2 == 1 {
                    v.push(ev(i as u64 * e8, e8 * 2 / 3, 0.8, -1));
                }
            }
        }
        "pump8" => {
            for i in 0..n8 {
                v.push(ev(i as u64 * e8, e8 * 8 / 10, if i % 2 == 0 { 0.85 } else { 0.7 }, 0));
            }
        }
        "arp8" | "arp16" => {
            let step = if name == "arp8" { e8 } else { e8 / 2 };
            let n = (bt / step) as usize;
            for i in 0..n {
                v.push(Ev { at: i as u64 * step, len: step * 3, acc: if i == 0 { 0.95 } else if i % 2 == 0 { 0.8 } else { 0.7 }, dir: 0, arp: Some(i) });
            }
        }
        "bossa" => {
            let s16 = TPQ / 4;
            let pos: &[u64] = if bar % 2 == 0 { &[0, 6, 12] } else { &[4, 10] };
            for p in pos {
                if p * s16 < bt {
                    v.push(ev(p * s16, s16 * 3, 0.75, 0));
                }
            }
        }
        "charleston" => {
            v.push(ev(0, beat * 3 / 4, 0.85, 0));
            if nb >= 2 {
                v.push(ev(beat + beat / 2, beat / 2, 0.75, 0));
            }
        }
        other => bail!("no comping pattern '{other}'; patterns: {}", crate::model::COMPS.iter().map(|c| c.0).collect::<Vec<_>>().join(", ")),
    }
    Ok(v)
}

/// Comped notes for one occurrence: (start_tick, len_ticks, key, vel, dir).
fn section_comp(sec: &Section, src: &str, part: &NotePart, chords: &[(u64, Chord)], prev: &mut Option<Vec<u8>>) -> Result<Vec<(f64, f64, u8, u8, i8)>> {
    let comp = part.comp.as_deref().unwrap_or("strum8");
    if chords.is_empty() {
        bail!("section '{}' has no chords for the {src} to comp over; set chords or write notes", sec.id);
    }
    let bt = sec.bar_ticks();
    let guitarish = part.instrument.ends_with("guitar");
    let centre = match src {
        "lead" => 72,
        _ => 64,
    } + 12 * part.octave as i32;
    let mut out = Vec::new();
    for bar in 0..sec.bars {
        for e in comp_events(comp, sec, bar)? {
            let at = bar as u64 * bt + e.at;
            let ch = chord_at(chords, at).unwrap();
            // Held notes stop at the next chord change.
            let next_change = chords.iter().map(|c| c.0).find(|t| *t > at).unwrap_or(sec.ticks());
            let len = e.len.min(next_change - at).max(30);
            let mut voicing: Vec<u8> = if guitarish {
                let pc = power(ch);
                let mut v = guitar_voicing(if comp == "power8" { &pc } else { ch });
                if part.octave != 0 {
                    v = v.into_iter().map(|k| (k as i32 + 12 * part.octave as i32).clamp(28, 100) as u8).collect();
                }
                v
            } else {
                let v = keys_voicing(ch, prev.as_deref(), centre);
                *prev = Some(v.clone());
                v
            };
            if comp == "strum8" && guitarish && e.dir < 0 {
                // Up strokes catch the top strings only.
                let k = voicing.len().saturating_sub(3).min(2);
                voicing.drain(0..k);
            }
            let vel = (part.vel as f32 * (0.55 + 0.45 * e.acc)).round().clamp(1.0, 127.0) as u8;
            if let Some(i) = e.arp {
                let n = voicing.len().max(1);
                let cyc = 2 * n - 2;
                let j = if cyc == 0 { 0 } else { i % cyc };
                let k = if j < n { voicing[j] } else { voicing[cyc - j] };
                out.push((at as f64, len as f64, k, vel, 0));
            } else {
                for k in voicing {
                    out.push((at as f64, len as f64, k, vel, e.dir));
                }
            }
        }
    }
    Ok(out)
}

fn power(c: &Chord) -> Chord {
    Chord { name: format!("{}5", pc_name(c.root)), root: c.root, bass: c.root, ivals: vec![0, 7] }
}

pub fn default_instrument(src: &str) -> &'static str {
    match src {
        "keys" => "keys",
        "lead" => "lead",
        "bass" => "bass",
        _ => "guitar",
    }
}

/// Everything the band plays, from the start of the order to the end.
pub fn perform(song: &Song) -> Result<Performance> {
    song.check()?;
    if song.order.is_empty() {
        bail!("the song has no order yet; set it with set_song (order: [\"intro\", \"verse\", ...])");
    }
    let mut perf = Performance::default();
    let mut t = 0.0;
    let mut nth: BTreeMap<String, usize> = BTreeMap::new();
    let mut prev_voicing: BTreeMap<String, Option<Vec<u8>>> = BTreeMap::new();
    // The voice each lane played last (for the ending), and the drums' level.
    let mut last_voice: BTreeMap<&str, String> = BTreeMap::new();
    let mut last_drum_db = 0.0f32;
    // How loud the last section's drums play (strong strokes, loudest).
    let mut last_drum_level = (100.0f64, 120.0f64);
    for (i, id) in song.order.iter().enumerate() {
        let sec = song.section(id).unwrap();
        let k = *nth.get(id).unwrap_or(&0);
        nth.insert(id.clone(), k + 1);
        let len = sec.seconds();
        perf.placed.push(Placed { id: id.clone(), index: i, nth: k, start_s: t, len_s: len, bars: sec.bars, tempo: sec.tempo, meter: sec.meter });
        let next_other = song.order.get(i + 1).map(|n| n != id).unwrap_or(song.ending == "ring");
        let after_other = i > 0 && song.order[i - 1] != *id;
        let chords = sec.chord_track()?;
        let ts = sec.tick_s();
        let qs = 60.0 / sec.tempo;
        let mut drum_pat = None;
        if let Some(d) = &sec.drums {
            let (p, said) = match section_drums(song, sec, d, k, next_other, after_other, seed_for(song.seed, k, &format!("drums@{id}"))) {
                Ok(x) => x,
                Err(e) => {
                    let msg = format!("'{}': the drums are skipped: {e:#}", sec.id);
                    if !perf.notes_for_agent.contains(&msg) {
                        perf.notes_for_agent.push(msg);
                    }
                    (Pattern::new(sec.tempo as f64, (sec.meter[0], sec.meter[1]), sec.bars as u32), vec![])
                }
            };
            for h in &p.hits {
                perf.drums.push(TimedHit { time_s: (t + h.beat * qs).max(0.0), key: h.key, vel: h.vel });
                perf.drum_db.push(d.level_db);
                perf.drum_beats.push((i, h.beat, h.key, h.vel));
            }
            perf.notes_for_agent.extend(said);
            if let Some(l) = band::edit::groove_level(&p, None) {
                last_drum_level = l;
            }
            drum_pat = Some(p);
            last_drum_db = d.level_db;
        }
        if let Some(b) = &sec.bass {
            let notes = if b.notes.is_empty() && chords.is_empty() {
                let msg = format!("'{}': bass is silent until the part has chords", sec.id);
                if !perf.notes_for_agent.contains(&msg) {
                    perf.notes_for_agent.push(msg);
                }
                vec![]
            } else {
                match section_bass(sec, b, drum_pat.as_ref(), &chords, seed_for(song.seed, k, &format!("bass@{id}"))) {
                    Ok(n) => n,
                    Err(e) => {
                        let msg = format!("'{}': the bass is skipped: {e:#}", sec.id);
                        if !perf.notes_for_agent.contains(&msg) {
                            perf.notes_for_agent.push(msg);
                        }
                        vec![]
                    }
                }
            };
            let voice = with_db("bass".into(), b.level_db);
            last_voice.insert("bass", voice.clone());
            let e = perf.notes.entry(voice).or_insert_with(|| ("bass".into(), vec![]));
            for (at, l, key, vel) in notes {
                e.1.push(Note { start_s: (t + at * ts).max(0.0), dur_s: (l * ts).max(0.02), key, vel });
            }
        }
        for src in NOTE_PARTS {
            let Some(p) = sec.parts.get(src) else { continue };
            let notes: Vec<(f64, f64, u8, u8, i8)> = if !p.notes.is_empty() {
                let sc = p.vel as f64 / 90.0;
                p.notes.iter().map(|n: &WNote| (n.at as f64, n.len as f64, n.key, (n.vel as f64 * sc).round().clamp(1.0, 127.0) as u8, 0)).collect()
            } else {
                match section_comp(sec, src, p, &chords, prev_voicing.entry(src.to_string()).or_default()) {
                    Ok(n) => n,
                    Err(e) => {
                        let msg = if chords.is_empty() { format!("'{}': the {src} is silent until the part has chords (or written notes)", sec.id) } else { format!("'{}': the {src} is skipped: {e:#}", sec.id) };
                        if !perf.notes_for_agent.contains(&msg) {
                            perf.notes_for_agent.push(msg);
                        }
                        vec![]
                    }
                }
            };
            // A lane may change instrument between sections (keys in the verse, organ in the
            // chorus): each instrument after the lane's first gets its own voice "lane/instrument",
            // summed into the lane's stem.
            let first = perf.notes.iter().find(|(k, _)| lane_of(k) == src).map(|(_, v)| v.0.clone());
            let voice = match first {
                Some(first) if first != p.instrument => format!("{src}/{}", p.instrument),
                _ => src.to_string(),
            };
            let voice = with_db(voice, p.level_db);
            last_voice.insert(src, voice.clone());
            let e = perf.notes.entry(voice).or_insert_with(|| (p.instrument.clone(), vec![]));
            let mut rng = inst::Rng::new(seed_for(song.seed, k, &format!("{src}@{id}")));
            // Strums: the guitarist's hand crosses the strings in the stroke's direction.
            let mut j = 0;
            while j < notes.len() {
                let mut g = j + 1;
                while g < notes.len() && notes[g].0 == notes[j].0 {
                    g += 1;
                }
                let dir = notes[j].4;
                let mut chord: Vec<_> = notes[j..g].to_vec();
                chord.sort_by_key(|n| n.2);
                if dir < 0 {
                    chord.reverse();
                }
                let vel = chord.iter().map(|n| n.3 as f64).sum::<f64>() / chord.len() as f64 / 127.0;
                let step = if dir != 0 && chord.len() > 1 { (0.011 - 0.005 * vel) * (1.0 + 0.2 * rng.s() as f64) } else { 0.0 };
                for (s, n) in chord.iter().enumerate() {
                    let shade = if dir < 0 { 1.0 - 0.3 * s as f64 / chord.len() as f64 } else { 1.0 - 0.12 * s as f64 / chord.len() as f64 };
                    e.1.push(Note {
                        start_s: (t + n.0 * ts + s as f64 * step).max(0.0),
                        dur_s: (n.1 * ts).max(0.02),
                        key: n.2,
                        vel: (n.3 as f64 * shade).round().clamp(1.0, 127.0) as u8,
                    });
                }
                j = g;
            }
        }
        perf.takes.extend(crate::takes::place(sec, k, t, song.dir.as_deref())?);
        t += len;
    }
    perf.end_s = t;
    let last = song.section(song.order.last().unwrap()).unwrap();
    let qs = 60.0 / last.tempo;
    perf.total_s = t + 3.0;
    if song.ending == "ring" {
        // One last hit on the home chord, together, left to ring.
        let home = key_chord(&song.key);
        let ring_s = last.bar_ticks() as f64 * last.tick_s();
        let mut rng = inst::Rng::new(seed_for(song.seed, 9999, "ending"));
        if last.drums.is_some() {
            // As loud as the band was playing, not louder than its loudest stroke.
            let (q, top) = last_drum_level;
            let v = |k: f64| (q * k).min(top).round().clamp(1.0, 127.0) as u8;
            perf.drums.push(TimedHit { time_s: t + 0.002 * rng.s() as f64, key: 55, vel: v(1.2) });
            perf.drums.push(TimedHit { time_s: t + 0.003 + 0.002 * rng.s() as f64, key: 57, vel: v(1.12) });
            perf.drums.push(TimedHit { time_s: t + 0.004, key: 36, vel: v(1.18) });
            perf.drum_db.extend([last_drum_db; 3]);
        }
        if let Some(e) = last_voice.get("bass").and_then(|v| perf.notes.get_mut(v)) {
            let mut k = 28 + (home.root as i32 - 4).rem_euclid(12);
            if k > 35 {
                k -= 0;
            }
            e.1.push(Note { start_s: t + 0.006, dur_s: ring_s * 1.5, key: k as u8, vel: 100 });
        }
        for src in ["guitar", "keys"] {
            if let Some(e) = last_voice.get(src).and_then(|v| perf.notes.get_mut(v)) {
                let v = if e.0 == "guitar" { guitar_voicing(&home) } else { keys_voicing(&home, None, 64) };
                for (s, k) in v.iter().enumerate() {
                    e.1.push(Note { start_s: t + 0.004 + s as f64 * 0.012, dur_s: ring_s * 1.5, key: *k, vel: 96 });
                }
            }
        }
        perf.total_s = t + ring_s * 1.5 + 3.5;
        let _ = qs;
    }
    for (_, (_, v)) in perf.notes.iter_mut() {
        v.sort_by(|a, b| a.start_s.partial_cmp(&b.start_s).unwrap().then(a.key.cmp(&b.key)));
    }
    Ok(perf)
}
