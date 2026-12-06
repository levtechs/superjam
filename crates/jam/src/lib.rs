//! From something just played to a band playing along with it.
//!
//! - `keep`: a rough stretch of what was played becomes a clip cut on bar
//!   lines, pulled onto the beat if wanted, that loops cleanly. Along the way
//!   the tempo, the key and the chords of each bar are read from it.
//! - `band_for`: drummers' grooves that fit the way it was played and bass
//!   styles to go with them, best first, so the first pick can start at once
//!   and the others are one click away.
//! - `section`: all of that as a section of a song, so a jam is already the
//!   first part of a song an agent can build on.

pub mod chords;

use anyhow::{Context, Result, bail};
use capture::keep::KeepOptions;
use capture::phrase::{PhraseParams, phrases};

/// How SuperJam cuts playing into phrases. A pause has to last longer here than in `capture`'s own
/// default (1 s): slow, spaced-out chords (a strum every two beats at 80 bpm is 1.5 s apart) are one
/// phrase, not one phrase per chord. Two ideas played within two seconds of each other come out as
/// one phrase, which the person can cut by marking a stretch on the tape.
pub fn phrase_params() -> PhraseParams {
    PhraseParams { max_gap_s: 2.2, ..PhraseParams::default() }
}

use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;

/// How to keep a phrase.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Options {
    /// A style word for the band ("rock", "bossa", "funk"). None lets the
    /// playing decide.
    #[serde(default)]
    pub genre: Option<String>,
    /// The tempo of the beat that was sounding while this was played, if one
    /// was. The phrase is then cut to that tempo and not guessed.
    #[serde(default)]
    pub known_bpm: Option<f64>,
    /// Pull the playing onto the beat.
    #[serde(default = "yes")]
    pub tighten: bool,
    #[serde(default = "four")]
    pub beats_per_bar: u32,
    /// A moment in the audio (seconds) known to be a bar line of the beat
    /// that was sounding. Bar one is then taken from it and not guessed.
    #[serde(default)]
    pub bar_line: Option<f64>,
    /// When the same thing was played round several times, keep the cleanest
    /// pass and not all of them.
    #[serde(default = "yes")]
    pub best_pass: bool,
    /// Keep exactly the stretch given, not the whole phrase around it.
    #[serde(default)]
    pub exact: bool,
    /// Tempos the person has played their other ideas at (bpm). When the reading's own winner is not
    /// one of them but a well-supported other reading is, that reading wins: a person tends to play at
    /// their own tempo, and strummed chords are easily read at double, half or 4:3 of it.
    #[serde(default)]
    pub hint_bpm: Vec<f64>,
}

fn yes() -> bool {
    true
}

fn four() -> u32 {
    4
}

impl Default for Options {
    fn default() -> Self {
        Options { genre: None, known_bpm: None, tighten: true, beats_per_bar: 4, bar_line: None, best_pass: true, exact: false, hint_bpm: Vec::new() }
    }
}

/// A kept phrase and what was read from it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Take {
    pub id: String,
    /// The loop-ready clip: exactly `bars` bars at `bpm`. Path inside the
    /// session folder.
    pub file: String,
    /// The same stretch exactly as it was played.
    pub played_file: String,
    pub bpm: f64,
    pub bars: u32,
    pub beats_per_bar: u32,
    /// "E minor".
    pub key: String,
    /// 0 to 1: how clearly that key won.
    pub key_sure: f32,
    /// Chords by bar, "Em | C | G D | %".
    pub chords: String,
    /// 0 to 1: how well the chords matched on average.
    pub chords_sure: f32,
    /// The same chords bar by bar, each with the beat it starts on (bar times in seconds into the
    /// audio given to `keep`).
    #[serde(default)]
    pub chord_bars: Vec<chords::Bar>,
    /// Other tempos the playing could be read at, most likely first.
    pub other_tempos: Vec<f64>,
    /// The loop's tempo when this was played over a loop but kept at its own tempo: the card offers it apart.
    #[serde(default)]
    pub loop_bpm: Option<f64>,
    /// Played along with the drummer and kept at the drummer's tempo: the tempo is known, not guessed.
    #[serde(default)]
    pub with_drummer: bool,
    /// A melody or riff of single notes, as opposed to chords.
    pub single_line: bool,
    /// 0 straight to 1 fully swung.
    pub swing: f32,
    /// Notes or strums per beat.
    pub density: f32,
    /// Each attack: beats from the start of the clip, and how hard (0 to 1).
    pub onsets: Vec<(f64, f32)>,
    pub tightened: bool,
    /// How far attacks were moved to sit on the beat: typical and largest, ms.
    pub moved_ms: (f32, f32),
    /// Where the phrase lay in the audio it was cut from, seconds.
    pub from_s: f64,
    pub to_s: f64,
    /// How long keeping took, ms.
    pub took_ms: f64,
    pub rate: u32,
    /// When the same thing was played several times: (the pass kept, of how many).
    #[serde(default)]
    pub pass: Option<(u32, u32)>,
}

