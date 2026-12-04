//! Chords: names to pitch classes, and voicings for guitar and keys.

use anyhow::{Result, bail};

/// A chord as intervals over a root.
#[derive(Clone, Debug, PartialEq)]
pub struct Chord {
    pub name: String,
    /// Pitch class of the root, 0 = C.
    pub root: u8,
    /// Pitch class of the bass (slash chords), else the root.
    pub bass: u8,
    /// Semitones above the root, sorted, starting with 0 (may go above 12).
    pub ivals: Vec<u8>,
}

impl Chord {
    pub fn third(&self) -> Option<u8> {
        self.ivals.iter().copied().find(|i| (2..=5).contains(i))
    }
    pub fn fifth(&self) -> Option<u8> {
        self.ivals.iter().copied().find(|i| (6..=8).contains(i))
    }
    pub fn seventh(&self) -> Option<u8> {
        self.ivals.iter().copied().find(|i| *i == 10 || *i == 11 || (*i == 9 && self.name.contains("dim7")))
    }
    pub fn is_power(&self) -> bool {
        self.ivals == [0, 7]
    }
    /// Pitch classes, root first.
    pub fn pcs(&self) -> Vec<u8> {
        let mut v: Vec<u8> = Vec::new();
        for i in &self.ivals {
            let p = (self.root + i) % 12;
            if !v.contains(&p) {
                v.push(p);
            }
        }
        v
    }
}

pub fn pitch_class(s: &str) -> Option<(u8, usize)> {
    let mut it = s.chars();
    let base = match it.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let mut pc = base as i32;
    let mut used = 1;
    for c in s[1..].chars() {
        match c {
            '#' | '♯' => pc += 1,
            'b' | '♭' => pc -= 1,
            _ => break,
        }
        used += c.len_utf8();
    }
    Some((pc.rem_euclid(12) as u8, used))
}

