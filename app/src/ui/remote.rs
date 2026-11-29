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
        // A jump asked for together with the whole song waits until the song is there.
        if self.want_whole.is_none() {
            if let Some((bar, at)) = self.seek_after.take() {
                let span = self.span_s();
                let whole = self.view.as_ref().is_some_and(|v| v.whole);
                let t = match (at, bar) {
                    (Some(t), _) if span > 0.0 && t >= span => {
                        if whole { (span - 0.05).max(0.0) } else { t % span }
                    }
                    (Some(t), _) => t,
                    (_, Some(b)) => self.second_of_bar(b),
                    _ => 0.0,
                };
                self.seek_to(t);
            }
        }
        let Some(v) = self.view.as_ref() else { return };
        let pos_s = self.remote.shared.pos.load(Relaxed) as f64 / v.rate.max(1) as f64;
        let (bar, bars) = self.bar_at(pos_s);
        let w = Window {
            t_ms: 0,
            playing: self.playing,
            what: if self.want_whole.unwrap_or(v.whole) { "song".to_string() } else { v.section.clone().unwrap_or_else(|| "practice loop".to_string()) },
            pos_s,
            len_s: self.span_s(),
            bar,
            bars,
            listening: self.listening(),
            seq_done: self.seq_done,
            getting_ready: self.want_whole == Some(true),
        };
        if let Ok(mut p) = self.builder.pulse.lock() {
            *p = w;
        }
    }

    /// Does what an agent asked through its `transport` tool, and says so.
    pub(super) fn transport(&mut self, r: Request) {
        let mut did: Vec<String> = Vec::new();
        let whole_now = self.want_whole.unwrap_or_else(|| self.view.as_ref().is_some_and(|v| v.whole));
        let will_play = r.play.unwrap_or(self.playing);
        match r.what.as_deref() {
            Some("song") if !whole_now => {
                self.play_whole(true);
                if self.want_whole == Some(true) {
                    // Said again, with the agent's name on it, when the song is ready.
                    let from = match (r.bar, r.at_s) {
                        (Some(b), _) if b.floor() > 1.0 => format!(" from bar {}", b.floor() as i64),
                        (_, Some(t)) if t >= 1.0 => format!(" from {}", clock(t)),
                        _ => String::new(),
                    };
                    self.agent_whole = Some(if will_play { format!("Your agent started the whole song{from}.") } else { format!("Your agent switched to the whole song{}.", from.replace(" from ", ", at ")) });
                }
                did.push("asked for the whole song".to_string());
            }
            Some("loop") if whole_now => {
                self.play_whole(false);
                if self.want_whole == Some(false) {
                    self.agent_whole = Some("Your agent went back to the loop.".to_string());
                }
                did.push("went back to the loop".to_string());
            }
            _ => {}
        }
        if r.bar.is_some() || r.at_s.is_some() {
            if self.want_whole.is_some() {
                // The song (or the loop) is still being got ready: the jump waits for it.
                self.seek_after = Some((r.bar, r.at_s));
            } else {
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
