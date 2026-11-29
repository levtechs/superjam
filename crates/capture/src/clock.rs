//! Offline clock: drives a [`TapeWriter`] from a buffer in audio-callback-sized blocks, with a
//! running transport, exactly as the audio thread would (used by tests and the scenario run).

use crate::tape::TapeWriter;

pub struct OfflineClock {
    pub sr: u32,
    pub block: usize,
    /// Transport position (song samples) of the next block.
    pub transport: i64,
    pub playing: bool,
}

impl OfflineClock {
    pub fn new(sr: u32, block: usize, transport_start: i64) -> Self {
        OfflineClock { sr, block, transport: transport_start, playing: true }
    }

    /// Feeds `x` through `w` block by block. Returns the number of blocks written.
    pub fn feed(&mut self, w: &mut TapeWriter, x: &[f32]) -> usize {
        let mut n = 0;
        for chunk in x.chunks(self.block) {
            w.write(chunk, self.transport, self.playing);
            if self.playing {
                self.transport += chunk.len() as i64;
            }
            n += 1;
        }
        n
    }
}