/// Parses chord names: C, Am, F#m7, Bb7, Cmaj7, Dm9, G/B, Csus4, Edim, Faug,
/// E5 (power chord), A7sus4, C6, Am6, Cadd9, Bm7b5, G13, Ab°7.
pub fn parse_chord(s: &str) -> Result<Chord> {
    let s = s.trim();
    let (main, slash) = match s.split_once('/') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };
    let Some((root, used)) = pitch_class(main) else {
        bail!("'{s}' is not a chord: a chord starts with a note letter A-G, like Am, F#7, Bbmaj7, G/B, E5")
    };
    let bass = match slash {
        Some(b) => match pitch_class(b) {
            Some((p, n)) if n == b.len() => p,
            _ => bail!("'{s}': the note after / must be a note name like G/B or D/F#"),
        },
        None => root,
    };
    let q = &main[used..];
    let mut third: Option<u8> = Some(4);
    let mut fifth: Option<u8> = Some(7);
    let mut ext: Vec<u8> = Vec::new();
    let mut maj = false;
    let mut rest = q;
    let take = |r: &mut &str, p: &str| -> bool {
        if r.starts_with(p) {
            *r = &r[p.len()..];
            true
        } else {
            false
        }
    };
    if take(&mut rest, "maj") || take(&mut rest, "Maj") || take(&mut rest, "M") || take(&mut rest, "Δ") {
        maj = true;
        if rest.is_empty() {
            ext.push(11);
        }
    } else if take(&mut rest, "m7b5") || take(&mut rest, "ø") {
        third = Some(3);
        fifth = Some(6);
        ext.push(10);
    } else if take(&mut rest, "dim7") || take(&mut rest, "°7") || take(&mut rest, "o7") {
        third = Some(3);
        fifth = Some(6);
        ext.push(9);
    } else if take(&mut rest, "dim") || take(&mut rest, "°") {
        third = Some(3);
        fifth = Some(6);
    } else if take(&mut rest, "aug") || take(&mut rest, "+") {
        fifth = Some(8);
    } else if take(&mut rest, "min") || take(&mut rest, "mi") || take(&mut rest, "m") || take(&mut rest, "-") {
        third = Some(3);
        // A minor chord with a major seventh: DmMaj7, Dmmaj7, DmM7, Dm(maj7), D-Δ7, DminMaj9.
        let r0 = rest;
        take(&mut rest, "(");
        if take(&mut rest, "maj") || take(&mut rest, "Maj") || take(&mut rest, "ma") || take(&mut rest, "M") || take(&mut rest, "Δ") {
            maj = true;
            if rest.is_empty() || rest == ")" {
                ext.push(11);
            }
        } else {
            rest = r0;
        }
    }
    let seventh = if maj { 11 } else { 10 };
    while !rest.is_empty() {
        if take(&mut rest, "13") {
            ext.extend([seventh, 14, 21]);
        } else if take(&mut rest, "11") {
            ext.extend([seventh, 14, 17]);
        } else if take(&mut rest, "9") {
            ext.extend([seventh, 14]);
        } else if take(&mut rest, "7") {
            ext.push(seventh);
        } else if take(&mut rest, "69") || take(&mut rest, "6/9") {
            ext.extend([9, 14]);
        } else if take(&mut rest, "6") {
            ext.push(9);
        } else if take(&mut rest, "5") {
            third = None;
        } else if take(&mut rest, "sus2") {
            third = Some(2);
        } else if take(&mut rest, "sus4") || take(&mut rest, "sus") {
            third = Some(5);
        } else if take(&mut rest, "add9") || take(&mut rest, "add2") {
            ext.push(14);
        } else if take(&mut rest, "add11") || take(&mut rest, "add4") {
            ext.push(17);
        } else if take(&mut rest, "b5") || take(&mut rest, "-5") {
            fifth = Some(6);
        } else if take(&mut rest, "#5") || take(&mut rest, "+5") {
            fifth = Some(8);
        } else if take(&mut rest, "b9") {
            ext.push(13);
        } else if take(&mut rest, "#9") {
            ext.push(15);
        } else if take(&mut rest, "#11") {
            ext.push(18);
        } else if take(&mut rest, "b13") {
            ext.push(20);
        } else if take(&mut rest, "alt") {
            ext.extend([10, 13, 15]);
        } else if take(&mut rest, "(") || take(&mut rest, ")") || take(&mut rest, ",") {
        } else {
            bail!("'{s}': cannot read '{rest}'. Write chords like C, Am, F#m7, Bb7, Cmaj7, Dm9, DmMaj7, G/B, Csus4, Edim, E5, C6, Cadd9, Bm7b5");
        }
    }
    let mut ivals = vec![0u8];
    ivals.extend(third);
    ivals.extend(fifth);
    ivals.extend(ext);
    ivals.sort();
    ivals.dedup();
    Ok(Chord { name: s.to_string(), root, bass, ivals })
}

/// The key's tonic chord: "E" is E major, "Em" or "E minor" is E minor.
pub fn key_chord(key: &str) -> Chord {
    let k = key.trim().replace(" minor", "m").replace(" major", "").replace(" min", "m").replace(" maj", "");
    parse_chord(&k).unwrap_or_else(|_| parse_chord("C").unwrap())
}

/// A guitar chord shape, real-pitch MIDI keys low to high: barre shapes on the
/// sixth string (roots E to G#) or the fifth string (roots A to D#), the way a
/// rhythm guitarist plays them. Power chords are root, fifth, octave.
pub fn guitar_voicing(c: &Chord) -> Vec<u8> {
    let pc = c.root as i32;
    // Root on the low E string (40) for E..G#, on the A string (45) for A..D#.
    let r6 = 40 + (pc - 4).rem_euclid(12);
    let r = if r6 <= 44 { r6 } else { 45 + (pc - 9).rem_euclid(12) };
    let e_shape = r < 45;
    if c.is_power() {
        return vec![r as u8, (r + 7) as u8, (r + 12) as u8];
    }
    let third = c.third().map(|t| t as i32);
    let fifth = c.fifth().unwrap_or(7) as i32;
    let sev = c.seventh().map(|t| t as i32);
    let six = c.ivals.contains(&9) && sev != Some(9);
    let nine = c.ivals.iter().any(|i| (13..=15).contains(i));
    let mut v: Vec<i32> = if e_shape {
        // R 5 R 3 5 R
        vec![r, r + fifth, r + 12, r + 12 + third.unwrap_or(7), r + 12 + fifth, r + 24]
    } else {
        // R 5 R 3 5
        vec![r, r + fifth, r + 12, r + 12 + third.unwrap_or(7), r + 12 + fifth]
    };
    if third.is_none() {
        v[3] = r + 12 + fifth;
    }
    if let Some(s) = sev {
        // The octave on the D (E shape) or G string (A shape) becomes the seventh.
        if e_shape { v[2] = r + s } else { v[2] = r + s };
    }
    if six {
        let i = if e_shape { 5 } else { 4 };
        v[i] = r + 12 + 9;
        if e_shape {
            v[5] = r + 21;
        }
    }
    if nine {
        let n = c.ivals.iter().copied().find(|i| (13..=15).contains(i)).unwrap() as i32;
        let i = if e_shape { 5 } else { 4 };
        v[i] = r + 12 + n;
    }
    v.sort();
    v.dedup();
    v.into_iter().map(|k| k as u8).collect()
}

