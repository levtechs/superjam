//! Drum-tab text, both ways. This is how the agent reads and writes patterns.
//!
//! ```text
//! tempo 96 meter 4/4 grid 4 bars 2
//! HH|x-x-x-x-x-x-x-x-|x-x-x-x-x-x-x-x-|
//! SD|----X-------X---|----X-----g-X---|
//! BD|X-------X-x-----|X-------X-x-----|
//! HH@ +3:92 -2:61 +5:88 ...
//! ```
//!
//! - Header: tempo, meter, grid (cells per beat) and bar count.
//! - One row per drum, one `|`-separated block per bar, one character per cell:
//!   `-` or `.` empty, `g` ghost, `x` normal, `X` accent (and `o`/`O` the same as
//!   `x`/`X`, for open hats written by hand).
//! - Optional feel lines `CODE@` list, for every hit in that row in order, the
//!   offset from its cell in ms and its exact velocity. Without them, hits sit on
//!   the grid with velocities 40 / 85 / 115 for g / x / X.
//!
//! The writer picks the coarsest grid where no two hits of one drum share a
//! cell (trying the pattern's grid, then 4, 3, 8, 6, 12, 16, 24); the offsets
//! keep the exact timing either way.

use crate::pattern::{DrumHit, Pattern};
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;

/// Row code, kit key, display order (top to bottom).
pub const ROWS: [(&str, u8); 20] = [
    ("CR", 55),
    ("C2", 57),
    ("RD", 51),
    ("RB", 53),
    ("OH", 49),
    ("HO", 46),
    ("HH", 42),
    ("HT", 39),
    ("T1", 48),
    ("T2", 47),
    ("T3", 45),
    ("T4", 43),
    ("T5", 41),
    ("SD", 38),
    ("RS", 40),
    ("SS", 37),
    ("BD", 36),
    ("HP", 44),
    ("K2", 35),
    ("CH", 52),
];

fn code_of(key: u8) -> String {
    ROWS.iter().find(|r| r.1 == key).map(|r| r.0.to_string()).unwrap_or(format!("K{key}"))
}

fn key_of(code: &str) -> Option<u8> {
    let c = code.trim().to_uppercase();
    if let Some(r) = ROWS.iter().find(|r| r.0 == c) {
        return Some(r.1);
    }
    Some(match c.as_str() {
        "K" | "KD" | "KICK" | "B" => 36,
        "S" | "SN" | "SNARE" => 38,
        "H" | "HAT" | "CH" | "CHH" => 42,
        "O" | "OHH" => 46,
        "R" | "RIDE" | "RC" => 51,
        "C" | "CC" | "CRASH" => 55,
        "FT" | "F" => 43,
        "HF" | "PEDAL" => 44,
        "MT" => 47,
        "LT" => 45,
        _ => return c.strip_prefix('K').and_then(|n| n.parse().ok()),
    })
}

fn vel_char(v: u8) -> char {
    if v < 60 {
        'g'
    } else if v < 105 {
        'x'
    } else {
        'X'
    }
}

fn char_vel(c: char) -> Option<u8> {
    match c {
        'g' => Some(40),
        'x' | 'o' => Some(85),
        'X' | 'O' => Some(115),
        _ => None,
    }
}

fn place(p: &Pattern, grid: u32, force: bool) -> Option<BTreeMap<u8, BTreeMap<i64, DrumHit>>> {
    let total = (p.beats * grid as f64).round() as i64;
    let mut rows: BTreeMap<u8, BTreeMap<i64, DrumHit>> = BTreeMap::new();
    let mut hits = p.hits.clone();
    hits.sort_by(|a, b| a.beat.partial_cmp(&b.beat).unwrap());
    for h in hits {
        let row = rows.entry(h.key).or_default();
        let c = ((h.beat * grid as f64).round() as i64).clamp(0, total - 1);
        if !row.contains_key(&c) {
            row.insert(c, h);
            continue;
        }
        if !force {
            return None;
        }
        // Nearest free cell; the offset still carries the exact time.
        let free = (1..total).flat_map(|d| [c + d, c - d]).find(|x| (0..total).contains(x) && !row.contains_key(x))?;
        row.insert(free, h);
    }
    Some(rows)
}

/// Writes a pattern as tab text. With `keep_feel`, adds the per-hit offset and
/// velocity lines, so reading it back gives the same performance.
pub fn to_tab(p: &Pattern, keep_feel: bool) -> String {
    let mut grids = vec![p.grid];
    for g in [4, 3, 8, 6, 12, 16, 24] {
        if !grids.contains(&g) {
            grids.push(g);
        }
    }
    let (grid, rows) = grids
        .iter()
        .find_map(|&g| place(p, g, false).map(|r| (g, r)))
        .unwrap_or_else(|| (24, place(p, 24, true).unwrap_or_default()));
    let bars = p.bars();
    let cells_per_bar = (p.beats_per_bar() * grid as f64).round() as i64;
    let beat_ms = p.beat_ms();
    let mut out = format!(
        "tempo {} meter {}/{} grid {} bars {}\n",
        trim(p.bpm),
        p.meter.0,
        p.meter.1,
        grid,
        bars
    );
    let mut order: Vec<u8> = rows.keys().copied().collect();
    order.sort_by_key(|k| ROWS.iter().position(|r| r.1 == *k).unwrap_or(99));
    let mut feel = String::new();
    for key in order {
        let row = &rows[&key];
        let code = code_of(key);
        let mut line = format!("{code}|");
        for b in 0..bars as i64 {
            for c in 0..cells_per_bar {
                let cell = b * cells_per_bar + c;
                line.push(row.get(&cell).map(|h| vel_char(h.vel)).unwrap_or('-'));
            }
            line.push('|');
        }
        out.push_str(&line);
        out.push('\n');
        if keep_feel {
            feel.push_str(&format!("{code}@"));
            for (&cell, h) in row {
                let off = (h.beat - cell as f64 / grid as f64) * beat_ms;
                feel.push_str(&format!(" {}:{}", fmt_off(off), h.vel));
            }
            feel.push('\n');
        }
    }
    out.push_str(&feel);
    out
}

