//! A tenor saxophone (and a brighter, higher alto), synthesised on the horn
//! voice in `trumpet.rs`: a reed tone warmer and breathier than the trumpet,
//! with a strong low-mid body, air under the tone and between notes, a hint
//! of growl on loud notes, scoops and delayed vibrato.

use crate::trumpet::{Spec, TRUMPET, render};
use crate::{Instrument, Note};

pub(crate) const TENOR: Spec = Spec {
    name: "sax",
    range: (44, 76), // Ab2..E5
    seed_salt: 0x5A_7E40,
    k_soft: 0.95,
    k_loud: 0.12,
    bright: 1.0,
    body: [(480.0, 0.9, 1.3), (1700.0, 0.7, 0.8)],
    roll_soft: 1200.0,
    roll_loud: 6000.0,
    roll_pow: 2,
    bell_hz: 0.0,
    attack: 0.035,
    release: 0.09,
    bloom: 0.05,
    scoop: 1.0,
    scoop_tau: 0.035,
    fall: 0.4,
    vib_depth: 0.20,
    vib_rate: 5.1,
    vib_delay: 0.30,
    vib_ramp: 0.5,
    breath: 0.030,
    breath_onset: 0.16,
    breath_hz: (1100.0, 5000.0),
    breath_tail: 0.035,
    growl: 0.30,
    slur: 0.016,
    gain: 0.24,
    ..TRUMPET
};

pub(crate) const ALTO: Spec = Spec {
    name: "alto-sax",
    range: (49, 80), // Db3..Ab5
    seed_salt: 0xA1_7040,
    k_soft: 0.70,
    k_loud: 0.13,
    body: [(650.0, 0.9, 1.3), (2300.0, 0.7, 0.8)],
    roll_soft: 1800.0,
    roll_loud: 6800.0,
    growl: 0.2,
    gain: 0.23,
    ..TENOR
};

pub struct Sax {
    spec: Spec,
}

impl Sax {
    pub fn tenor() -> Self {
        Sax { spec: TENOR }
    }
    pub fn alto() -> Self {
        Sax { spec: ALTO }
    }
}

impl Instrument for Sax {
    fn name(&self) -> &str {
        self.spec.name
    }
    fn range(&self) -> (u8, u8) {
        self.spec.range
    }
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
        render(&self.spec, notes, rate, total_s, seed)
    }
}