/// A keyboard voicing near `centre`: three or four notes in close position,
/// moving as little as possible from `prev` (smooth voice leading).
pub fn keys_voicing(c: &Chord, prev: Option<&[u8]>, centre: i32) -> Vec<u8> {
    let mut pcs: Vec<u8> = Vec::new();
    let third = c.third();
    let fifth = c.fifth();
    let has_ext = c.ivals.iter().any(|i| *i >= 9);
    // Rich chords drop the root and the fifth first: the bass has the root.
    for i in &c.ivals {
        if *i == 0 && c.ivals.len() >= 4 {
            continue;
        }
        if Some(*i) == fifth && c.ivals.len() >= 5 {
            continue;
        }
        let p = (c.root + i) % 12;
        if !pcs.contains(&p) {
            pcs.push(p);
        }
    }
    if pcs.len() < 3 && !has_ext {
        pcs = c.pcs();
    }
    let _ = third;
    if pcs.len() > 4 {
        pcs.truncate(4);
    }
    let mut best: (i32, Vec<u8>) = (i32::MAX, Vec::new());
    for low in (centre - 10)..=(centre + 2) {
        if !pcs.contains(&(low.rem_euclid(12) as u8)) {
            continue;
        }
        // Stack the pitch classes upwards from this bottom note.
        let mut v = vec![low];
        let mut cur = low;
        for _ in 1..pcs.len() {
            let mut k = cur + 1;
            while !pcs.contains(&(k.rem_euclid(12) as u8)) || v.iter().any(|x| x.rem_euclid(12) == k.rem_euclid(12)) {
                k += 1;
            }
            v.push(k);
            cur = k;
        }
        let cost = match prev {
            Some(p) if !p.is_empty() => {
                let mut s = 0;
                for (i, k) in v.iter().enumerate() {
                    let pk = p[i.min(p.len() - 1)] as i32;
                    s += (k - pk).abs();
                }
                s + (v[0] + v[v.len() - 1] - 2 * centre).abs() / 4
            }
            _ => ((v[0] + v[v.len() - 1]) / 2 - centre).abs(),
        };
        if cost < best.0 {
            best = (cost, v.iter().map(|k| *k as u8).collect());
        }
    }
    best.1
}

/// Note names: "E4", "F#3", "Bb2" (C4 = 60) or a MIDI number.
pub fn parse_key(s: &str) -> Result<u8> {
    let s = s.trim();
    if let Ok(n) = s.parse::<u8>() {
        if n <= 127 {
            return Ok(n);
        }
    }
    let Some((pc, used)) = pitch_class(s) else { bail!("'{s}' is not a note: write a name and octave like E4, F#3, Bb2 (C4 is middle C), or a MIDI number") };
    let oct: i32 = s[used..].parse().map_err(|_| anyhow::anyhow!("'{s}' needs an octave number, like E4 or Bb2 (C4 is middle C)"))?;
    let k = (oct + 1) * 12 + pc as i32;
    if !(0..=127).contains(&k) {
        bail!("'{s}' is out of range");
    }
    Ok(k as u8)
}

pub fn key_name(k: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
    format!("{}{}", N[(k % 12) as usize], k as i32 / 12 - 1)
}

const SHARPS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const FLATS: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];

