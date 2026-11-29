//! Reads the part of the SFZ format that drum kits use.
//!
//! Handled: `#include`, `#define` (with names that contain underscores, so a
//! variable is matched by the longest defined name), the header levels
//! control / global / master / group / region, keys, velocity layers,
//! round-robin positions, volumes, pan, tune, choke groups, key switches and
//! controller conditions (evaluated once against the kit's default values).

use anyhow::{Context, Result, bail};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Region {
    /// File to play; `None` for the silent regions kits use to trigger chokes.
    pub sample: Option<PathBuf>,
    pub lokey: u8,
    pub hikey: u8,
    pub lovel: u8,
    pub hivel: u8,
    pub seq_length: u32,
    pub seq_position: u32,
    pub volume_db: f32,
    pub pan: f32,
    pub tune_cents: f32,
    /// 0 to 1: how much velocity scales the level.
    pub veltrack: f32,
    pub group: i64,
    pub off_by: i64,
    pub off_time: f32,
    /// The key at which the sample plays at its recorded pitch (`pitch_keycenter`,
    /// or `key` when only that is given). `None` when the file names neither.
    pub pitch_keycenter: Option<u8>,
    /// Random round robin: the region plays when a random number in 0..1 falls in `lorand..hirand`.
    pub lorand: f32,
    pub hirand: f32,
    /// Amplitude envelope times in seconds.
    pub ampeg_attack: f32,
    pub ampeg_release: f32,
    /// Random level change per note, in dB (`amp_random`).
    pub amp_random: f32,
    /// Release samples: dB of level lost per second the note was held (`rt_decay`).
    pub rt_decay: f32,
    /// `attack` (default) or `release`.
    pub trigger: String,
    /// Points of a custom velocity curve (`amp_velcurve_N=gain`), sorted by velocity.
    pub velcurve: Vec<(u8, f32)>,
}

impl Region {
    /// Gain for a velocity, following `amp_velcurve_N` points when the region has
    /// them (linear between points, from 0 at velocity 0), else `amp_veltrack`.
    pub fn vel_gain(&self, vel: u8) -> f32 {
        if self.velcurve.is_empty() {
            let v = vel as f32 / 127.0;
            return 1.0 - self.veltrack + self.veltrack * v * v;
        }
        let mut pts: Vec<(f32, f32)> = vec![(0.0, 0.0)];
        pts.extend(self.velcurve.iter().map(|(k, g)| (*k as f32, *g)));
        if pts.last().map(|p| p.0 < 127.0).unwrap_or(true) {
            pts.push((127.0, 1.0));
        }
        let v = vel as f32;
        for w in pts.windows(2) {
            if v <= w[1].0 {
                let t = if w[1].0 > w[0].0 { (v - w[0].0) / (w[1].0 - w[0].0) } else { 1.0 };
                return w[0].1 + (w[1].1 - w[0].1) * t;
            }
        }
        1.0
    }
}

#[derive(Default)]
pub struct Sfz {
    /// Regions that play when a key goes down.
    pub regions: Vec<Region>,
    /// Regions that play when a key is released (`trigger=release`).
    pub release: Vec<Region>,
}

type Ops = HashMap<String, String>;

struct Expander {
    root: PathBuf,
    defines: HashMap<String, String>,
    out: String,
}