impl Take {
    pub fn seconds(&self) -> f64 {
        self.bars as f64 * self.beats_per_bar as f64 * 60.0 / self.bpm
    }

    /// The key as a chord name, the way a song stores its key: "Em", "A".
    pub fn key_chord(&self) -> String {
        key_chord(&self.key)
    }

    /// One or two plain sentences about what was kept.
    pub fn says(&self) -> String {
        let mut s = format!(
            "Kept {} bar{} at {:.0} bpm in {}: {}.",
            self.bars,
            if self.bars == 1 { "" } else { "s" },
            self.bpm,
            self.key,
            self.chords
        );
        if let Some((n, of)) = self.pass {
            s.push_str(&format!(" You played it {of} times; this is pass {n}, the cleanest."));
        }
        if self.tightened && self.moved_ms.1 >= 1.0 {
            s.push_str(&format!(" Timing tightened by {:.0} ms on average, {:.0} ms at most.", self.moved_ms.0, self.moved_ms.1));
        }
        if let Some(o) = self.other_tempos.first() {
            s.push_str(&format!(" If the tempo is wrong, it may be {o:.0}."));
        }
        s
    }
}

/// The chord of a key ("E minor" is "Em"), the song's spelling.
pub fn key_chord(key: &str) -> String {
    let mut w = key.split_whitespace();
    let note = w.next().unwrap_or("E");
    let minor = w.next().map(|m| m.starts_with("min")).unwrap_or(false);
    format!("{note}{}", if minor { "m" } else { "" })
}

/// The root and whether it is minor, from a chord label of any spelling.
fn plain_chord(label: &str) -> Option<String> {
    let mut c = label.chars();
    let first = c.next()?.to_ascii_uppercase();
    if !('A'..='G').contains(&first) {
        return None;
    }
    let mut out = first.to_string();
    let rest: String = c.collect();
    let rest = match rest.chars().next() {
        Some('#') | Some('b') => {
            out.push(rest.chars().next().unwrap());
            &rest[1..]
        }
        _ => &rest[..],
    };
    let low = rest.to_ascii_lowercase();
    if (low.starts_with('m') && !low.starts_with("maj")) || low.starts_with(":min") {
        out.push('m');
    }
    Some(out)
}

/// A label the song understands, or None.
fn song_chord(label: &str) -> Option<String> {
    let l = label.trim();
    if l.is_empty() {
        return None;
    }
    if song::theory::parse_chord(l).is_ok() {
        return Some(l.to_string());
    }
    plain_chord(l).filter(|p| song::theory::parse_chord(p).is_ok())
}

/// Turns a kept loop so that it starts `bars` bars later: what was its first
/// bar becomes bar `bars`. Used when a take was played over a loop and did not
/// start at the loop's first bar.
pub fn rotate(session: &Path, take: &Take, bars: u32) -> Result<()> {
    let n = take.bars.max(1);
    let k = bars % n;
    if k == 0 {
        return Ok(());
    }
    let path = session.join(&take.file);
    let snd = kit::sound_file::read(&path)?;
    let rate = snd.rate;
    let mut x: Vec<f32> = snd.mono();
    if x.is_empty() {
        return Ok(());
    }
    let by = (x.len() as u64 * k as u64 / n as u64) as usize;
    x.rotate_right(by);
    write_wav(&path, &x, rate)
}

fn write_wav(path: &Path, x: &[f32], rate: u32) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let spec = hound::WavSpec { channels: 1, sample_rate: rate, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(path, spec)?;
    for s in x {
        w.write_sample(*s)?;
    }
    w.finalize()?;
    Ok(())
}

fn next_id(dir: &Path) -> String {
    let mut n = 1;
    loop {
        let id = format!("t{n}");
        if !dir.join(format!("{id}.wav")).exists() {
            return id;
        }
        n += 1;
    }
}

