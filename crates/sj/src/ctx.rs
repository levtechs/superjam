//! What a tool call works with: the session, the loops and the compiled blocks.

use crate::session::{Session, State};
use anyhow::{Context, Result};
use kit::Stem;
use pedal::block::BlockDef;
use pedal::chain::ChainSlot;
use render::mix::{Setup, render};
use render::sources::{LoopSpec, Loops, SOURCES, data_dir};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

pub struct Ctx {
    pub session: Session,
    loops: Option<(String, Arc<Loops>)>,
    defs: HashMap<(String, u32), BlockDef>,
}

fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

pub fn loop_spec(st: &State) -> LoopSpec {
    let mut spec = LoopSpec::standard();
    if let Some(g) = &st.loop_cfg.groove {
        spec.groove = PathBuf::from(g);
    }
    spec.start_bar = st.loop_cfg.start_bar;
    spec.bars = st.loop_cfg.bars.clamp(1, 16);
    spec.guitar_wav = st.loop_cfg.guitar_wav.as_ref().map(PathBuf::from);
    spec.bpm = st.loop_cfg.bpm;
    spec
}

/// Builds the loops, or reads them from the cache when the same loops were built before.
pub fn load_loops(spec: &LoopSpec) -> Result<Arc<Loops>> {
    let stamp = spec.guitar_wav.as_ref().and_then(|p| std::fs::metadata(p).ok()).and_then(|m| m.modified().ok()).map(|t| format!("{t:?}")).unwrap_or_default();
    let key = fnv(&format!("v5|{:?}|{}|{}", spec, stamp, render::RATE));
    let dir = data_dir().join("cache");
    let path = dir.join(format!("loops-{key}.bin"));
    if let Ok(mut f) = std::fs::File::open(&path) {
        let mut all = Vec::new();
        f.read_to_end(&mut all)?;
        if let Some(nl) = all.iter().position(|b| *b == b'\n') {
            if let Ok(head) = serde_json::from_slice::<serde_json::Value>(&all[..nl]) {
                let frames = head["frames"].as_u64().unwrap_or(0) as usize;
                let body = &all[nl + 1..];
                if frames > 0 && body.len() == frames * 4 * 2 * SOURCES.len() {
                    let mut tracks = Vec::new();
                    let mut at = 0;
                    let mut take = |n: usize| -> Vec<f32> {
                        let v = body[at..at + n * 4].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
                        at += n * 4;
                        v
                    };
                    for _ in 0..SOURCES.len() {
                        let l = take(frames);
                        let r = take(frames);
                        tracks.push(Stem { l, r });
                    }
                    return Ok(Arc::new(Loops {
                        rate: render::RATE,
                        frames,
                        bpm: head["bpm"].as_f64().unwrap_or(120.0),
                        beats: head["beats"].as_f64().unwrap_or(16.0),
                        tracks,
                        about: head["about"].as_str().unwrap_or("").to_string(),
                    }));
                }
            }
        }
    }
    let loops = render::sources::build(spec, render::RATE)?;
    std::fs::create_dir_all(&dir).ok();
    let tmp = dir.join(format!("loops-{key}.tmp{}", std::process::id()));
    if let Ok(mut f) = std::fs::File::create(&tmp) {
        let head = serde_json::json!({"frames": loops.frames, "bpm": loops.bpm, "beats": loops.beats, "about": loops.about});
        let mut buf: Vec<u8> = format!("{head}\n").into_bytes();
        for t in &loops.tracks {
            for ch in [&t.l, &t.r] {
                for v in ch.iter() {
                    buf.extend_from_slice(&v.to_le_bytes());
                }
            }
        }
        if f.write_all(&buf).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
    Ok(Arc::new(loops))
}

impl Ctx {
    pub fn new(session: Session) -> Self {
        // Song parts may name the project's own instruments ("custom:<id>").
        inst::set_project(Some(session.dir.clone()));
        Self { session, loops: None, defs: HashMap::new() }
    }

    pub fn loops(&mut self, st: &State) -> Result<Arc<Loops>> {
        let song = match &st.loop_cfg.section {
            Some(_) => Some(song::store::load(&self.session.dir)?.context("the loop is a song section but the session has no song")?),
            None => None,
        };
        let key = format!("{:?} {:?} {}", st.loop_cfg, song.as_ref().map(|s| s.rev), song.as_ref().map(song::track_render::inputs_stamp).unwrap_or(0));
        if let Some((k, l)) = &self.loops {
            if *k == key {
                return Ok(l.clone());
            }
        }
        let l = match (&song, &st.loop_cfg.section) {
            (Some(s), Some(id)) => {
                // The song's tracks run their blocks: the project's own, or a recipe built once.
                let dir = self.session.dir.clone();
                let resolve = move |b: &str| crate::song_tools::track_block(&dir, b);
                Arc::new(song::render::section_loops_with(s, id, Some(&resolve))?)
            }
            _ => load_loops(&loop_spec(st))?,
        };
        self.loops = Some((key, l.clone()));
        Ok(l)
    }

    /// A compiled block, loaded from its version folder once.
    pub fn def(&mut self, id: &str, version: u32) -> Result<BlockDef> {
        let key = (id.to_string(), version);
        if let Some(d) = self.defs.get(&key) {
            return Ok(d.clone());
        }
        let d = BlockDef::load_dir(&self.session.block_dir(id, version)).with_context(|| format!("block '{id}' version {version} cannot be loaded"))?;
        self.defs.insert(key, d.clone());
        Ok(d)
    }

    pub fn put_def(&mut self, id: &str, version: u32, def: BlockDef) {
        self.defs.insert((id.to_string(), version), def);
    }

    /// The mixer setup that the state describes.
    pub fn setup(&mut self, st: &State) -> Result<Setup> {
        let mut s = Setup { gains_db: st.gains_db.clone(), mute: st.mute.clone(), solo: st.solo.clone(), pans: st.pans.clone(), ..Default::default() };
        for (t, slots) in &st.chains {
            let mut v = Vec::new();
            for sl in slots {
                v.push(ChainSlot { def: self.def(&sl.block, sl.version)?, slider: sl.slider, options: sl.options.clone() });
            }
            s.chains.insert(t.clone(), v);
        }
        Ok(s)
    }

    /// One pass of a target with no blocks anywhere, at the current levels.
    pub fn dry(&mut self, st: &State, target: &str) -> Result<Stem> {
        let loops = self.loops(st)?;
        let setup = Setup { gains_db: st.gains_db.clone(), ..Default::default() };
        Ok(render(&loops, &setup, Some(target), 1, false)?.audio)
    }
}
