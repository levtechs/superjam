//! The groove library index: every groove read once, with what search and the
//! feel model need per file and per bar. Cached as JSON so start-up is instant.

use crate::dataset::{self, Entry};
use crate::midi::read_gmd;
use crate::pattern::{Inst, Pattern, fill_bars};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const INDEX_VERSION: u32 = 4;

/// One bar on a sixteenth grid (steps = beats in the bar x 4). Bit `s` of a mask
/// is set when that instrument plays on step `s`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BarInfo {
    pub bar: u32,
    pub steps: u8,
    pub kick: u32,
    pub snare: u32,
    /// Hi-hat (closed, open, tight) only.
    pub hat: u32,
    pub ride: u32,
    pub tom: u32,
    pub crash: u32,
    /// Loudest velocity per step, as hex pairs ("00" = no hit).
    #[serde(with = "hex")]
    pub kick_vel: Vec<u8>,
    #[serde(with = "hex")]
    pub snare_vel: Vec<u8>,
    #[serde(with = "hex")]
    pub hat_vel: Vec<u8>,
    pub hits: u16,
    /// Hits per beat.
    pub density: f32,
    /// 0 = straight, 1 = full triplet swing.
    pub swing: f32,
    pub vel_mean: f32,
    pub fill: bool,
    /// Snare only on beat 3 (of 4), no snare on 2 and 4.
    pub half_time: bool,
    /// Mean offset from the sixteenth grid in ms, kick / snare / hat-or-ride.
    pub lean_ms: [f32; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileInfo {
    pub entry: Entry,
    pub bpm: f64,
    pub meter: (u8, u8),
    pub beats_per_bar: f64,
    /// Grid detected for the whole file: 4 = sixteenths, 3 = triplets.
    pub grid: u32,
    pub bars: Vec<BarInfo>,
    /// Over the non-fill bars: share of bars that play each sixteenth step.
    pub kick_p: Vec<f32>,
    pub snare_p: Vec<f32>,
    /// Hat or ride, whichever keeps time.
    pub hat_p: Vec<f32>,
    pub density: f32,
    pub swing: f32,
    pub vel_mean: f32,
    /// Share of snare hits that are ghost notes (velocity under 50).
    pub ghost_share: f32,
    /// Share of time-keeping hits on the ride.
    pub ride_share: f32,
    pub tom_rate: f32,
    pub half_time_share: f32,
    pub fill_share: f32,
    /// A bar to start a loop on: the first bar playing the file's most common
    /// pattern.
    pub loop_start: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Index {
    pub version: u32,
    pub stamp: String,
    pub source: PathBuf,
    pub files: Vec<FileInfo>,
}

#[derive(Clone, Debug)]
pub struct LoadReport {
    pub from_cache: bool,
    pub seconds: f64,
    pub cache_bytes: u64,
    pub files: usize,
    pub bars: usize,
    pub skipped: Vec<String>,
}

mod hex {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        let mut out = String::with_capacity(v.len() * 2);
        for b in v {
            out.push_str(&format!("{b:02x}"));
        }
        s.serialize_str(&out)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(serde::de::Error::custom)).collect()
    }
}

/// How late the offbeats sit, from 0 (straight) to 1 (triplet swing). Looks at
/// sixteenth offbeats when there are enough of them, else eighth offbeats.
pub fn swing_of(fracs: &[f64]) -> f32 {
    let sixteenth: Vec<f64> = fracs
        .iter()
        .filter_map(|&f| {
            if f > 0.15 && f < 0.42 {
                Some((f - 0.25) * 12.0)
            } else if f > 0.68 && f < 0.9 {
                Some((f - 0.75) * 12.0)
            } else {
                None
            }
        })
        .collect();
    let eighth: Vec<f64> = fracs.iter().filter(|&&f| f > 0.42 && f < 0.68).map(|&f| (f - 0.5) * 6.0).collect();
    let pick = if sixteenth.len() >= 3 && sixteenth.len() * 2 >= eighth.len() { sixteenth } else { eighth };
    if pick.is_empty() {
        return 0.0;
    }
    let mut v = pick;
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2].clamp(-0.5, 1.5) as f32
}

fn is_half_time(snare_steps: u32, steps: u8) -> bool {
    steps == 16 && snare_steps & (1 << 8) != 0 && snare_steps & ((1 << 4) | (1 << 12)) == 0
}