/// When the stretch holds the same thing played several times, keeps only the
/// cleanest pass. Returns it with (which pass, of how many).
/// Whether the passes play the same chords: the root read in each bar of each
/// pass against the first pass. Passes that differ (a turnaround, a second
/// half) are parts of one longer phrase and not repeats of a short one, even
/// when their rhythm is the same.
fn passes_alike(k: &capture::keep::Kept, ranges: &[(f64, f64)], bars_per: u32) -> bool {
    let root_in = |a: f64, b: f64| -> Option<usize> {
        let mut by_root = [0.0f64; 12];
        for c in &k.analysis.chords {
            let over = (b.min(c.end) - a.max(c.start)).max(0.0);
            if let (true, Some((root, _))) = (over > 0.0, c.chord.as_ref()) {
                by_root[*root as usize % 12] += over;
            }
        }
        let (i, v) = by_root.iter().enumerate().max_by(|x, y| x.1.total_cmp(y.1))?;
        (*v > 0.25 * (b - a)).then_some(i)
    };
    let roots: Vec<Vec<Option<usize>>> = ranges
        .iter()
        .map(|&(s, e)| {
            let bar = (e - s) / bars_per.max(1) as f64;
            (0..bars_per).map(|i| root_in(s + i as f64 * bar, s + (i + 1) as f64 * bar)).collect()
        })
        .collect();
    let (mut same, mut all) = (0usize, 0usize);
    for pass in &roots[1..] {
        for (x, y) in roots[0].iter().zip(pass) {
            if let (Some(x), Some(y)) = (x, y) {
                all += 1;
                same += (x == y) as usize;
            }
        }
    }
    all == 0 || same as f64 >= 0.8 * all as f64
}

fn cleanest_pass(k: &capture::keep::Kept, rate: u32, ko: &KeepOptions) -> Option<(capture::keep::Kept, (u32, u32), (f64, f64))> {
    let grid = k.analysis.grid.as_ref()?;
    let lp = k.loop_clip.as_ref()?;
    if lp.bars < 4 {
        return None;
    }
    let found = capture::repeats::split_repeats(&k.audio, rate, grid, &k.analysis.onsets, k.selection.start, k.selection.end, 8);
    if std::env::var("SJ_DEBUG").is_ok() {
        eprintln!("repeats: {found:?} (selection {:.2}..{:.2}, bars {})", k.selection.start, k.selection.end, lp.bars);
    }
    let (bars_per, ranges) = found?;
    // Two passes are as likely one phrase with a repeated figure as two tries: keep it whole.
    if ranges.len() < 3 || bars_per < 2 {
        return None;
    }
    if !passes_alike(k, &ranges, bars_per) {
        if std::env::var("SJ_DEBUG").is_ok() {
            eprintln!("repeats: the passes play different chords, so all of it is kept");
        }
        return None;
    }
    let at = |t: f64| ((t * rate as f64).max(0.0) as usize).min(k.audio.len());
    let slices: Vec<&[f32]> = ranges.iter().map(|&(s, e)| &k.audio[at(s)..at(e)]).collect();
    let ranks = capture::bestpass::rank(&slices, rate, lp.bpm, &Default::default());
    let best = ranks.iter().min_by(|a, b| a.penalty.total_cmp(&b.penalty))?;
    let (s, e) = *ranges.get(best.index)?;
    // That pass alone, with silence round it, so nothing of its neighbours
    // is taken along: a little before its bar line (an attack may come early)
    // up to just before the next pass begins.
    let beat = 60.0 / lp.bpm;
    let (a, b) = (at(s - 0.2 * beat), at(e - 0.02));
    if b <= a {
        return None;
    }
    let lead = rate as usize / 2;
    let mut buf = vec![0.0f32; lead];
    buf.extend_from_slice(&k.audio[a..b]);
    let (fi, fo) = ((0.003 * rate as f64) as usize, (0.015 * rate as f64) as usize);
    let n = buf.len();
    for i in 0..fi.min(n - lead) {
        buf[lead + i] *= i as f32 / fi as f32;
    }
    for i in 0..fo.min(n - lead) {
        buf[n - 1 - i] *= i as f32 / fo as f32;
    }
    buf.extend(std::iter::repeat(0.0).take(rate as usize));
    let mut ko2 = ko.clone();
    ko2.analyze.known_bpm = Some(lp.bpm);
    ko2.bar_line_hint = Some(lead as f64 / rate as f64 + (s - a as f64 / rate as f64));
    let ph = phrases(&buf, rate, &phrase_params());
    let k2 = capture::keep::keep(&buf, rate, (0.0, buf.len() as f64 / rate as f64), &ph, &ko2, None).ok()?;
    if std::env::var("SJ_DEBUG").is_ok() {
        eprintln!("pass {} of {}: kept {:?} bars", best.index + 1, ranges.len(), k2.loop_clip.as_ref().map(|l| l.bars));
    }
    if k2.loop_clip.as_ref().map(|l| l.bars) != Some(bars_per) {
        return None;
    }
    Some((k2, (best.index as u32 + 1, ranges.len() as u32), (s, e)))
}

/// Keeps the phrase around `rough` (seconds into `audio`). The clips are
/// written to `takes/` in the session folder.
/// The reading to keep instead of the winner, when the winner is not near any of the person's tempos
/// and another reading with real support (a tenth of the weight or more) is within 4 % of one.
pub fn hinted_tempo(winner: f64, candidates: &[(f64, f32)], hints: &[f64]) -> Option<f64> {
    let near = |b: f64| hints.iter().any(|h| *h > 0.0 && (b / h - 1.0).abs() < 0.04);
    if near(winner) {
        return None;
    }
    candidates.iter().filter(|c| c.1 >= 0.1 && near(c.0)).max_by(|a, b| a.1.total_cmp(&b.1)).map(|c| c.0)
}

