//! Retakes in the data model: one phrase slot holds several passes; one is marked best, the
//! earlier ones are kept (never deleted by a retake).

use crate::bestpass::PassRank;
use crate::tighten::TightenPlan;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pass {
    pub id: u32,
    /// Where it lies on the tape (sample indices) and on the song timeline.
    pub tape_start: u64,
    pub tape_end: u64,
    pub transport_start: Option<i64>,
    pub loudness_db: f32,
    /// Ranking result, when passes were compared.
    pub rank: Option<PassRank>,
    /// The tighten edit (markers); the as-played audio stays in `audio`.
    pub tighten: Option<TightenPlan>,
    /// As-played audio (shared, never modified). Not serialised: the project stores it as a file.
    #[serde(skip)]
    pub audio: Arc<Vec<f32>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhraseTakes {
    pub name: String,
    pub sr: u32,
    pub passes: Vec<Pass>,
    /// Id of the pass in use.
    pub best: Option<u32>,
    /// True when the player picked `best` by hand (ranking then no longer overrides it).
    pub best_by_user: bool,
    next_id: u32,
}

impl PhraseTakes {
    pub fn new(name: &str, sr: u32) -> Self {
        PhraseTakes { name: name.into(), sr, ..Default::default() }
    }

    /// Adds a pass (a retake adds, it never replaces). Returns its id. The first pass becomes best.
    pub fn add_pass(&mut self, tape_start: u64, audio: Vec<f32>, transport_start: Option<i64>) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let rms = (audio.iter().map(|v| v * v).sum::<f32>() / audio.len().max(1) as f32).sqrt();
        self.passes.push(Pass {
            id,
            tape_start,
            tape_end: tape_start + audio.len() as u64,
            transport_start,
            loudness_db: 20.0 * (rms + 1e-9).log10(),
            rank: None,
            tighten: None,
            audio: Arc::new(audio),
        });
        if self.best.is_none() {
            self.best = Some(id);
        }
        id
    }

    pub fn get(&self, id: u32) -> Option<&Pass> {
        self.passes.iter().find(|p| p.id == id)
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Pass> {
        self.passes.iter_mut().find(|p| p.id == id)
    }
    pub fn best_pass(&self) -> Option<&Pass> {
        self.best.and_then(|id| self.get(id))
    }

    /// The player chooses a pass.
    pub fn choose(&mut self, id: u32) -> bool {
        if self.get(id).is_some() {
            self.best = Some(id);
            self.best_by_user = true;
            true
        } else {
            false
        }
    }

    /// Ranks all passes (see [`crate::bestpass::rank`]) and, unless the player chose by hand, marks
    /// the top one best. Returns the ranking (best first).
    pub fn rank(&mut self, bpm: f64, w: &crate::bestpass::RankWeights) -> Vec<PassRank> {
        let audios: Vec<Arc<Vec<f32>>> = self.passes.iter().map(|p| p.audio.clone()).collect();
        let refs: Vec<&[f32]> = audios.iter().map(|a| a.as_slice()).collect();
        let r = crate::bestpass::rank(&refs, self.sr, bpm, w);
        for pr in &r {
            self.passes[pr.index].rank = Some(pr.clone());
        }
        if !self.best_by_user {
            if let Some(top) = r.first() {
                self.best = Some(self.passes[top.index].id);
            }
        }
        r
    }
}