impl Expander {
    fn subst(&self, text: &str) -> String {
        if !text.contains('$') {
            return text.to_string();
        }
        let bytes = text.as_bytes();
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'$' {
                let rest = &text[i + 1..];
                let mut end = 0;
                for (j, c) in rest.char_indices() {
                    if c.is_ascii_alphanumeric() || c == '_' {
                        end = j + 1;
                    } else {
                        break;
                    }
                }
                // Longest defined name that starts here.
                let mut hit = None;
                let mut len = end;
                while len > 0 {
                    if let Some(v) = self.defines.get(&rest[..len]) {
                        hit = Some((len, v));
                        break;
                    }
                    len -= 1;
                }
                if let Some((len, v)) = hit {
                    out.push_str(v);
                    i += 1 + len;
                    continue;
                }
            }
            let ch = text[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
        out
    }

    fn file(&mut self, path: &Path, depth: usize) -> Result<()> {
        if depth > 16 {
            bail!("#include is nested too deeply at {}", path.display());
        }
        let text = std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
        for raw in text.lines() {
            let line = match raw.find("//") {
                Some(i) => &raw[..i],
                None => raw,
            };
            let mut rest = line.trim();
            while !rest.is_empty() {
                if let Some(r) = rest.strip_prefix("#include") {
                    let r = r.trim_start();
                    let Some(r) = r.strip_prefix('"') else { bail!("bad #include in {}", path.display()) };
                    let Some(end) = r.find('"') else { bail!("bad #include in {}", path.display()) };
                    let inc = self.subst(&r[..end]).replace('\\', "/");
                    let p = self.root.join(inc);
                    self.file(&p, depth + 1)?;
                    rest = r[end + 1..].trim_start();
                } else if let Some(r) = rest.strip_prefix("#define") {
                    let r = r.trim_start();
                    let mut it = r.splitn(2, char::is_whitespace);
                    let name = it.next().unwrap_or("").trim_start_matches('$').to_string();
                    let after = it.next().unwrap_or("").trim_start();
                    let (val, tail) = match after.find(char::is_whitespace) {
                        Some(i) => (&after[..i], after[i..].trim_start()),
                        None => (after, ""),
                    };
                    let val = self.subst(val);
                    self.defines.insert(name, val);
                    rest = tail;
                } else {
                    let cut = [rest.find("#define"), rest.find("#include")].into_iter().flatten().min().unwrap_or(rest.len());
                    let piece = self.subst(&rest[..cut]);
                    self.out.push_str(&piece);
                    self.out.push('\n');
                    rest = rest[cut..].trim_start();
                }
            }
        }
        Ok(())
    }
}

fn f(ops: &Ops, k: &str, d: f32) -> f32 {
    ops.get(k).and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(d)
}

fn key_num(s: &str) -> Option<u8> {
    let s = s.trim();
    if let Ok(n) = s.parse::<i32>() {
        return Some(n.clamp(0, 127) as u8);
    }
    // Note names such as c4 or f#2; middle C (c4) is 60.
    let lower = s.to_lowercase();
    let mut chars = lower.chars();
    let base = match chars.next()? {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (acc, oct) = if let Some(r) = rest.strip_prefix('#') {
        (1, r)
    } else if let Some(r) = rest.strip_prefix('b') {
        (-1, r)
    } else {
        (0, rest.as_str())
    };
    let oct: i32 = oct.parse().ok()?;
    Some(((oct + 1) * 12 + base + acc).clamp(0, 127) as u8)
}

impl Sfz {
    pub fn load(path: &Path) -> Result<Self> {
        let root = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let mut ex = Expander { root: root.clone(), defines: HashMap::new(), out: String::new() };
        ex.file(path, 0)?;

        let mut control: Ops = HashMap::new();
        let mut levels: [Ops; 4] = Default::default(); // global, master, group, region
        let mut level: Option<usize> = None; // None = control or before any header
        let mut in_region = false;
        let mut last_key: Option<String> = None;
        let mut done: Vec<Ops> = Vec::new();

        let flush = |levels: &[Ops; 4], done: &mut Vec<Ops>| {
            let mut merged: Ops = HashMap::new();
            for l in levels.iter() {
                for (k, v) in l {
                    merged.insert(k.clone(), v.clone());
                }
            }
            done.push(merged);
        };

        for tok in ex.out.split_whitespace() {
            if tok.starts_with('<') && tok.ends_with('>') {
                if in_region {
                    flush(&levels, &mut done);
                    in_region = false;
                }
                last_key = None;
                match &tok[1..tok.len() - 1] {
                    "control" => level = None,
                    "global" => {
                        levels = Default::default();
                        level = Some(0);
                    }
                    "master" => {
                        levels[1].clear();
                        levels[2].clear();
                        levels[3].clear();
                        level = Some(1);
                    }
                    "group" => {
                        levels[2].clear();
                        levels[3].clear();
                        level = Some(2);
                    }
                    "region" => {
                        levels[3].clear();
                        level = Some(3);
                        in_region = true;
                    }
                    _ => level = Some(3.min(level.unwrap_or(0))),
                }
                continue;
            }
            let target: &mut Ops = match level {
                None => &mut control,
                Some(i) => &mut levels[i],
            };
            if let Some(eq) = tok.find('=') {
                let (k, v) = (&tok[..eq], &tok[eq + 1..]);
                target.insert(k.to_string(), v.to_string());
                last_key = Some(k.to_string());
            } else if let Some(k) = &last_key {
                // A value with spaces in it continues here.
                if let Some(v) = target.get_mut(k) {
                    v.push(' ');
                    v.push_str(tok);
                }
            }
        }
        if in_region {
            flush(&levels, &mut done);
        }

        // Controller defaults, on the 0..127 scale.
        let mut cc: HashMap<u32, f32> = HashMap::new();
        for (k, v) in &control {
            if let Some(n) = k.strip_prefix("set_hdcc") {
                if let (Ok(n), Ok(v)) = (n.parse::<u32>(), v.parse::<f32>()) {
                    cc.insert(n, v * 127.0);
                }
            } else if let Some(n) = k.strip_prefix("set_cc") {
                if let (Ok(n), Ok(v)) = (n.parse::<u32>(), v.parse::<f32>()) {
                    cc.insert(n, v);
                }
            }
        }
        let default_path = control.get("default_path").cloned().unwrap_or_default().replace('\\', "/");

        let mut regions = Vec::new();
        let mut release = Vec::new();
        for ops in done {
            let sw_default = ops.get("sw_default").and_then(|v| key_num(v));
            let trigger = ops.get("trigger").map(|t| t.trim().to_string()).unwrap_or_else(|| "attack".to_string());
            if trigger != "attack" && trigger != "release" {
                continue;
            }
            // Key switch: keep only what plays in the kit's default mode.
            if let Some(last) = ops.get("sw_last").and_then(|v| key_num(v)) {
                if sw_default.is_some() && Some(last) != sw_default {
                    continue;
                }
            }
            // Controller conditions against default controller values.
            let mut ok = true;
            for (k, v) in &ops {
                let (is_lo, n) = if let Some(n) = k.strip_prefix("locc") {
                    (true, n)
                } else if let Some(n) = k.strip_prefix("hicc") {
                    (false, n)
                } else {
                    continue;
                };
                let (Ok(n), Ok(v)) = (n.parse::<u32>(), v.parse::<f32>()) else { continue };
                let cur = cc.get(&n).copied().unwrap_or(0.0);
                if (is_lo && cur < v) || (!is_lo && cur > v) {
                    ok = false;
                }
            }
            if !ok {
                continue;
            }
            let Some(sample) = ops.get("sample") else { continue };
            let (lokey, hikey) = match ops.get("key").and_then(|v| key_num(v)) {
                Some(k) => (k, k),
                None => (
                    ops.get("lokey").and_then(|v| key_num(v)).unwrap_or(0),
                    ops.get("hikey").and_then(|v| key_num(v)).unwrap_or(127),
                ),
            };
            let sample = if sample.starts_with('*') {
                None
            } else {
                Some(root.join(format!("{}{}", default_path, sample.replace('\\', "/"))))
            };
            let mut velcurve: Vec<(u8, f32)> = ops
                .iter()
                .filter_map(|(k, v)| Some((k.strip_prefix("amp_velcurve_")?.parse::<u8>().ok()?, v.trim().parse::<f32>().ok()?)))
                .collect();
            velcurve.sort_by_key(|p| p.0);
            let region = Region {
                pitch_keycenter: ops.get("pitch_keycenter").and_then(|v| key_num(v)).or_else(|| ops.get("key").and_then(|v| key_num(v))),
                lorand: f(&ops, "lorand", 0.0),
                hirand: f(&ops, "hirand", 1.0),
                ampeg_attack: f(&ops, "ampeg_attack", 0.0),
                ampeg_release: f(&ops, "ampeg_release", 0.001),
                amp_random: f(&ops, "amp_random", 0.0),
                rt_decay: f(&ops, "rt_decay", 0.0),
                trigger: trigger.clone(),
                velcurve,
                sample,
                lokey,
                hikey,
                lovel: f(&ops, "lovel", 0.0) as u8,
                hivel: f(&ops, "hivel", 127.0) as u8,
                seq_length: f(&ops, "seq_length", 1.0).max(1.0) as u32,
                seq_position: f(&ops, "seq_position", 1.0).max(1.0) as u32,
                volume_db: f(&ops, "volume", 0.0)
                    + f(&ops, "group_volume", 0.0)
                    + f(&ops, "master_volume", 0.0)
                    + f(&ops, "global_volume", 0.0),
                pan: f(&ops, "pan", 0.0),
                tune_cents: f(&ops, "tune", 0.0) + f(&ops, "pitch", 0.0),
                veltrack: f(&ops, "amp_veltrack", 100.0) / 100.0,
                group: f(&ops, "group", 0.0) as i64,
                off_by: f(&ops, "off_by", 0.0) as i64,
                off_time: f(&ops, "off_time", 0.006),
            };
            if trigger == "release" {
                release.push(region);
            } else {
                regions.push(region);
            }
        }
        Ok(Sfz { regions, release })
    }
}