pub fn keep(audio: &[f32], rate: u32, rough: (f64, f64), opts: &Options, session: &Path) -> Result<Take> {
    let started = std::time::Instant::now();
    let mut ph = phrases(audio, rate, &phrase_params());
    // A stretch marked well inside a longer run of playing means that stretch, not the whole run.
    let inside = {
        let over: Vec<&capture::phrase::Phrase> = ph.iter().filter(|p| p.end > rough.0 && p.start < rough.1).collect();
        let whole = over.iter().map(|p| p.end).fold(f64::MIN, f64::max) - over.iter().map(|p| p.start).fold(f64::MAX, f64::min);
        !over.is_empty() && rough.1 - rough.0 >= 1.5 && rough.1 - rough.0 < 0.6 * whole
    };
    if opts.exact || inside {
        let r = rate as f64;
        let a = (((rough.0 - 0.03).max(0.0)) * r) as usize;
        let b = ((rough.1.max(0.0) * r) as usize).min(audio.len());
        if b < a + rate as usize / 2 {
            bail!("that was too short to keep; mark at least a bar");
        }
        // The stretch on its own, with quiet before and after, as if it had been played alone.
        let lead = rate as usize / 2;
        let mut cut = vec![0.0f32; lead];
        cut.extend_from_slice(&audio[a..b]);
        let (fi, fo) = ((0.005 * r) as usize, (0.015 * r) as usize);
        for i in 0..fi.min(b - a) {
            cut[lead + i] *= i as f32 / fi as f32;
        }
        let n = cut.len();
        for i in 0..fo.min(b - a) {
            cut[n - 1 - i] *= i as f32 / fo as f32;
        }
        cut.extend(std::iter::repeat(0.0).take(rate as usize));
        let shift = (a as f64 - lead as f64) / r;
        let mut o = opts.clone();
        o.exact = false;
        o.best_pass = false;
        o.bar_line = opts.bar_line.map(|t| t - shift);
        let mut take = keep(&cut, rate, (lead as f64 / r, (lead + b - a) as f64 / r), &o, session)?;
        take.from_s += shift;
        take.to_s += shift;
        for b in &mut take.chord_bars {
            b.start_s += shift;
        }
        return Ok(take);
    }
    // A marked stretch of sparse or quiet notes may not read as a phrase. If
    // there is sound in it, it is kept as marked.
    if !ph.iter().any(|p| p.end > rough.0 && p.start < rough.1) {
        let a = ((rough.0.max(0.0) * rate as f64) as usize).min(audio.len());
        let b = ((rough.1.max(0.0) * rate as f64) as usize).min(audio.len());
        let part = &audio[a.min(b)..b];
        let peak = part.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        if peak < 0.003 {
            bail!("nothing was played in that stretch");
        }
        let rms = (part.iter().map(|v| v * v).sum::<f32>() / part.len().max(1) as f32).sqrt();
        ph.push(capture::phrase::Phrase { start: rough.0.max(0.0), end: rough.1, first_onset: rough.0.max(0.0), last_onset: rough.1, onsets: 1, loudness_db: 20.0 * rms.max(1e-6).log10(), peak_db: 20.0 * peak.log10() });
        ph.sort_by(|x, y| x.start.total_cmp(&y.start));
    }
    let mut ko = KeepOptions::default();
    ko.analyze.known_bpm = opts.known_bpm;
    ko.analyze.beats_per_bar = opts.beats_per_bar.max(1);
    ko.tighten_on = opts.tighten;
    ko.bar_line_hint = opts.bar_line;
    let mut k = capture::keep::keep(audio, rate, rough, &ph, &ko, None)?;
    // The person's own tempo, from their other ideas, settles a reading that could go several ways.
    if opts.known_bpm.is_none() && !opts.hint_bpm.is_empty() {
        if let Some(g) = k.analysis.grid.as_ref() {
            if let Some(bpm) = hinted_tempo(g.bpm, &g.candidates.iter().map(|c| (c.bpm, c.score)).collect::<Vec<_>>(), &opts.hint_bpm) {
                let mut ko2 = ko.clone();
                ko2.analyze.known_bpm = Some(bpm);
                if std::env::var_os("SJ_DEBUG").is_some() {
                    eprintln!("jam keep: read {:.1} bpm, kept at {bpm:.1} (the tempo of the person's other ideas)", g.bpm);
                }
                if let Ok(k2) = capture::keep::keep(audio, rate, rough, &ph, &ko2, None) {
                    k = k2;
                    ko = ko2;
                }
            }
        }
    }
    // A phrase played alone nearly always starts on beat one and is 1, 2, 4 or 8
    // bars long. Two readings go against that: an odd number of bars (a last
    // note that rings on, or bar one placed a beat off), and a first note that
    // falls between the beats (the beat was found on the off-beats, which a
    // syncopated line invites). Either way, try again with the first note as
    // beat one of bar one, and prefer that when it gives an even length.
    if opts.bar_line.is_none() {
        let bars = k.selection.bars.unwrap_or(0);
        let first = k.selection.phrases.first().and_then(|&i| ph.get(i)).map(|p| p.first_onset);
        let off_beat = match (first, k.analysis.grid.as_ref()) {
            (Some(t), Some(g)) => {
                let b = g.beat_of(t - k.offset);
                (b - b.round()).abs() >= 0.3
            }
            _ => false,
        };
        let odd = bars >= 3 && bars % 2 == 1;
        if let (true, Some(t)) = (odd || off_beat, first) {
            let mut ko2 = ko.clone();
            ko2.bar_one_at = Some(t);
            if let Ok(k2) = capture::keep::keep(audio, rate, rough, &ph, &ko2, None) {
                let b2 = k2.selection.bars.unwrap_or(0);
                if std::env::var_os("SJ_DEBUG").is_some() {
                    eprintln!("jam keep: {bars} bars as read (first note between beats: {off_beat}); with the first note at {t:.2} s as beat one: {b2} bars");
                }
                let even = b2 == 1 || b2 % 2 == 0;
                if k2.loop_clip.is_some() && b2 >= 1 && b2 <= bars.max(1) && (even || !odd && b2 == bars) {
                    k = k2;
                }
            }
        }
    }
    // Played along with the band (a known bar line): a phrase of 4 bars whose last note rings
    // into a fifth bar is a 4-bar phrase. When the last bar holds only a note or two, or a few in
    // its first half, keep it again without that bar.
    // The same holds for a phrase played alone (round 38: a 4-bar arpeggio kept as 5): the
    // shorter keep then uses the tempo and bar line just read, so only the length changes.
    if !opts.exact {
        let bars = k.selection.bars.unwrap_or(0);
        if let (true, Some(start), Some(g)) = (bars >= 3 && bars % 2 == 1, k.selection.bar_start, k.analysis.grid.as_ref()) {
            let bpb = opts.beats_per_bar.max(1) as f64;
            let last = g.time_of((start + bars as i64 - 1) as f64 * bpb);
            let spill: Vec<f64> = k.analysis.onsets.iter().map(|o| o.time).filter(|&t| t > last - 0.04).collect();
            // A note or two anywhere in that bar, or a few that end by its middle, is the end of the
            // phrase ringing on (a loop is almost always an even number of bars).
            let in_half = spill.iter().all(|&t| t < last + g.period * 2.1);
            if spill.len() <= 2 || (spill.len() <= 4 && in_half) {
                let mut o2 = opts.clone();
                o2.exact = true;
                o2.best_pass = false;
                if o2.bar_line.is_none() {
                    o2.known_bpm = Some(60.0 / g.period);
                    o2.bar_line = Some(k.offset + g.time_of(start as f64 * bpb));
                }
                let from = (k.offset + k.selection.start - 0.05).max(0.0);
                if let Ok(t2) = keep(audio, rate, (from, k.offset + last - 0.01), &o2, session) {
                    if t2.bars + 1 == bars {
                        return Ok(t2);
                    }
                }
            }
        }
    }
    // Played along, started a bar late: an odd count whose first bar holds no notes (or only a
    // pickup in its last beat) is the phrase plus an empty bar before it. Keep it from bar two.
    if opts.bar_line.is_some() && !opts.exact {
        let bars = k.selection.bars.unwrap_or(0);
        if let (true, Some(start), Some(g)) = (bars >= 3 && bars % 2 == 1, k.selection.bar_start, k.analysis.grid.as_ref()) {
            let bpb = opts.beats_per_bar.max(1) as f64;
            let b0 = g.time_of(start as f64 * bpb);
            let b1 = g.time_of((start as f64 + 1.0) * bpb);
            let early: Vec<f64> = k.analysis.onsets.iter().map(|o| o.time).filter(|&t| t >= b0 - 0.04 && t < b1 - 0.04).collect();
            let pickup = early.iter().all(|&t| t > b1 - g.period * 1.1);
            if early.is_empty() || (early.len() <= 2 && pickup) {
                let mut o2 = opts.clone();
                o2.exact = true;
                o2.best_pass = false;
                o2.bar_line = Some(k.offset + b1);
                let end = k.offset + k.selection.end;
                if let Ok(t2) = keep(audio, rate, (k.offset + b1 - 0.05, end), &o2, session) {
                    if t2.bars + 1 == bars {
                        return Ok(t2);
                    }
                }
            }
        }
    }
    // Everything that was selected, as played, so it can be kept again another way.
    let played: Vec<f32> = {
        let a = (k.selection.start * rate as f64).max(0.0) as usize;
        let b = ((k.selection.end * rate as f64) as usize).min(k.audio.len());
        k.audio[a.min(b)..b].to_vec()
    };
    let mut pass: Option<(u32, u32)> = None;
    // Where the kept stretch lies in `audio`, seconds.
    let mut span = (k.offset + k.selection.start, k.offset + k.selection.end);
    if opts.best_pass {
        if let Some((k2, p, (s, e))) = cleanest_pass(&k, rate, &ko) {
            span = (k.offset + s, k.offset + e);
            k = k2;
            pass = Some(p);
        }
    }
    let (Some(lp), Some(grid)) = (k.loop_clip.as_ref(), k.analysis.grid.as_ref()) else {
        bail!("no steady beat could be found in that; play it a little longer, or with the drummer going");
    };
    if lp.audio.is_empty() || lp.bars == 0 {
        bail!("that was too short to keep; play at least one bar");
    }
    let bpb = grid.beats_per_bar.max(1);
    let bar_start = k.selection.bar_start.unwrap_or(0);
    let key = k.analysis.key.key.name();
    let mut reading = chords::read(&k.audio, rate, grid, bar_start, lp.bars, &key_chord(&key));
    let (chords, chords_sure) = (reading.text(), reading.sure());
    // The key the chords sit in is a better reading than the notes' key alone (an E-minor riff that ends on
    // E major is still in E minor).
    let key = song::theory::key_of_chords(&chords).unwrap_or(key);
    // Bar times in the audio that was given, not in the stretch looked at.
    for b in &mut reading.bars {
        b.start_s += k.offset;
    }
    // Attacks, in beats from bar one of the clip. With tightening on these are
    // where the attacks now sit; without, where they were played.
    let total = (lp.bars * bpb) as f64;
    let first = bar_start as f64 * bpb as f64;
    let mut onsets: Vec<(f64, f32)> = Vec::new();
    match (&k.plan, opts.tighten) {
        (Some(pl), true) => {
            for (m, o) in pl.markers.iter().zip(k.analysis.onsets.iter().filter(|o| o.time >= k.selection.start - 0.25 * grid.period)) {
                onsets.push((grid.beat_of(m.target) - first, o.strength));
            }
        }
        _ => {
            for o in &k.analysis.onsets {
                onsets.push((grid.beat_of(o.time) - first, o.strength));
            }
        }
    }
    onsets.retain(|o| o.0 > -0.25 && o.0 < total - 0.01);
    for o in &mut onsets {
        o.0 = o.0.max(0.0);
    }
    let shape = band::follow::shape(&band::follow::Phrase { bpm: lp.bpm, beats_per_bar: bpb as f64, onsets: onsets.clone(), genre: None });
    let moved = k.plan.as_ref().filter(|_| opts.tighten).map(|p| p.shift_stats()).unwrap_or((0.0, 0.0));
    let other_tempos: Vec<f64> =
        grid.candidates.iter().map(|c| c.bpm).filter(|b| (b / lp.bpm - 1.0).abs() > 0.03).take(2).collect();

    let dir = session.join("takes");
    let id = next_id(&dir);
    write_wav(&dir.join(format!("{id}.wav")), &lp.audio, lp.sr)?;
    write_wav(&dir.join(format!("{id}-played.wav")), &played, rate)?;
    Ok(Take {
        file: format!("takes/{id}.wav"),
        played_file: format!("takes/{id}-played.wav"),
        id,
        bpm: lp.bpm,
        bars: lp.bars,
        beats_per_bar: bpb,
        key,
        key_sure: k.analysis.key.confidence,
        chords,
        chords_sure,
        chord_bars: reading.bars,
        other_tempos,
        loop_bpm: None,
        with_drummer: false,
        single_line: k.analysis.single_line,
        swing: shape.swing,
        density: shape.density,
        onsets,
        tightened: opts.tighten && k.plan.is_some(),
        moved_ms: ((moved.0 * 1e3) as f32, (moved.1 * 1e3) as f32),
        from_s: span.0,
        to_s: span.1,
        took_ms: started.elapsed().as_secs_f64() * 1e3,
        rate: lp.sr,
        pass,
    })
}

