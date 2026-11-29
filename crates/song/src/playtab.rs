//! A part the band plays, written out for a guitarist to learn: a chord chart,
//! guitar or bass tab on a sixteenth grid, and a one-line summary.
//!
//! The notes are the performed ones (`perform`), so generated bass styles and
//! comping come out the same as written notes. Only the section's first time
//! through is shown. Fingering is a guess: the lowest position that keeps
//! neighbouring notes close, open strings welcome.

use crate::model::{Section, Song, TPQ, parse_chord_bars};
use crate::perform::{lane_of, perform};
use anyhow::{Result, anyhow, bail};

/// Standard tunings, low string first.
pub const GUITAR: [u8; 6] = [40, 45, 50, 55, 59, 64];
pub const BASS: [u8; 4] = [28, 33, 38, 43];
const GUITAR_NAMES: [&str; 6] = ["E", "A", "D", "G", "B", "e"];
const BASS_NAMES: [&str; 4] = ["E", "A", "D", "G"];
const MAX_FRET: u8 = 19;
/// Ticks per tab column (a sixteenth note).
const COL: u64 = TPQ / 4;
/// Bars per row of chart and tab.
const ROW_BARS: usize = 4;

pub const LANES: [&str; 4] = ["bass", "guitar", "keys", "lead"];

/// A note of the part, in ticks from the section's start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabNote {
    pub at: u64,
    pub len: u64,
    pub key: u8,
}

/// The part worked out for playing.
#[derive(Clone, Debug, Default)]
pub struct PartTab {
    /// "Bass", "Guitar", "Keys", "Lead".
    pub title: String,
    pub header: String,
    pub chart: String,
    pub tab: String,
    pub summary: String,
    pub notes: usize,
}

impl PartTab {
    /// Everything as one fixed-width text.
    pub fn text(&self) -> String {
        format!("{}\n\n{}\n\nChords\n{}\n\nTab\n{}", self.header, self.summary, self.chart, self.tab)
    }
}