/// Analyses one groove. Public so hand-made or edited patterns can be described
/// the same way as library ones.
pub fn describe(p: &Pattern) -> (Vec<BarInfo>, u32) {
    let bpb = p.beats_per_bar();
    let steps = (bpb * 4.0).round().max(1.0) as usize;
    let nb = p.bars() as usize;
    let fills = fill_bars(p);
    let beat_ms = p.beat_ms();
    let mut bars: Vec<BarInfo> = (0..nb)
        .map(|b| BarInfo {
            bar: b as u32,
            steps: steps as u8,
            kick: 0,
            snare: 0,
            hat: 0,
            ride: 0,
            tom: 0,
            crash: 0,
            kick_vel: vec![0; steps],
            snare_vel: vec![0; steps],
            hat_vel: vec![0; steps],
            hits: 0,
            density: 0.0,
            swing: 0.0,
            vel_mean: 0.0,
            fill: fills[b],
            half_time: false,
            lean_ms: [0.0; 3],
        })
        .collect();
    let mut fracs: Vec<Vec<f64>> = vec![Vec::new(); nb];
    let mut vsum = vec![0f64; nb];
    let mut lean = vec![[(0f64, 0usize); 3]; nb];
    for h in &p.hits {
        let gstep = (h.beat * 4.0).round() as i64;
        let b = (gstep.div_euclid(steps as i64)).clamp(0, nb as i64 - 1) as usize;
        let s = (gstep - (b * steps) as i64).clamp(0, steps as i64 - 1) as usize;
        let bit = 1u32 << s.min(31);
        let bar = &mut bars[b];
        bar.hits += 1;
        vsum[b] += h.vel as f64;
        let off = (h.beat - gstep as f64 / 4.0) * beat_ms;
        let lane = match Inst::of(h.key) {
            Some(Inst::Kick) => {
                bar.kick |= bit;
                bar.kick_vel[s] = bar.kick_vel[s].max(h.vel);
                Some(0)
            }
            Some(Inst::Snare) => {
                bar.snare |= bit;
                bar.snare_vel[s] = bar.snare_vel[s].max(h.vel);
                Some(1)
            }
            Some(Inst::Hat) => {
                bar.hat |= bit;
                bar.hat_vel[s] = bar.hat_vel[s].max(h.vel);
                Some(2)
            }
            Some(Inst::Ride) => {
                bar.ride |= bit;
                bar.hat_vel[s] = bar.hat_vel[s].max(h.vel);
                Some(2)
            }
            Some(Inst::Tom) => {
                bar.tom |= bit;
                None
            }
            Some(Inst::Crash) => {
                bar.crash |= bit;
                None
            }
            _ => None,
        };
        if let Some(l) = lane {
            lean[b][l].0 += off;
            lean[b][l].1 += 1;
        }
        fracs[b].push(h.beat.rem_euclid(1.0));
    }
    for (b, bar) in bars.iter_mut().enumerate() {
        bar.density = bar.hits as f32 / bpb as f32;
        bar.vel_mean = if bar.hits > 0 { (vsum[b] / bar.hits as f64) as f32 } else { 0.0 };
        bar.swing = swing_of(&fracs[b]);
        bar.half_time = is_half_time(bar.snare, bar.steps);
        for l in 0..3 {
            bar.lean_ms[l] = if lean[b][l].1 > 0 { (lean[b][l].0 / lean[b][l].1 as f64) as f32 } else { 0.0 };
        }
    }
    (bars, crate::pattern::best_grid(&p.hits))
}