/// A drummer's groove that fits.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GrooveChoice {
    pub id: String,
    /// "rock", "funk/groove", "latin/bossa" ...
    pub style: String,
    /// The tempo it was recorded at.
    pub bpm: f64,
    pub why: String,
}

/// Who could play along, best first.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Band {
    pub grooves: Vec<GrooveChoice>,
    pub bass: Vec<band::bass::Suggestion>,
}

/// Grooves and bass styles that fit a take. `genre` narrows both.
pub fn band_for(take: &Take, genre: Option<&str>, n: usize) -> Result<Band> {
    let ix = song::perform::index()?;
    let phrase = band::follow::Phrase {
        bpm: take.bpm,
        beats_per_bar: take.beats_per_bar as f64,
        onsets: take.onsets.clone(),
        genre: genre.map(|g| g.to_lowercase()),
    };
    let grooves: Vec<GrooveChoice> = band::follow::follow(ix, &phrase, n.max(1))
        .into_iter()
        .map(|c| GrooveChoice { id: c.id, style: c.style, bpm: c.bpm, why: c.why })
        .collect();
    let feel = genre.map(|g| g.to_string()).or_else(|| grooves.first().map(|g| g.style.clone()));
    let hint = band::bass::FeelHint {
        swing: take.swing as f64,
        density: take.density as f64,
        beats_per_bar: take.beats_per_bar as f64,
        genre: feel,
    };
    let bass = band::bass::suggest(&band::bass::builtin_styles(), take.bpm, &hint);
    Ok(Band { grooves, bass })
}