pub fn lane_title(lane: &str) -> String {
    let mut c = lane.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The notes `lane` plays in the first pass of `section` (ticks from its start).
/// A section that is not in the order is worked out as if it played alone.
pub fn section_notes(song: &Song, section: &str, lane: &str) -> Result<(Section, Vec<TabNote>)> {
    if !LANES.contains(&lane) {
        bail!("the parts that can be shown as tab are bass, guitar, keys and lead (not '{lane}')");
    }
    let sec = song.section(section).ok_or_else(|| anyhow!("there is no section called '{section}'"))?.clone();
    let mut alone;
    let song = if song.order.iter().any(|o| o == section) {
        song
    } else {
        alone = song.clone();
        alone.order = vec![section.to_string()];
        &alone
    };
    let perf = perform(song)?;
    let p = perf.placed.iter().find(|p| p.id == section).ok_or_else(|| anyhow!("the section '{section}' does not play"))?;
    let ts = sec.tick_s();
    let end = sec.ticks();
    let mut out = vec![];
    for (voice, (_, notes)) in &perf.notes {
        if lane_of(voice) != lane {
            continue;
        }
        for n in notes {
            let t = (n.start_s - p.start_s) / ts;
            if t < -(COL as f64) / 2.0 || t >= end as f64 - COL as f64 / 2.0 {
                continue;
            }
            out.push(TabNote { at: t.max(0.0).round() as u64, len: (n.dur_s / ts).round().max(1.0) as u64, key: n.key });
        }
    }
    out.sort_by_key(|n| (n.at, n.key));
    Ok((sec, out))
}

/// The part as text for a guitarist: chord chart, tab and summary.
pub fn part_for_playing(song: &Song, section: &str, lane: &str) -> Result<PartTab> {
    let (sec, notes) = section_notes(song, section, lane)?;
    Ok(layout(&sec, lane, &notes))
}

/// Lays out given notes (exposed for tests and for other callers).
pub fn layout(sec: &Section, lane: &str, notes: &[TabNote]) -> PartTab {
    let bass = lane == "bass";
    let (tuning, names): (&[u8], &[&str]) = if bass { (&BASS, &BASS_NAMES) } else { (&GUITAR, &GUITAR_NAMES) };
    let title = lane_title(lane);
    let mut header = if bass {
        format!("{title} in '{}', the first time through. Bass tab, strings E A D G (low E at the bottom).", sec.id)
    } else if lane == "keys" {
        format!("{title} in '{}', the first time through, arranged for guitar. Guitar tab in standard tuning (low E at the bottom).", sec.id)
    } else {
        format!("{title} in '{}', the first time through. Guitar tab in standard tuning (low E at the bottom).", sec.id)
    };
    let chart = chord_chart(sec);
    if notes.is_empty() {
        return PartTab { title, header, chart, tab: "(nothing to play here)".into(), summary: format!("The {} plays nothing in this section.", lane), notes: 0 };
    }
    // Clusters: notes starting together (a strum spreads them a little) share a column.
    let cols_per_bar = (sec.bar_ticks() / COL).max(1) as usize;
    let total_cols = cols_per_bar * sec.bars as usize;
    let mut clusters: Vec<(u64, Vec<u8>)> = vec![];
    let strum = (0.04 / sec.tick_s()) as u64;
    for n in notes {
        match clusters.last_mut() {
            Some((at, keys)) if n.at <= *at + strum.min(COL / 2) => {
                if !keys.contains(&n.key) {
                    keys.push(n.key)
                }
            }
            _ => clusters.push((n.at, vec![n.key])),
        }
    }
    // Into columns, merging clusters that land on the same one.
    let mut cols: Vec<(usize, Vec<u8>)> = vec![];
    for (at, keys) in &clusters {
        let c = (((*at as f64) / COL as f64).round() as usize).min(total_cols.saturating_sub(1));
        match cols.last_mut() {
            Some((lc, ks)) if *lc == c => {
                for k in keys {
                    if !ks.contains(k) {
                        ks.push(*k)
                    }
                }
            }
            _ => cols.push((c, keys.clone())),
        }
    }
    let lo_open = tuning[0];
    let hi_top = tuning[tuning.len() - 1] + MAX_FRET;
    let (mut up, mut down, mut dropped) = (0usize, 0usize, 0usize);
    let mut pos = 0u8;
    let mut grid: Vec<Vec<Option<u8>>> = vec![vec![None; total_cols]; tuning.len()];
    let mut all_keys = vec![];
    for (c, keys) in &mut cols {
        let mut ks: Vec<u8> = keys
            .iter()
            .map(|&k| {
                let mut k = k;
                while k < lo_open {
                    k += 12;
                    up += 1;
                }
                while k > hi_top {
                    k -= 12;
                    down += 1;
                }
                k
            })
            .collect();
        ks.sort();
        ks.dedup();
        all_keys.extend(keys.iter().copied());
        // Too many notes, or no fingering: keep the top ones.
        loop {
            if ks.len() <= tuning.len() {
                if let Some(frets) = finger(&ks, tuning, pos) {
                    for (s, f) in frets.iter().enumerate() {
                        if let Some(f) = f {
                            grid[s][*c] = Some(*f);
                        }
                    }
                    let fretted: Vec<u8> = frets.iter().flatten().copied().filter(|f| *f > 0).collect();
                    if let (Some(&mn), Some(&mx)) = (fretted.iter().min(), fretted.iter().max()) {
                        pos = move_pos(pos, mn);
                        pos = move_pos(pos, mx);
                    }
                    break;
                }
            }
            if ks.is_empty() {
                break;
            }
            ks.remove(0);
            dropped += 1;
        }
    }
    if up > 0 {
        header.push_str(&format!(" {up} note{} too low for the {} {} shown an octave up.", if up == 1 { "" } else { "s" }, if bass { "bass" } else { "guitar" }, if up == 1 { "is" } else { "are" }));
    }
    if down > 0 {
        header.push_str(&format!(" {down} note{} too high {} shown an octave down.", if down == 1 { "" } else { "s" }, if down == 1 { "is" } else { "are" }));
    }
    if dropped > 0 {
        header.push_str(&format!(" Where a chord has more notes than strings or cannot be fingered, only its top notes are shown ({dropped} left out)."));
    }
    let tab = tab_text(sec, tuning, names, &grid, cols_per_bar);
    let summary = summary(sec, &clusters, &all_keys);
    PartTab { title, header, chart, tab, summary, notes: notes.len() }
}

/// Hand position: the lowest fret of a four-fret window. Moves as little as it can.
fn move_pos(pos: u8, fret: u8) -> u8 {
    if fret < pos.max(1) {
        fret
    } else if fret > pos + 4 {
        fret - 4
    } else {
        pos
    }
}

/// How awkward a fret is from the hand position.
fn cost(fret: u8, pos: u8) -> f64 {
    if fret == 0 {
        return 0.0;
    }
    let lo = pos.max(1) as f64;
    let hi = pos as f64 + 4.0;
    let f = fret as f64;
    let out = if f < lo { lo - f } else if f > hi { f - hi } else { 0.0 };
    out * 1.0 + (f - 7.0).max(0.0) * 0.5 + f * 0.01
}

/// Frets per string (None = not played) for notes `ks` (sorted, distinct), or None.
fn finger(ks: &[u8], tuning: &[u8], pos: u8) -> Option<Vec<Option<u8>>> {
    let mut best: Option<(f64, Vec<Option<u8>>)> = None;
    let mut cur = vec![None; tuning.len()];
    fn go(i: usize, ks: &[u8], tuning: &[u8], pos: u8, cur: &mut Vec<Option<u8>>, acc: f64, best: &mut Option<(f64, Vec<Option<u8>>)>) {
        if let Some((b, _)) = best {
            if acc >= *b {
                return;
            }
        }
        if i == ks.len() {
            let fr: Vec<u8> = cur.iter().flatten().copied().filter(|f| *f > 0).collect();
            let span = match (fr.iter().min(), fr.iter().max()) {
                (Some(a), Some(b)) => b - a,
                _ => 0,
            };
            if span > 4 {
                return;
            }
            let total = acc + span as f64 * 0.2;
            if best.as_ref().map(|(b, _)| total < *b).unwrap_or(true) {
                *best = Some((total, cur.clone()));
            }
            return;
        }
        for (s, &open) in tuning.iter().enumerate() {
            if cur[s].is_some() || ks[i] < open || ks[i] - open > MAX_FRET {
                continue;
            }
            let f = ks[i] - open;
            cur[s] = Some(f);
            go(i + 1, ks, tuning, pos, cur, acc + cost(f, pos), best);
            cur[s] = None;
        }
    }
    go(0, ks, tuning, pos, &mut cur, 0.0, &mut best);
    best.map(|(_, v)| v)
}

/// One cell per bar with the section's chords, four bars to a row.
pub fn chord_chart(sec: &Section) -> String {
    let bars = match parse_chord_bars(&sec.chords) {
        Ok(b) if !b.is_empty() => b,
        _ => return "(no chords written for this section)".into(),
    };
    let cells: Vec<String> = (0..sec.bars as usize)
        .map(|b| bars[b % bars.len()].iter().map(|c| c.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| ".".into())).collect::<Vec<_>>().join(" "))
        .collect();
    let w = cells.iter().map(|c| c.chars().count()).max().unwrap_or(1).max(6);
    let mut out = vec![];
    for (r, row) in cells.chunks(ROW_BARS).enumerate() {
        let first = r * ROW_BARS + 1;
        let mut line = format!("{:<10}|", format!("bars {}-{}", first, first + row.len() - 1));
        for c in row {
            line.push_str(&format!(" {c:<w$} |"));
        }
        out.push(line);
    }
    out.join("\n")
}