pub fn file_info(entry: &Entry, p: &Pattern) -> FileInfo {
    let (bars, grid) = describe(p);
    let steps = bars.first().map(|b| b.steps as usize).unwrap_or(16);
    let body: Vec<&BarInfo> = {
        let nf: Vec<&BarInfo> = bars.iter().filter(|b| !b.fill && b.hits > 0).collect();
        if nf.is_empty() { bars.iter().collect() } else { nf }
    };
    let n = body.len().max(1) as f32;
    let prob = |f: &dyn Fn(&BarInfo) -> u32| -> Vec<f32> {
        (0..steps).map(|s| body.iter().filter(|b| f(b) & (1 << s.min(31)) != 0).count() as f32 / n).collect()
    };
    let ride_hits = p.count(Inst::Ride);
    let hat_hits = p.count(Inst::Hat);
    let use_ride = ride_hits > hat_hits;
    let kick_p = prob(&|b| b.kick);
    let snare_p = prob(&|b| b.snare);
    let hat_p = prob(&|b| if use_ride { b.ride } else { b.hat });
    let mut sw: Vec<f32> = body.iter().map(|b| b.swing).collect();
    sw.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let snares: Vec<u8> = p.hits.iter().filter(|h| Inst::of(h.key) == Some(Inst::Snare)).map(|h| h.vel).collect();
    let ghosts = snares.iter().filter(|&&v| v < 50).count();
    let mut counts = std::collections::HashMap::new();
    for b in &body {
        *counts.entry((b.kick, b.snare, b.hat | b.ride)).or_insert(0usize) += 1;
    }
    let common = counts.iter().max_by_key(|(k, c)| (**c, std::cmp::Reverse(k.0))).map(|(k, _)| *k);
    let loop_start = body
        .iter()
        .find(|b| Some((b.kick, b.snare, b.hat | b.ride)) == common)
        .map(|b| b.bar)
        .unwrap_or(0);
    let beats = p.beats.max(1.0) as f32;
    FileInfo {
        entry: entry.clone(),
        bpm: p.bpm,
        meter: p.meter,
        beats_per_bar: p.beats_per_bar(),
        grid,
        kick_p,
        snare_p,
        hat_p,
        density: body.iter().map(|b| b.density).sum::<f32>() / n,
        swing: if sw.is_empty() { 0.0 } else { sw[sw.len() / 2] },
        vel_mean: body.iter().map(|b| b.vel_mean).sum::<f32>() / n,
        ghost_share: if snares.is_empty() { 0.0 } else { ghosts as f32 / snares.len() as f32 },
        ride_share: if ride_hits + hat_hits == 0 { 0.0 } else { ride_hits as f32 / (ride_hits + hat_hits) as f32 },
        tom_rate: p.count(Inst::Tom) as f32 / beats,
        half_time_share: body.iter().filter(|b| b.half_time).count() as f32 / n,
        fill_share: bars.iter().filter(|b| b.fill).count() as f32 / bars.len().max(1) as f32,
        loop_start,
        bars,
    }
}

fn stamp(dir: &Path) -> String {
    let meta = std::fs::metadata(dir.join("info.csv")).ok();
    let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("v{INDEX_VERSION}-{len}-{mtime}")
}

impl Index {
    pub fn build(dir: &Path) -> Result<(Index, Vec<String>)> {
        let entries = dataset::read_info(dir)?;
        let mut files = Vec::with_capacity(entries.len());
        let mut skipped = Vec::new();
        for e in &entries {
            match read_gmd(&dir.join(&e.midi)) {
                Ok(p) => files.push(file_info(e, &p)),
                Err(err) => skipped.push(format!("{}: {err}", e.midi)),
            }
        }
        Ok((Index { version: INDEX_VERSION, stamp: stamp(dir), source: dir.to_path_buf(), files }, skipped))
    }

    pub fn cache_path(cache_dir: &Path) -> PathBuf {
        cache_dir.join("groove-index.json")
    }

    /// Loads the cached index, or builds and caches it when the dataset changed.
    pub fn load_or_build(dir: &Path, cache_dir: &Path) -> Result<(Index, LoadReport)> {
        let t = Instant::now();
        let path = Self::cache_path(cache_dir);
        let want = stamp(dir);
        if let Ok(bytes) = std::fs::read(&path) {
            if let Ok(ix) = serde_json::from_slice::<Index>(&bytes) {
                if ix.version == INDEX_VERSION && ix.stamp == want {
                    let report = LoadReport {
                        from_cache: true,
                        seconds: t.elapsed().as_secs_f64(),
                        cache_bytes: bytes.len() as u64,
                        files: ix.files.len(),
                        bars: ix.files.iter().map(|f| f.bars.len()).sum(),
                        skipped: vec![],
                    };
                    return Ok((ix, report));
                }
            }
        }
        let (ix, skipped) = Self::build(dir)?;
        std::fs::create_dir_all(cache_dir)?;
        let bytes = serde_json::to_vec(&ix)?;
        std::fs::write(&path, &bytes).with_context(|| format!("cannot write {}", path.display()))?;
        let report = LoadReport {
            from_cache: false,
            seconds: t.elapsed().as_secs_f64(),
            cache_bytes: bytes.len() as u64,
            files: ix.files.len(),
            bars: ix.files.iter().map(|f| f.bars.len()).sum(),
            skipped,
        };
        Ok((ix, report))
    }

    pub fn find(&self, id: &str) -> Option<&FileInfo> {
        self.files.iter().find(|f| f.entry.id == id)
    }

    /// Reads the full performance behind an index entry.
    pub fn load_pattern(&self, f: &FileInfo) -> Result<Pattern> {
        read_gmd(&self.source.join(&f.entry.midi))
    }
}