fn fmt_off(ms: f64) -> String {
    // Tenths of a millisecond keep the round trip well inside 1 ms; whole
    // numbers when that is exact enough, to keep the text short.
    let r = (ms * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 1e-9 { format!("{:+}", r.round() as i64) } else { format!("{:+.1}", r) }
}

fn trim(x: f64) -> String {
    if (x - x.round()).abs() < 1e-6 { format!("{}", x.round() as i64) } else { format!("{:.2}", x) }
}

/// Reads tab text (as written by `to_tab`, or by hand / by an AI: the header is
/// optional, default 120 bpm 4/4 grid 4; bar count comes from the rows).
pub fn from_tab(text: &str) -> Result<Pattern> {
    let mut bpm = 120.0;
    let mut meter = (4u8, 4u8);
    let mut grid: Option<u32> = None;
    let mut bars: Option<u32> = None;
    let mut rows: Vec<(u8, Vec<Vec<char>>)> = Vec::new();
    let mut feel: BTreeMap<u8, Vec<(f64, u8)>> = BTreeMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if let Some((code, rest)) = line.split_once('@') {
            if !code.contains('|') {
                let key = key_of(code).with_context(|| format!("unknown drum code {code:?}"))?;
                let mut list = Vec::new();
                for tok in rest.split_whitespace() {
                    let (o, v) = tok.split_once(':').with_context(|| format!("bad feel item {tok:?}"))?;
                    list.push((o.parse::<f64>()?, v.parse::<u8>()?));
                }
                feel.insert(key, list);
                continue;
            }
        }
        if let Some((code, rest)) = line.split_once('|') {
            let key = key_of(code).with_context(|| format!("unknown drum code {code:?}"))?;
            let blocks: Vec<Vec<char>> =
                rest.split('|').map(|b| b.trim()).filter(|b| !b.is_empty()).map(|b| b.chars().filter(|c| !c.is_whitespace()).collect()).collect();
            rows.push((key, blocks));
            continue;
        }
        let toks: Vec<&str> = line.split_whitespace().collect();
        let mut i = 0;
        while i + 1 < toks.len() {
            match toks[i].to_lowercase().as_str() {
                "tempo" | "bpm" => bpm = toks[i + 1].parse()?,
                "meter" | "time" => {
                    let (a, b) = toks[i + 1].split_once('/').context("meter like 4/4")?;
                    meter = (a.parse()?, b.parse()?);
                }
                "grid" => grid = Some(toks[i + 1].parse()?),
                "bars" => bars = Some(toks[i + 1].parse()?),
                _ => {}
            }
            i += 2;
        }
    }
    if rows.is_empty() {
        bail!("no drum rows");
    }
    let bpb = meter.0 as f64 * 4.0 / meter.1 as f64;
    let nbars = bars.unwrap_or_else(|| rows.iter().map(|r| r.1.len()).max().unwrap_or(1) as u32).max(1);
    // Cells per bar from the rows when the grid is not given.
    let cells = rows.iter().flat_map(|r| r.1.iter().map(|b| b.len())).max().unwrap_or(16);
    let grid = grid.unwrap_or_else(|| ((cells as f64 / bpb).round() as u32).max(1));
    let cpb = (bpb * grid as f64).round() as usize;
    let beat_ms = 60_000.0 / bpm;
    let mut p = Pattern { bpm, meter, beats: bpb * nbars as f64, grid, hits: Vec::new() };
    for (key, blocks) in rows {
        let fl = feel.get(&key);
        let mut n = 0;
        for (b, block) in blocks.iter().enumerate() {
            for (c, &ch) in block.iter().enumerate() {
                let Some(v) = char_vel(ch) else { continue };
                // A block written with a different cell count is stretched to the bar.
                let pos = if block.len() == cpb { c as f64 / grid as f64 } else { c as f64 * bpb / block.len() as f64 };
                let mut beat = b as f64 * bpb + pos;
                let mut vel = v;
                if let Some(&(off, fv)) = fl.and_then(|l| l.get(n)) {
                    beat += off / beat_ms;
                    vel = fv;
                }
                n += 1;
                p.hits.push(DrumHit { beat, key, vel });
            }
        }
    }
    p.sort();
    Ok(p)
}
