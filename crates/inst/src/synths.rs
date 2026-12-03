//! Built-in synths for club music, written in Faust and shipped compiled (`crates/inst/synths/<name>.dsp`
//! with its `.wasm` and `.json` next to it; `cargo test -p inst --test synths` says when they are stale and
//! `SJ_REBUILD_SYNTHS=1` rebuilds them). They play like a project's own Faust instruments (`custom:<id>`) and
//! have named controls a curve can move (`sound:cutoff`, `sound:rate`, ...). The basses are mono: a note that
//! starts before the last one ends glides to it.

use crate::faust::Custom;
use anyhow::Result;
use pedal::host::DspModule;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// One built-in synth.
pub struct Synth {
    pub name: &'static str,
    pub about: &'static str,
    /// Lowest and highest key it plays.
    pub range: (u8, u8),
    /// One voice with glide.
    pub mono: bool,
    pub dsp: &'static str,
    pub wasm: &'static [u8],
    pub json: &'static str,
}

macro_rules! synth {
    ($name:literal, $range:expr, $mono:expr, $about:literal) => {
        Synth {
            name: $name,
            about: $about,
            range: $range,
            mono: $mono,
            dsp: include_str!(concat!("../synths/", $name, ".dsp")),
            wasm: include_bytes!(concat!("../synths/", $name, ".wasm")),
            json: include_str!(concat!("../synths/", $name, ".json")),
        }
    };
}

pub const SYNTHS: [Synth; 11] = [
    synth!("supersaw", (36, 96), false, "a wide supersaw for big chords and leads: seven detuned saws spread left and right; controls cutoff, detune, resonance"),
    synth!("reese", (24, 60), true, "a dark drifting bass of detuned saws, driven, over a clean sine; mono with glide; controls cutoff, detune, drive, glide"),
    synth!("wobble", (24, 60), true, "a wobble bass: a resonant filter that opens and closes with an LFO, over a clean sine; mono with glide; controls rate (wobbles a second), cutoff, low, resonance, glide"),
    synth!("808", (21, 60), true, "the long booming 808 bass of hip-hop and trap: a sine that drops in pitch at the hit, driven, fading over a long decay; mono with glide (slides between overlapping notes); controls decay, punch, drive, cutoff, glide"),
    synth!("sub", (21, 60), true, "a sine sub bass with a little warmth; mono with glide; controls cutoff, drive, glide"),
    synth!("pluck", (36, 96), false, "a short bright synth pluck for chords and arpeggios; controls cutoff, decay, detune"),
    synth!("pad", (36, 96), false, "a slow wide pad that breathes; controls cutoff, rate (how fast it breathes), detune, attack, release"),
    synth!("brass-stab", (36, 84), false, "a punchy synth brass for stabs and riffs, scooping into each note; controls cutoff, detune"),
    synth!("fm-piano", (28, 103), false, "a glassy FM electric piano with a metal tine; controls cutoff, bright, rate (auto-pan, 0 is still)"),
    synth!("growl", (24, 60), true, "a growling FM bass that talks from 'oh' to 'ah', over a clean sine; mono with glide; controls rate, cutoff, index, glide"),
    synth!("noise", (24, 108), true, "filtered noise for risers, sweeps, whooshes and air (one voice: every voice would play the same noise); the note places a resonant band in it (so the key and a pitch curve move it); controls cutoff, highpass, resonance, band (how much of the note's band), width, attack, release"),
];

/// The built-in synth of that name.
pub fn find(name: &str) -> Option<&'static Synth> {
    let n = name.trim().to_lowercase();
    SYNTHS.iter().find(|s| s.name == n)
}

fn modules() -> &'static Mutex<HashMap<&'static str, Arc<DspModule>>> {
    static M: OnceLock<Mutex<HashMap<&'static str, Arc<DspModule>>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

impl Synth {
    /// Ready to render (the compiled program is loaded once per run).
    pub fn instrument(&self) -> Result<Custom> {
        let module = {
            let mut m = modules().lock().unwrap_or_else(|e| e.into_inner());
            match m.get(self.name) {
                Some(x) => x.clone(),
                None => {
                    let x = DspModule::load(self.wasm, self.json)?;
                    m.insert(self.name, x.clone());
                    x
                }
            }
        };
        let mut c = Custom::new(module, self.name, self.range)?;
        c.mono = self.mono;
        Ok(c)
    }
}

/// The built-in synth of that name, loaded; None when there is none.
pub fn load(name: &str) -> Option<Result<Custom>> {
    find(name).map(|s| s.instrument())
}
