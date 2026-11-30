//! What an agent's `transport` tool does in the window: Play, Stop and a jump
//! of the playhead, and the note the window keeps about itself for agents.

use super::St;
use crate::engine::Msg;
use sj::transport::{Request, Window};
use std::sync::atomic::Ordering::Relaxed;

fn clock(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl St {
    /// How long what plays is, in seconds.
    fn span_s(&self) -> f64 {
        self.view.as_ref().map(|v| v.frames as f64 / v.rate.max(1) as f64).unwrap_or(0.0)
    }

    /// What plays, as stretches of equal bars: where each starts, how long it is, how many bars it has.
    fn stretches(&self) -> Vec<(f64, f64, f64)> {
        let Some(v) = self.view.as_ref() else { return vec![] };
        if v.whole {
            if let Some(song) = v.song.as_ref() {
                let parts: Vec<_> = song.sections.iter().filter(|s| s.bars > 0 && s.dur_s > 0.0).map(|s| (s.start_s, s.dur_s, s.bars as f64)).collect();
                if !parts.is_empty() {
                    return parts;
                }
            }
        }
        let span = self.span_s();
        if span <= 0.0 {
            return vec![];
        }
        vec![(0.0, span, (v.beats / 4.0).round().max(1.0))]
    }

    /// The bar a time falls in (1.0 is the start of the first bar), and how many bars there are.
    pub(super) fn bar_at(&self, s: f64) -> (f64, f64) {
        let parts = self.stretches();
        let total: f64 = parts.iter().map(|p| p.2).sum();
        let mut before = 0.0;
        for (i, (start, dur, bars)) in parts.iter().enumerate() {
            if s < start + dur || i + 1 == parts.len() {
                let into = ((s - start) / dur).clamp(0.0, 1.0) * bars;
                return (1.0 + before + into.min(bars - 1e-6), total);
            }
            before += bars;
        }
        (1.0, total)
    }

    /// Where a bar starts, in seconds. A loop wraps round; a song stops at its last bar.
    pub(super) fn second_of_bar(&self, bar: f64) -> f64 {
        let parts = self.stretches();
        let total: f64 = parts.iter().map(|p| p.2).sum();
        if total <= 0.0 {
            return 0.0;
        }
        let whole = self.view.as_ref().is_some_and(|v| v.whole);
        let mut left = (bar - 1.0).max(0.0);
        if left >= total {
            left = if whole { total - 1.0 } else { left % total };
        }
        for (start, dur, bars) in &parts {
            if left < *bars {
                return start + left / bars * dur;
            }
            left -= bars;
        }
        0.0
    }

    fn seek_to(&mut self, s: f64) {
        let Some(v) = self.view.as_ref() else { return };
        let frame = ((s.max(0.0) * v.rate as f64) as usize).min(v.frames.saturating_sub(1));
        let _ = self.remote.send(Msg::Seek(frame));
    }

    /// Writes down, for agents, what the window is doing. Runs every frame.
    pub(super) fn pulse(&mut self) {
        let Some(v) = self.view.as_ref() else { return };
        let pos_s = self.remote.shared.pos.load(Relaxed) as f64 / v.rate.max(1) as f64;
        let (bar, bars) = self.bar_at(pos_s);
        let what = match (v.whole, &v.section) {
            (true, Some(sec)) => sec.clone(),
            (true, None) => "song".to_string(),
            _ => "practice loop".to_string(),
        };
        let w = Window { t_ms: 0, playing: self.playing, what, pos_s, len_s: self.span_s(), bar, bars, listening: self.listening(), seq_done: self.seq_done, getting_ready: false };
        if let Ok(mut p) = self.builder.pulse.lock() {
            *p = w;
        }
    }

    /// Does what an agent asked through its `transport` tool, and says so.
    pub(super) fn transport(&mut self, r: Request) {
        let mut did: Vec<String> = Vec::new();
        let whole = self.view.as_ref().is_some_and(|v| v.whole);
        match r.what.as_deref() {
            // The song plays on through: no part looped.
            Some("song") if whole && self.view.as_ref().is_some_and(|v| v.section.is_some()) => {
                self.select(None);
                did.push("stopped looping, so the song plays on through".to_string());
            }
            // Loop the part the playhead is in.
            Some("loop") if whole => {
                let at = self.remote.shared.pos.load(Relaxed) as f64 / self.view.as_ref().map(|v| v.rate.max(1) as f64).unwrap_or(1.0);
                let sec = self.view.as_ref().and_then(|v| v.song.as_ref()).and_then(|s| s.sections.iter().find(|x| at >= x.start_s && at < x.start_s + x.dur_s)).map(|x| x.id.clone());
                if let Some(sec) = sec {
                    did.push(format!("looped {}", crate::builder::part_title(&sec)));
                    self.select(Some(sec));
                }
            }
            _ => {}
        }
        if r.bar.is_some() || r.at_s.is_some() {
            {
                // Where it really lands: a loop wraps round, a song stops at its end.
                let span = self.span_s();
                let whole = self.view.as_ref().is_some_and(|v| v.whole);
                let t = match (r.at_s, r.bar) {
                    (Some(t), _) if span > 0.0 && t >= span => {
                        if whole { (span - 0.05).max(0.0) } else { t % span }
                    }
                    (Some(t), _) => t,
                    (_, Some(b)) => self.second_of_bar(b),
                    _ => 0.0,
                };
                self.seek_to(t);
                did.push(match r.bar {
                    Some(_) => format!("moved to bar {}", (self.bar_at(t).0 + 0.01).floor() as i64),
                    None => format!("moved to {}", clock(t)),
                });
            }
        }
        if let Some(p) = r.play {
            if p != self.playing {
                self.toggle_play();
            }
            did.push(if p { "pressed Play" } else { "pressed Stop" }.to_string());
        }
        self.seq_done = self.seq_done.max(r.seq);
        if !did.is_empty() {
            let text = match did.len() {
                1 => did[0].clone(),
                n => format!("{} and {}", did[..n - 1].join(", "), did[n - 1]),
            };
            self.say(format!("Your agent {text}."), false);
        }
        self.pulse();
    }
}