/// The take with a drummer and a bass player as one section of a song.
/// `lane` is where the take sounds: "guitar", "lead", "bass", "keys" or "voice".
pub fn section(id: &str, take: &Take, lane: &str, groove: Option<&GrooveChoice>, bass_style: Option<&str>, genre: Option<&str>) -> Result<song::Section> {
    let mut v = json!({
        "id": id,
        "bars": take.bars,
        "tempo": take.bpm,
        "meter": [take.beats_per_bar, 4],
        "chords": take.chords,
        "takes": [{
            "id": take.id,
            "name": format!("{} ({} bars)", take.id, take.bars),
            "lane": lane,
            "file": take.file,
            "at_bar": 0.0,
            "src_start_s": 0.0,
            "looped": true,
            "gain_db": 0.0,
            "played_bpm": take.bpm,
        }],
    });
    if let Some(g) = groove {
        // The same bars go round and round while jamming, so no fill and no
        // crash: those belong to a song's joins.
        v["drums"] = json!({ "groove": g.id, "words": genre.unwrap_or(""), "fill": "none", "crash": false });
    }
    if let Some(s) = bass_style {
        // The style chosen is the one heard (with the kick drum leading, every style sounds alike).
        v["bass"] = json!({ "style": s, "follow_kick": false });
    }
    serde_json::from_value(v).context("the jam could not be written as a song section")
}

