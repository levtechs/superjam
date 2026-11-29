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
            bail!("'{s}': cannot read '{rest}'. Write chords like C, Am, F#m7, Bb7, Cmaj7, Dm9, G/B, Csus4, Edim, E5, C6, Cadd9, Bm7b5");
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chords() {
        assert_eq!(parse_chord("Am").unwrap().ivals, vec![0, 3, 7]);
        assert_eq!(parse_chord("F#m7").unwrap().root, 6);
        assert_eq!(parse_chord("Cmaj7").unwrap().ivals, vec![0, 4, 7, 11]);
        assert_eq!(parse_chord("G7").unwrap().ivals, vec![0, 4, 7, 10]);
        assert_eq!(parse_chord("E5").unwrap().ivals, vec![0, 7]);
        assert_eq!(parse_chord("G/B").unwrap().bass, 11);
        assert_eq!(parse_chord("Bm7b5").unwrap().ivals, vec![0, 3, 6, 10]);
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