/// A pitch class spelled with sharps or flats.
pub fn note_name(pc: u8, flats: bool) -> &'static str {
    if flats { FLATS[(pc % 12) as usize] } else { SHARPS[(pc % 12) as usize] }
}

/// A key's tonic and whether it is minor: "E minor", "Em", "E min", "A major", "A", "F#m".
pub fn key_tonic(key: &str) -> Option<(u8, bool)> {
    let key = key.trim();
    let (pc, used) = pitch_class(key)?;
    let rest = key[used..].trim().to_lowercase();
    let minor = rest.starts_with("min") || rest == "m" || rest.starts_with("m ") || rest.starts_with("m:") || rest.starts_with(":min");
    Some((pc, minor))
}

/// The key signature as the pitch class of the major key that shares it: E minor and G major
/// are both 7 (the same notes).
pub fn key_sig(key: &str) -> Option<u8> {
    key_tonic(key).map(|(pc, minor)| (pc + if minor { 3 } else { 0 }) % 12)
}

/// Whether a key signature (see `key_sig`) is written with flats: F, Bb, Eb, Ab, Db and
/// their minors. The others, F# major / D# minor included, use sharps.
pub fn sig_flats(sig: u8) -> bool {
    matches!(sig % 12, 5 | 10 | 3 | 8 | 1)
}

/// The smallest move (-6..=6 semitones, -6 rather than +6) from one key signature to another.
pub fn shift_between(from_sig: u8, to_sig: u8) -> i32 {
    let d = (to_sig as i32 - from_sig as i32).rem_euclid(12);
    if d >= 6 { d - 12 } else { d }
}

/// A note name or a chord name moved by `semis`, the root and a slash bass respelled; the rest
/// is kept as written ("C#m7" up 1 is "Dm7", "G/B" up 2 is "A/C#", "E:min" up 2 is "F#:min").
/// Text that does not start with a note letter comes back unchanged.
pub fn move_name(name: &str, semis: i32, flats: bool) -> String {
    let Some((pc, used)) = pitch_class(name) else { return name.to_string() };
    let root = note_name((pc as i32 + semis).rem_euclid(12) as u8, flats);
    let rest = &name[used..];
    match rest.rsplit_once('/') {
        Some((q, b)) if pitch_class(b).is_some_and(|(_, n)| n == b.len()) => {
            let (bp, _) = pitch_class(b).unwrap();
            format!("{root}{q}/{}", note_name((bp as i32 + semis).rem_euclid(12) as u8, flats))
        }
        _ => format!("{root}{rest}"),
    }
}

/// A chord line ("Em | C . G | % | D") moved by `semis`; bar lines, holds and spacing are kept.
pub fn move_chords(text: &str, semis: i32, flats: bool) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let mut word = String::new();
    for c in text.chars() {
        if c.is_whitespace() || c == '|' {
            if !word.is_empty() {
                out.push_str(&move_name(&word, semis, flats));
                word.clear();
            }
            out.push(c);
        } else {
            word.push(c);
        }
    }
    if !word.is_empty() {
        out.push_str(&move_name(&word, semis, flats));
    }
    out
}

/// A key name moved by `semis`, written as it was ("E minor" up 2 is "F# minor", "Am" up 1
/// is "Bbm"), spelled the way the new key is written.
pub fn move_key_name(key: &str, semis: i32) -> String {
    let Some(sig) = key_sig(key) else { return key.to_string() };
    let flats = sig_flats((sig as i32 + semis).rem_euclid(12) as u8);
    let key = key.trim();
    let Some((pc, used)) = pitch_class(key) else { return key.to_string() };
    format!("{}{}", note_name((pc as i32 + semis).rem_euclid(12) as u8, flats), &key[used..])
}