/// Puts the section into the song, replacing one with the same id, or starts
/// a song from it.
pub fn into_song(song: Option<song::Song>, sec: song::Section, take: &Take, style: &str) -> song::Song {
    let id = sec.id.clone();
    match song {
        Some(mut s) => {
            match s.sections.iter_mut().find(|x| x.id == id) {
                Some(x) => *x = sec,
                None => s.sections.push(sec),
            }
            if !s.order.contains(&id) {
                let at = closing_from(&s.order);
                s.order.insert(at, id);
            }
            s
        }
        None => song::Song {
            title: "Jam".into(),
            key: take.key_chord(),
            style: style.to_string(),
            sections: vec![sec],
            order: vec![id],
            ..Default::default()
        },
    }
}

/// Where the song's closing parts begin in its order (an outro, an ending, a coda at the end): a new idea goes
/// in before them. The end of the order when there are none.
pub fn closing_from(order: &[String]) -> usize {
    let closing = |id: &str| {
        let id = id.to_lowercase();
        ["outro", "ending", "end", "coda", "fade", "finale"].iter().any(|w| id == *w || id.starts_with(&format!("{w}-")) || id.starts_with(&format!("{w}_")))
    };
    let mut at = order.len();
    while at > 0 && closing(&order[at - 1]) {
        at -= 1;
    }
    at
}

/// Adds a take to a section that is already playing: a second guitar, a
/// melody over the chords. It repeats inside the section. A take longer than
/// the section makes the section longer when it is a whole multiple of it;
/// otherwise the take is cut to the section.
pub fn layer(sec: &mut song::Section, take: &Take, lane: &str) -> Result<()> {
    let mut id = take.id.clone();
    let mut n = 2;
    while sec.takes.iter().any(|t| t.id == id) {
        id = format!("{}-{n}", take.id);
        n += 1;
    }
    let mut len_bars = None;
    if take.bars > sec.bars {
        if take.bars % sec.bars.max(1) == 0 {
            sec.bars = take.bars;
        } else {
            len_bars = Some(sec.bars as f64);
        }
    }
    let v = json!({
        "id": id,
        "name": format!("{} ({} bars)", take.id, take.bars),
        "lane": lane,
        "file": take.file,
        "at_bar": 0.0,
        "src_start_s": 0.0,
        "len_bars": len_bars,
        "looped": true,
        "gain_db": 0.0,
        // Laid over the section as if played to it (it plays as recorded at this tempo).
        "played_bpm": sec.tempo,
    });
    sec.takes.push(serde_json::from_value(v).context("the take could not be added to the section")?);
    Ok(())
}