fn tab_text(sec: &Section, tuning: &[u8], names: &[&str], grid: &[Vec<Option<u8>>], cols_per_bar: usize) -> String {
    let beat_cols = ((sec.beat_ticks() / COL) as usize).max(1);
    let subs: &[&str] = match beat_cols {
        4 => &["", "e", "+", "a"],
        2 => &["", "+"],
        3 => &["", "+", "a"],
        _ => &[""],
    };
    // Chord names over the columns where they change.
    let chords = sec.chord_track().unwrap_or_default();
    let mut rows = vec![];
    let nbars = sec.bars as usize;
    let mut b0 = 0;
    while b0 < nbars {
        let b1 = (b0 + ROW_BARS).min(nbars);
        let width = (b1 - b0) * (cols_per_bar * 2 + 1);
        let mut chord_line: Vec<char> = vec![' '; width + 2];
        for (at, c) in &chords {
            let col = (*at / COL) as usize;
            let bar = col / cols_per_bar;
            if bar < b0 || bar >= b1 {
                continue;
            }
            let x = (bar - b0) * (cols_per_bar * 2 + 1) + (col % cols_per_bar) * 2 + 3;
            for (i, ch) in c.name.chars().enumerate() {
                if x + i < chord_line.len() {
                    chord_line[x + i] = ch;
                }
            }
        }
        let mut count = String::from("  ");
        for _ in b0..b1 {
            count.push(' ');
            for c in 0..cols_per_bar {
                let sub = subs.get(c % beat_cols).copied().unwrap_or("");
                let label = if sub.is_empty() { format!("{}", c / beat_cols + 1) } else { sub.to_string() };
                count.push_str(&format!("{label:<2}"));
            }
        }
        rows.push(format!("Bars {}-{}", b0 + 1, b1));
        rows.push(chord_line.iter().collect::<String>().trim_end().to_string());
        rows.push(count.trim_end().to_string());
        for s in (0..tuning.len()).rev() {
            let mut line = format!("{:<2}|", names[s]);
            for b in b0..b1 {
                for c in 0..cols_per_bar {
                    match grid[s][b * cols_per_bar + c] {
                        Some(f) if f >= 10 => line.push_str(&f.to_string()),
                        Some(f) => line.push_str(&format!("{f}-")),
                        None => line.push_str("--"),
                    }
                }
                line.push('|');
            }
            rows.push(line);
        }
        rows.push(String::new());
        b0 = b1;
    }
    rows.join("\n").trim_end().to_string()
}

