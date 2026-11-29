//! Blocks in a row, and the last-resort limiter at the output.

use crate::block::{BlockDef, BlockRt};
use anyhow::Result;
use std::collections::BTreeMap;

/// One place in a chain: which block, and how it is set.
#[derive(Clone)]
pub struct ChainSlot {
    pub def: BlockDef,
    pub slider: f32,
    pub options: BTreeMap<String, f32>,
}

#[derive(Default)]
pub struct Chain {
    pub blocks: Vec<BlockRt>,
}

impl Chain {
    /// Builds the running chain. `mono_signal` describes the sound entering it.
    pub fn build(slots: &[ChainSlot], rate: u32, mono_signal: bool) -> Result<Self> {
        let mut mono = mono_signal;
        let mut blocks = Vec::new();
        for s in slots {
            let mut b = BlockRt::new(&s.def, rate, mono)?;
            if b.is_stereo_program() {
                mono = false;
            }
            for (k, v) in &s.options {
                b.set_option(k, *v);
            }
            b.set_slider(s.slider);
            b.snap();
            blocks.push(b);
        }
        Ok(Self { blocks })
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        for b in &mut self.blocks {
            b.process(l, r);
        }
    }

    pub fn find(&mut self, id: &str) -> Option<&mut BlockRt> {
        self.blocks.iter_mut().find(|b| b.id == id)
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }
}

/// Transparent below about -1 dBFS; above that it bends the peak over instead
/// of letting it clip. It also counts how often it had to act.
#[derive(Default)]
pub struct Limiter {
    pub hits: u64,
}

impl Limiter {
    const KNEE: f32 = 0.89;

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        for x in l.iter_mut().chain(r.iter_mut()) {
            if !x.is_finite() {
                *x = 0.0;
                self.hits += 1;
                continue;
            }
            let a = x.abs();
            if a > Self::KNEE {
                let over = (a - Self::KNEE) / (1.0 - Self::KNEE);
                *x = x.signum() * (Self::KNEE + (1.0 - Self::KNEE) * over.tanh());
                self.hits += 1;
            }
        }
    }
}