/// The key signature that fits a chord line best (see `key_sig`): the major scale holding the
/// most chord roots as chords of the key (a minor chord on its 2nd, 3rd or 6th, a major chord
/// on its 1st, 4th or 5th), the first and last chords as home breaking ties. None without chords.
pub fn chords_sig(text: &str) -> Option<u8> {
    let chords: Vec<Chord> = text.split(|c: char| c.is_whitespace() || c == '|').filter_map(|w| parse_chord(w).ok()).collect();
    if chords.is_empty() {
        return None;
    }
    let mut best = (f64::MIN, 0u8);
    for sig in 0..12u8 {
        let mut score = 0.0;
        for c in &chords {
            let d = (c.root as i32 - sig as i32).rem_euclid(12);
            let minor = c.third() == Some(3);
            let major = c.third() == Some(4);
            score += match d {
                0 | 5 | 7 if major => 1.0,
                2 | 4 | 9 if minor => 1.0,
                11 if minor && c.fifth() == Some(6) => 1.0,
                0 | 2 | 4 | 5 | 7 | 9 | 11 if !minor && !major => 0.8,
                0 | 2 | 4 | 5 | 7 | 9 | 11 => 0.3,
                _ => 0.0,
            };
        }
        for c in [chords.first(), chords.last()].into_iter().flatten() {
            let d = (c.root as i32 - sig as i32).rem_euclid(12);
            if (d == 0 && c.third() != Some(3)) || (d == 9 && c.third() != Some(4)) {
                score += 0.25;
            }
        }
        if score > best.0 {
            best = (score, sig);
        }
    }
    Some(best.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_keys() {
        assert_eq!(move_chords("Em | C | G | D", 2, false), "F#m | D | A | E");
        assert_eq!(move_chords("F#m | D | A | E", -2, false), "Em | C | G | D");
        assert_eq!(move_chords("Am7 . G/B | % |C", 1, true), "Bbm7 . Ab/C | % |Db");
        assert_eq!(move_name("E:min", 2, false), "F#:min");
        assert_eq!(move_key_name("E minor", 2), "F# minor");
        assert_eq!(move_key_name("Am", 1), "Bbm");
        assert_eq!(move_key_name("G major", -2), "F major");
        assert_eq!(key_sig("E minor"), key_sig("G major"));
        assert_eq!(key_sig("Em"), Some(7));
        assert_eq!(key_sig("A major"), Some(9));
        assert_eq!(shift_between(7, 0), 5);
        assert_eq!(shift_between(9, 7), -2);
        assert_eq!(shift_between(0, 6), -6);
        assert_eq!(chords_sig("Em | C | G | D"), Some(7));
        assert_eq!(chords_sig("A | D | E | A"), Some(9));
        assert_eq!(chords_sig("Am | F | C | G"), Some(0));
    }
    #[test]
    fn chords() {
        assert_eq!(parse_chord("Am").unwrap().ivals, vec![0, 3, 7]);
        assert_eq!(parse_chord("F#m7").unwrap().root, 6);
        assert_eq!(parse_chord("Cmaj7").unwrap().ivals, vec![0, 4, 7, 11]);
        assert_eq!(parse_chord("G7").unwrap().ivals, vec![0, 4, 7, 10]);
        assert_eq!(parse_chord("E5").unwrap().ivals, vec![0, 7]);
        assert_eq!(parse_chord("G/B").unwrap().bass, 11);
        assert_eq!(parse_chord("Bm7b5").unwrap().ivals, vec![0, 3, 6, 10]);
        for c in ["DmMaj7", "Dmmaj7", "DmM7", "Dm(maj7)", "D-Δ7", "DmΔ7", "DminMaj7", "Dm(Maj7)", "DmΔ"] {
            assert_eq!(parse_chord(c).unwrap().ivals, vec![0, 3, 7, 11], "{c}");
        }
        assert_eq!(parse_chord("CmMaj9").unwrap().ivals, vec![0, 3, 7, 11, 14]);
        assert_eq!(parse_chord("Cm(add9)").unwrap().ivals, vec![0, 3, 7, 14]);
        assert_eq!(parse_chord("Cm7").unwrap().ivals, vec![0, 3, 7, 10]);
        assert_eq!(parse_chord("Dsus4").unwrap().ivals, vec![0, 5, 7]);
        assert!(parse_chord("H7").is_err());
        assert_eq!(guitar_voicing(&parse_chord("E").unwrap()), vec![40, 47, 52, 56, 59, 64]);
        assert_eq!(guitar_voicing(&parse_chord("A").unwrap()), vec![45, 52, 57, 61, 64]);
        assert_eq!(guitar_voicing(&parse_chord("G").unwrap()), vec![43, 50, 55, 59, 62, 67]);
        assert_eq!(parse_key("C4").unwrap(), 60);
        assert_eq!(parse_key("E1").unwrap(), 28);
        let v = keys_voicing(&parse_chord("C").unwrap(), None, 60);
        assert_eq!(v.len(), 3);
    }
}

/// The key a chord list is most likely in, judged by its notes ("E minor", "Bb major"). Of the major scales
/// holding the most of its notes, and their relative minors, the one whose home chord the list starts on,
/// ends on and comes back to most wins. Between a major and a minor on the same home note (E5 | Am | B5 | E),
/// the notes that tell them apart decide, and a tie goes to minor when it starts on a minor or power chord.
/// None when no chord can be read. `%`, `.`, `-` and `/` are skipped.
pub fn key_of_chords(chords: &str) -> Option<String> {
    let list: Vec<Chord> = chords
        .split(|c: char| c.is_whitespace() || c == '|')
        .filter(|w| !matches!(*w, "" | "%" | "." | "-" | "/"))
        .filter_map(|w| parse_chord(w).ok())
        .collect();
    let first = list.first()?;
    let last = list.last()?;
    let pcs: Vec<u8> = list.iter().flat_map(|c| c.pcs()).map(|p| p % 12).collect();
    let share = |sig: u8| -> f32 {
        let inn = pcs.iter().filter(|p| [0u8, 2, 4, 5, 7, 9, 11].contains(&((*p + 12 - sig) % 12))).count();
        inn as f32 / pcs.len().max(1) as f32
    };
    let best = (0..12u8).map(share).fold(0.0f32, f32::max);
    let has = |pc: u8| pcs.iter().filter(|p| **p == pc % 12).count() as i32;
    let opens_dark = first.third().is_none_or(|t| t == 3);
    let mut pick: Option<(f32, u8, bool)> = None;
    for sig in 0..12u8 {
        if share(sig) < best - 0.02 {
            continue;
        }
        for minor in [false, true] {
            let tonic = if minor { (sig + 9) % 12 } else { sig };
            let mut score = 0.0f32;
            if first.root % 12 == tonic {
                score += 3.0;
            }
            if last.root % 12 == tonic {
                score += 2.0;
            }
            score += list.iter().filter(|c| c.root % 12 == tonic).count() as f32;
            // The third, sixth and seventh above the home note tell major from minor.
            let dark = has(tonic + 3) + has(tonic + 8) + has(tonic + 10);
            let bright = has(tonic + 4) + has(tonic + 9) + has(tonic + 11);
            if (dark > bright && minor) || (bright > dark && !minor) {
                score += 1.0;
            } else if dark == bright && minor == opens_dark {
                score += 0.5;
            }
            if pick.is_none_or(|p| score > p.0) {
                pick = Some((score, sig, minor));
            }
        }
    }
    let (_, sig, minor) = pick?;
    let tonic = if minor { (sig + 9) % 12 } else { sig };
    Some(format!("{} {}", note_name(tonic, sig_flats(sig)), if minor { "minor" } else { "major" }))
}

#[cfg(test)]
mod key_of_chords_tests {
    use super::key_of_chords;

    #[test]
    fn keys_read_from_chords() {
        assert_eq!(key_of_chords("E5 | Am | B5 | E").as_deref(), Some("E minor"));
        assert_eq!(key_of_chords("E | A | D | G | E | Am | D5 | G").as_deref(), Some("E minor"));
        assert_eq!(key_of_chords("C | G | Am | F").as_deref(), Some("C major"));
        assert_eq!(key_of_chords("Am | F | C | G").as_deref(), Some("A minor"));
        assert_eq!(key_of_chords("Em | C | G | D").as_deref(), Some("E minor"));
        assert_eq!(key_of_chords("E5 | D5 | C5 | D5").as_deref(), Some("E minor"));
        assert_eq!(key_of_chords("G | C | D | G").as_deref(), Some("G major"));
        assert_eq!(key_of_chords("Bb | Eb | F | Bb").as_deref(), Some("Bb major"));
        assert_eq!(key_of_chords("% | ."), None);
    }
}