fn pitch(k: u8) -> &'static str {
    const N: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
    N[(k % 12) as usize]
}

fn summary(sec: &Section, clusters: &[(u64, Vec<u8>)], keys: &[u8]) -> String {
    // The most common gap between notes, snapped to a note value.
    const VALUES: [(u64, &str); 7] = [(TPQ * 4, "whole notes"), (TPQ * 2, "half notes"), (TPQ, "quarter notes"), (TPQ * 2 / 3, "quarter-note triplets"), (TPQ / 2, "eighth notes"), (TPQ / 3, "eighth-note triplets"), (TPQ / 4, "sixteenth notes")];
    let mut counts = [0usize; 7];
    for w in clusters.windows(2) {
        let gap = (w[1].0 - w[0].0) as f64;
        let i = VALUES.iter().enumerate().min_by(|a, b| ((a.1.0 as f64).ln() - gap.max(1.0).ln()).abs().partial_cmp(&((b.1.0 as f64).ln() - gap.max(1.0).ln()).abs()).unwrap()).map(|(i, _)| i).unwrap_or(2);
        counts[i] += 1;
    }
    let feel = match counts.iter().enumerate().max_by_key(|(i, c)| (**c, std::cmp::Reverse(*i))) {
        Some((i, c)) if *c > 0 => format!("mostly {}", VALUES[i].1),
        _ => "a single hit".into(),
    };
    let chords = clusters.iter().filter(|c| c.1.len() >= 3).count();
    let chord_word = if chords * 2 > clusters.len() { ", played as chords" } else { "" };
    let lo = keys.iter().min().copied().unwrap_or(0);
    let hi = keys.iter().max().copied().unwrap_or(0);
    let meter = if sec.meter == [4, 4] { String::new() } else { format!(" in {}/{}", sec.meter[0], sec.meter[1]) };
    format!(
        "{} bar{} at {} bpm{meter}, {feel}{chord_word}, lowest note {}, highest {}.",
        sec.bars,
        if sec.bars == 1 { "" } else { "s" },
        (sec.tempo * 10.0).round() / 10.0,
        pitch(lo),
        pitch(hi)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BassPart, NotePart, parse_notes};

    fn sec(bars: u32) -> Section {
        let mut s = Section::new("verse");
        s.bars = bars;
        s.tempo = 116.0;
        s.chords = "E | A | B | E".into();
        s
    }

    /// The frets on each string (high e first) in tab order, as (string name, fret).
    fn frets(t: &PartTab) -> Vec<(usize, String, u8)> {
        let mut out = vec![];
        let lines: Vec<&str> = t.tab.lines().filter(|l| l.contains('|') && !l.starts_with("Bars")).collect();
        for l in &lines {
            let (name, rest) = l.split_once('|').unwrap();
            let cells: String = rest.chars().filter(|c| *c != '|').collect();
            let cs: Vec<char> = cells.chars().collect();
            for (i, pair) in cs.chunks(2).enumerate() {
                let s: String = pair.iter().filter(|c| c.is_ascii_digit()).collect();
                if !s.is_empty() {
                    out.push((i, name.trim().to_string(), s.parse().unwrap()));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn minor_pentatonic_in_open_position() {
        let s = sec(1);
        // E minor pentatonic over two octaves, in sixteenths.
        let keys = [40u8, 43, 45, 47, 50, 52, 55, 57, 59, 62, 64, 67];
        let notes: Vec<TabNote> = keys.iter().enumerate().map(|(i, k)| TabNote { at: i as u64 * COL, len: COL, key: *k }).collect();
        let t = layout(&s, "lead", &notes);
        let got: Vec<(String, u8)> = frets(&t).into_iter().map(|(_, s, f)| (s, f)).collect();
        let want: Vec<(String, u8)> = [("E", 0), ("E", 3), ("A", 0), ("A", 2), ("D", 0), ("D", 2), ("G", 0), ("G", 2), ("B", 0), ("B", 3), ("e", 0), ("e", 3)].iter().map(|(s, f)| (s.to_string(), *f)).collect();
        assert_eq!(got, want, "{}", t.tab);
        assert!(t.summary.contains("mostly sixteenth notes"), "{}", t.summary);
        assert!(t.summary.contains("lowest note E, highest G"), "{}", t.summary);
    }

    #[test]
    fn c_major_scale_first_position() {
        let s = sec(1);
        let keys = [48u8, 50, 52, 53, 55, 57, 59, 60];
        let notes: Vec<TabNote> = keys.iter().enumerate().map(|(i, k)| TabNote { at: i as u64 * TPQ / 2, len: TPQ / 2, key: *k }).collect();
        let t = layout(&s, "guitar", &notes);
        let got: Vec<(String, u8)> = frets(&t).into_iter().map(|(_, s, f)| (s, f)).collect();
        let want: Vec<(String, u8)> = [("A", 3), ("D", 0), ("D", 2), ("D", 3), ("G", 0), ("G", 2), ("B", 0), ("B", 1)].iter().map(|(s, f)| (s.to_string(), *f)).collect();
        assert_eq!(got, want, "{}", t.tab);
        assert!(t.summary.contains("mostly eighth notes"), "{}", t.summary);
    }

    #[test]
    fn bass_root_and_fifth_in_e() {
        let mut s = sec(2);
        s.chords = "E".into();
        let notes = parse_notes("1.1 E1 1/4, 1.2 B1 1/4, 1.3 E1 1/4, 1.4 B1 1/4, 2.1 E1 1/4, 2.2 B1 1/4, 2.3 E1 1/4, 2.4 B1 1/4", &s).unwrap();
        let ns: Vec<TabNote> = notes.iter().map(|n| TabNote { at: n.at, len: n.len, key: n.key }).collect();
        let t = layout(&s, "bass", &ns);
        let f = frets(&t);
        assert_eq!(f.len(), 8, "{}", t.tab);
        for (i, (_, string, fret)) in f.iter().enumerate() {
            if i % 2 == 0 {
                assert_eq!((string.as_str(), *fret), ("E", 0), "{}", t.tab);
            } else {
                assert_eq!((string.as_str(), *fret), ("A", 2), "{}", t.tab);
            }
        }
        assert_eq!(t.tab.lines().filter(|l| l.contains('|') && !l.starts_with("Bars")).count(), 4, "four strings: {}", t.tab);
        assert!(t.summary.starts_with("2 bars at 116 bpm, mostly quarter notes, lowest note E, highest B"), "{}", t.summary);
        // Below the bass: an octave up, and said.
        let low = vec![TabNote { at: 0, len: TPQ, key: 26 }];
        let t = layout(&s, "bass", &low);
        assert!(t.header.contains("octave up"), "{}", t.header);
        assert_eq!((frets(&t)[0].1.as_str(), frets(&t)[0].2), ("D", 0), "{}", t.tab); // D1 shown as D2, the open D
    }

    #[test]
    fn chords_on_separate_strings_and_chart() {
        let s = sec(4);
        // An open E major chord strummed (spread over a few ticks).
        let keys = [40u8, 47, 52, 56, 59, 64];
        let notes: Vec<TabNote> = keys.iter().enumerate().map(|(i, k)| TabNote { at: i as u64 * 10, len: TPQ, key: *k }).collect();
        let t = layout(&s, "guitar", &notes);
        let f = frets(&t);
        assert_eq!(f.len(), 6, "{}", t.tab);
        assert!(f.iter().all(|x| x.0 == 0), "one column: {}", t.tab);
        let strings: std::collections::BTreeSet<&str> = f.iter().map(|x| x.1.as_str()).collect();
        assert_eq!(strings.len(), 6);
        assert!(t.chart.contains("| E      | A      | B      | E      |"), "{}", t.chart);
        // Seven notes: the lowest goes.
        let mut seven = notes.clone();
        seven.push(TabNote { at: 60, len: TPQ, key: 68 });
        let t = layout(&s, "keys", &seven);
        assert!(t.header.contains("arranged for guitar") && t.header.contains("top notes"), "{}", t.header);
    }

    #[test]
    fn performed_parts_are_deterministic() {
        let mut song = Song::default();
        let mut s = sec(4);
        s.bass = Some(BassPart { style: Some("root5".into()), follow_kick: false, ..Default::default() });
        let mut lead = NotePart { instrument: "lead".into(), comp: None, notes: vec![], vel: 90, octave: 0, level_db: 0.0 };
        lead.notes = parse_notes("1.1 E4 1/8, 1.1.3 G4 1/8, 1.2 A4 1/4, 2.1 B4 1/2", &s).unwrap();
        s.parts.insert("lead".into(), lead);
        song.sections.push(s);
        song.order = vec!["verse".into()];
        let a = part_for_playing(&song, "verse", "bass").unwrap();
        let b = part_for_playing(&song, "verse", "bass").unwrap();
        assert_eq!(a.text(), b.text());
        assert!(a.notes > 0, "{}", a.text());
        assert!(a.tab.chars().any(|c| c.is_ascii_digit()));
        let l = part_for_playing(&song, "verse", "lead").unwrap();
        assert_eq!(l.notes, 4, "{}", l.text());
        assert!(l.summary.contains("lowest note E, highest B"), "{}", l.summary);
        let k = part_for_playing(&song, "verse", "keys").unwrap();
        assert_eq!(k.notes, 0);
        assert!(part_for_playing(&song, "chorus", "bass").is_err());
    }
}