/// The next free section name for an idea: a, b, c ...
pub fn next_idea_id(song: Option<&song::Song>) -> String {
    for c in 'a'..='z' {
        let id = c.to_string();
        if song.map(|s| s.sections.iter().all(|x| x.id != id)).unwrap_or(true) {
            return id;
        }
    }
    format!("idea{}", song.map(|s| s.sections.len()).unwrap_or(0) + 1)
}

/// What the app remembers about one kept idea, beside the song itself: what
/// was read from the playing and who was suggested to play along.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Idea {
    /// The song section it became.
    pub section: String,
    pub take: Take,
    pub lane: String,
    #[serde(default)]
    pub genre: Option<String>,
    pub band: Band,
    /// Takes added on top later.
    #[serde(default)]
    pub layers: Vec<Take>,
    /// The letter it got when kept ("a"), kept when it is renamed ("verse").
    #[serde(default)]
    pub letter: Option<String>,
}

/// The ideas kept in a session, oldest first (`ideas.json`).
pub fn load_ideas(session: &Path) -> Vec<Idea> {
    std::fs::read_to_string(session.join("ideas.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Sections renamed between two song versions (old id, new id): the same section, only its id changed.
pub fn renamed(before: &song::Song, after: &song::Song) -> Vec<(String, String)> {
    let blank = |s: &song::Section| song::Section { id: String::new(), ..s.clone() };
    let mut out = vec![];
    for b in &before.sections {
        if after.section(&b.id).is_some() {
            continue;
        }
        let bb = blank(b);
        if let Some(a) = after.sections.iter().find(|a| before.section(&a.id).is_none() && blank(a) == bb) {
            out.push((b.id.clone(), a.id.clone()));
        }
    }
    out
}

/// After a song version change (Undo, Redo): ideas whose section was renamed follow it. Returns the renames.
pub fn follow_renames(session: &Path, before: &song::Song, after: &song::Song) -> Vec<(String, String)> {
    let map = renamed(before, after);
    if !map.is_empty() {
        let mut ideas = load_ideas(session);
        let mut changed = false;
        for i in &mut ideas {
            if let Some((_, n)) = map.iter().find(|(o, _)| *o == i.section) {
                i.section = n.clone();
                changed = true;
            }
        }
        if changed {
            let _ = save_ideas(session, &ideas);
        }
    }
    map
}

pub fn save_ideas(session: &Path, ideas: &[Idea]) -> Result<()> {
    let tmp = session.join(format!("ideas.json.tmp{}", std::process::id()));
    std::fs::write(&tmp, serde_json::to_string_pretty(ideas)?)?;
    std::fs::rename(&tmp, session.join("ideas.json"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_names_are_made_plain() {
        assert_eq!(plain_chord("E:min").as_deref(), Some("Em"));
        assert_eq!(plain_chord("F#m7").as_deref(), Some("F#m"));
        assert_eq!(plain_chord("Bbmaj7").as_deref(), Some("Bb"));
        assert_eq!(plain_chord("N"), None);
        assert_eq!(key_chord("E minor"), "Em");
        assert_eq!(key_chord("A major"), "A");
    }
}

/// Runs the reading once on a short made-up phrase, so that the first real keep does not pay for
/// setting itself up. Cheap; safe to call from any thread.
pub fn keep_warm() -> Result<()> {
    let rate = 48000u32;
    let mut x = vec![0.0f32; rate as usize * 4];
    for k in 0..8 {
        let at = (k as f32 * 0.5 * rate as f32) as usize;
        for i in 0..2400 {
            if at + i < x.len() {
                x[at + i] = (i as f32 * 0.06).sin() * (-(i as f32) / 600.0).exp() * 0.5;
            }
        }
    }
    let _ = analyze::analyze(&x, rate, &analyze::AnalyzeOptions::default());
    let _ = capture::phrase::phrases(&x, rate, &phrase_params());
    Ok(())
}

#[cfg(test)]
mod hint_tests {
    use super::hinted_tempo;

    #[test]
    fn the_persons_own_tempo_wins_over_a_double_or_four_thirds_reading() {
        // Read 178.6 with 119 and 90 as other readings; their first idea was at 91.4.
        assert_eq!(hinted_tempo(178.6, &[(178.6, 0.4), (119.0, 0.32), (90.0, 0.27)], &[91.4]), Some(90.0));
        // The winner already is their tempo: nothing changes.
        assert_eq!(hinted_tempo(90.5, &[(90.5, 0.6), (181.0, 0.3)], &[91.4]), None);
        // Only a reading with real support counts.
        assert_eq!(hinted_tempo(120.0, &[(120.0, 0.9), (91.0, 0.05)], &[91.4]), None);
        // No ideas yet.
        assert_eq!(hinted_tempo(178.6, &[(178.6, 0.4), (90.0, 0.3)], &[]), None);
    }
}
