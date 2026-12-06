//! Splitting recorded playing (a section's take, or a free track's audio or note clip) in two at one place, so the
//! pieces can be moved, trimmed or deleted on their own. The sound does not change: the right piece starts in the
//! recording exactly where the left one stops, with the tempo stretch, speed ramp, reversal, gain points and fades
//! carried over. One song version (one Undo); made by an agent it is a draft like every song change.

use crate::ctx::Ctx;
use crate::tools::{Out, ToolDef};
use anyhow::{Result, anyhow, bail, ensure};
use serde_json::{Value, json};
use song::model::{Section, Take};
use song::store;
use song::tracks::{AudioClip, Clip, NoteClip};
use std::path::Path;

pub const NAMES: [&str; 1] = ["split"];

pub fn has(name: &str) -> bool {
    NAMES.contains(&name)
}

pub fn defs() -> Vec<ToolDef> {
    vec![ToolDef {
        name: "split",
        description: "Splits recorded playing in two at one place, without changing how it sounds: a section's take ({section, take}) \
            or a free track's clip ({track, section, clip}; audio, or notes: notes before the cut go left, the rest right, a note \
            crossing the cut stays whole on the left). at: where, as a bar position like \"5.3\" (bar 5, beat 3) or a number of \
            bars from the section's start (4.5). The left piece keeps its id; the answer names the right one. A looped piece \
            cut in its last turn is split as is; cut less than a bar from the start of a turn, the cut moves there; otherwise \
            the right piece plays the rest of that turn and a third piece (`rest` in the answer) goes on looping from the next \
            turn. One song version, one Undo.",
        schema: json!({"type": "object", "properties": {
            "section": {"type": "string"},
            "take": {"type": "string", "description": "A take's id in the section."},
            "track": {"type": "string", "description": "A free track's name or id (with clip)."},
            "clip": {"type": "string", "description": "The clip's id in that track's section."},
            "at": {"description": "\"5.3\" (bar.beat, from 1) or bars from the section's start as a number."},
            "as": {"type": "string", "description": "Your short name, when several agents share the project."}
        }, "required": ["section", "at"]}),
    }]
}

pub fn call_by(ctx: &mut Ctx, name: &str, a: &Value, who: &str) -> Result<Out> {
    ensure!(name == "split", "no tool {name}");
    let dir = ctx.session.dir.clone();
    let before = store::load(&dir)?.map(|s| s.rev).ok_or_else(|| anyhow!("there is no song yet"))?;
    let mut out = split(&dir, a, who)?;
    let after = store::load(&dir).ok().flatten().map(|s| s.rev).unwrap_or(before);
    if after != before {
        song::draft::after_change(&dir, before, after, who)?;
        if let Some((d, _)) = song::draft::pending(&dir)? {
            out.text.push_str(&format!("\n{}", song::draft::line(&d)));
        }
    }
    Ok(out)
}

/// Bars from the section's start: a number as is, "5.3" as bar 5 beat 3 ("5.3.2" adds sixteenths).
pub fn at_bars(v: &Value, sec: &Section) -> Result<f64> {
    if let Some(x) = v.as_f64() {
        return Ok(x);
    }
    let s = v.as_str().ok_or_else(|| anyhow!("at: give \"5.3\" (bar.beat) or a number of bars"))?.trim();
    let parts: Vec<f64> = s.split('.').map(|p| p.trim().parse::<f64>()).collect::<std::result::Result<_, _>>().map_err(|_| anyhow!("at: \"{s}\" is not a bar position like \"5.3\""))?;
    let beat_bars = sec.beat_ticks() as f64 / sec.bar_ticks() as f64;
    Ok(match parts.as_slice() {
        [b] => b - 1.0,
        [b, k] => (b - 1.0) + (k - 1.0) * beat_bars,
        [b, k, x] => (b - 1.0) + (k - 1.0) * beat_bars + (x - 1.0) * beat_bars / 4.0,
        _ => bail!("at: \"{s}\" is not a bar position like \"5.3\""),
    })
}

/// "bar 5" or "bar 5, beat 3" for a place in bars from the section's start.
fn place_words(bars: f64, sec: &Section) -> String {
    let beat_bars = sec.beat_ticks() as f64 / sec.bar_ticks() as f64;
    let bar = bars.floor();
    let beat = ((bars - bar) / beat_bars * 100.0).round() / 100.0;
    if beat.abs() < 1e-6 { format!("bar {}", bar as i64 + 1) } else { format!("bar {}, beat {}", bar as i64 + 1, beat + 1.0) }
}

fn fresh_id(id: &str, taken: &[String]) -> String {
    (2..).map(|n| format!("{id}-{n}")).find(|x| !taken.iter().any(|t| t == x)).unwrap_or_else(|| format!("{id}-x"))
}

fn by(who: &str) -> String {
    if who == "human" { "the human".into() } else { who.to_string() }
}

fn split(dir: &Path, a: &Value, who: &str) -> Result<Out> {
    let sid = a.get("section").and_then(Value::as_str).ok_or_else(|| anyhow!("give section"))?.to_string();
    let mut song = store::load(dir)?.ok_or_else(|| anyhow!("there is no song yet"))?;
    let sec = song.section(&sid).ok_or_else(|| anyhow!("no section '{sid}'"))?.clone();
    let cut = at_bars(a.get("at").ok_or_else(|| anyhow!("give at: where to split, like \"5.3\""))?, &sec)?;
    let s = sec.clone();
    let (left, right, (snapped, more), what) = if let Some(tid) = a.get("take").and_then(Value::as_str) {
        let sm = song.sections.iter_mut().find(|x| x.id == sid).ok_or_else(|| anyhow!("no section '{sid}'"))?;
        let i = sm.takes.iter().position(|t| t.id == tid).ok_or_else(|| anyhow!("no take '{tid}' in '{sid}' (takes: {})", sm.takes.iter().map(|t| t.id.as_str()).collect::<Vec<_>>().join(", ")))?;
        let file_len = song::takes::check(&sm.takes[i], Some(dir))?;
        let (l, mut r, third, snapped) = split_take(&sm.takes[i], &s, file_len, cut)?;
        let mut taken: Vec<String> = sm.takes.iter().map(|t| t.id.clone()).collect();
        r.id = fresh_id(&l.id, &taken);
        taken.push(r.id.clone());
        let ids = (l.id.clone(), r.id.clone());
        sm.takes[i] = l;
        sm.takes.insert(i + 1, r);
        let more = third.map(|mut t3| {
            t3.id = fresh_id(&ids.0, &taken);
            let id = t3.id.clone();
            sm.takes.insert(i + 2, t3);
            id
        });
        (ids.0, ids.1, (snapped, more), format!("take {tid} in {sid}"))
    } else {
        let tname = a.get("track").and_then(Value::as_str).ok_or_else(|| anyhow!("give take (a section's take) or track and clip"))?;
        let cid = a.get("clip").and_then(Value::as_str).ok_or_else(|| anyhow!("give clip: the clip's id"))?;
        let tr = song.tracks.iter_mut().find(|t| t.id == tname || t.name == tname).ok_or_else(|| anyhow!("no track '{tname}'"))?;
        let clips = tr.parts.get_mut(&sid).ok_or_else(|| anyhow!("track '{tname}' plays nothing in '{sid}'"))?;
        let i = clips.iter().position(|c| c.id() == cid).ok_or_else(|| anyhow!("no clip '{cid}' in track '{tname}', section '{sid}'"))?;
        let cut_tick = (cut * s.bar_ticks() as f64).round() as i64;
        let taken: Vec<String> = clips.iter().map(|c| c.id().to_string()).collect();
        let mut taken: Vec<String> = clips.iter().map(|c| c.id().to_string()).collect();
        let (l, r, third, snapped) = match &clips[i] {
            Clip::Audio(c) => {
                let path = song::takes::resolve(Some(dir), &c.file);
                let info = kit::sound_file::info(&path)?;
                let file_len = info.frames as f64 / info.rate.max(1) as f64;
                let (l, mut r, third, sn) = split_audio(c, &s, file_len, cut_tick)?;
                r.id = fresh_id(&l.id, &taken);
                taken.push(r.id.clone());
                let third = third.map(|mut x| {
                    x.id = fresh_id(&l.id, &taken);
                    Clip::Audio(x)
                });
                (Clip::Audio(l), Clip::Audio(r), third, sn)
            }
            Clip::Notes(c) => {
                let (l, mut r) = split_notes(c, cut_tick)?;
                r.id = fresh_id(&l.id, &taken);
                (Clip::Notes(l), Clip::Notes(r), None, None)
            }
        };
        let ids = (l.id().to_string(), r.id().to_string());
        let more = third.as_ref().map(|x| x.id().to_string());
        clips[i] = l;
        clips.insert(i + 1, r);
        if let Some(x) = third {
            clips.insert(i + 2, x);
        }
        (ids.0, ids.1, (snapped, more), format!("clip {cid} of track {tname} in {sid}"))
    };
    let at = snapped.unwrap_or(cut);
    let note = format!("{} split {what} at {}", by(who), place_words(at, &sec));
    let saved = store::save(dir, song, &note)?;
    let mut text = format!("Split {what} at {}: {left} (before) and {right} (after).", place_words(at, &sec));
    if snapped.is_some() {
        text.push_str(" It loops, so the cut moved to the nearest start of a turn of the loop (less than a bar away), to keep the sound the same.");
    }
    if let Some(m) = &more {
        text.push_str(&format!(" It loops: {right} plays the rest of that turn and {m} goes on looping from the next turn."));
    }
    text.push_str(&format!(" Song version {} (undo_song brings it back).", saved.rev));
    Ok(Out { text, data: Some(json!({"left": left, "right": right, "rest": more, "at_bars": at, "snapped": snapped.is_some()})), ..Default::default() })
}

const MIN_S: f64 = 0.01;

/// Splits a take `cut` bars from its section's start. Returns the left piece (same id), the right piece (the caller
/// gives it an id), for a loop cut before its last turn a third piece that goes on looping from the next turn, and
/// when the cut moved to a turn's start (it was less than a bar away), where it went (bars from the section start).
pub fn split_take(t: &Take, sec: &Section, file_len: f64, cut: f64) -> Result<(Take, Take, Option<Take>, Option<f64>)> {
    let bar_s = sec.bar_ticks() as f64 * sec.tick_s();
    let k = song::takes::stretch_of(t, sec);
    let avail = (file_len - t.src_start_s) * k;
    let start = t.at_bar * bar_s;
    let loop_s = t.looped.then(|| match t.loop_bars {
        Some(b) if b > 0.0 => b * bar_s,
        _ => (avail / bar_s).round().max(1.0) * bar_s,
    });
    let dur = match (t.len_bars, loop_s) {
        (Some(l), _) => l * bar_s,
        (None, Some(_)) => (sec.seconds() - start).max(0.0),
        (None, None) => avail,
    };
    let mut d = cut * bar_s - start;
    ensure!(d > MIN_S && d < dur - MIN_S, "the cut ({}) is not inside that take: it plays from {} for {:.2} bars", place_words(cut, sec), place_words(t.at_bar, sec), dur / bar_s);
    let (mut l, mut r) = (t.clone(), t.clone());
    let mut snapped = None;
    let mut third = None;
    match loop_s {
        Some(ls) if dur > ((d / ls).floor() + 1.0) * ls + 1e-6 && turn_near(d, ls, dur, bar_s).is_some() => {
            // Not in the last turn, and a turn starts less than a bar away: the cut goes there, so the right
            // piece is still a loop.
            d = turn_near(d, ls, dur, bar_s).unwrap_or(d);
            snapped = Some((start + d) / bar_s);
            r.loop_bars = Some(ls / bar_s);
        }
        Some(ls) if dur > ((d / ls).floor() + 1.0) * ls + 1e-6 => {
            // Not in the last turn: the right piece plays the rest of this turn once, a third goes on looping.
            let next = ((d / ls).floor() + 1.0) * ls;
            let phase = d - (d / ls).floor() * ls;
            r.looped = false;
            r.loop_bars = None;
            r.src_start_s = t.src_start_s + phase / k;
            r.len_bars = Some((next - d) / bar_s);
            let mut x = t.clone();
            x.at_bar = (start + next) / bar_s;
            x.loop_bars = Some(ls / bar_s);
            x.len_bars = t.len_bars.map(|b| b - next / bar_s);
            third = Some(x);
        }
        Some(ls) => {
            // In the last (or only) turn: the right piece plays the rest of the turn once.
            let phase = d - (d / ls).floor() * ls;
            r.looped = false;
            r.loop_bars = None;
            r.src_start_s = t.src_start_s + phase / k;
            r.len_bars = Some((dur - d) / bar_s);
        }
        None => {
            r.src_start_s = t.src_start_s + d / k;
        }
    }
    l.len_bars = Some(d / bar_s);
    r.at_bar = (start + d) / bar_s;
    if r.looped || loop_s.is_none() {
        r.len_bars = t.len_bars.map(|x| x - d / bar_s);
    }
    Ok((l, r, third, snapped))
}

/// Splits an audio clip at `cut` ticks from its section's start (see `split_take` for what it returns).
pub fn split_audio(c: &AudioClip, sec: &Section, file_len: f64, cut: i64) -> Result<(AudioClip, AudioClip, Option<AudioClip>, Option<f64>)> {
    let ts = sec.tick_s();
    let bar_s = sec.bar_ticks() as f64 * ts;
    let k = c.played_bpm.filter(|b| *b > 0.0).map(|b| b / sec.tempo).unwrap_or(1.0);
    let src = c.src_start_s.max(0.0).min(file_len);
    let cut_len = c.len_s.map(|l| l.max(0.0)).unwrap_or(f64::MAX).min(file_len - src);
    let cut_s = cut_len * k;
    let looping = c.loop_bars.is_some_and(|x| x > 0.0);
    let total = if looping { c.loop_bars.unwrap_or(0.0) * bar_s } else { cut_s };
    let speed = c.speed.map(|s| (s[0].max(0.0) as f64, s[1].max(0.0) as f64));
    ensure!(!(looping && speed.is_some()), "a looped clip whose speed changes cannot be split; take off its speed or its loop first");
    // How far into the (stretched, maybe reversed) cut the clip is `u` seconds after it starts, and its speed then.
    let pos = |u: f64| match speed {
        Some((v0, v1)) => v0 * u + (v1 - v0) * u * u / (2.0 * total.max(1e-9)),
        None => u,
    };
    let vel = |u: f64| match speed {
        Some((v0, v1)) => v0 + (v1 - v0) * u / total.max(1e-9),
        None => 1.0,
    };
    let dur = if looping {
        total
    } else {
        // It stops when the cut runs out, or at `total` at the latest.
        let (mut lo, mut hi) = (0.0, total);
        if pos(total) >= cut_s {
            for _ in 0..60 {
                let m = (lo + hi) / 2.0;
                if pos(m) >= cut_s { hi = m } else { lo = m }
            }
        }
        hi
    };
    let mut d = (cut - c.at) as f64 * ts;
    ensure!(d > MIN_S && d < dur - MIN_S, "the cut is not inside that clip");
    let (mut l, mut r) = (c.clone(), c.clone());
    let mut snapped = None;
    let mut third: Option<AudioClip> = None;
    let mut r_end = dur;
    // A stretch of the source, given in positions along the played cut (song seconds), as src_start_s and len_s.
    let source = |a: f64, b: f64| -> (f64, f64) {
        let (oa, ob) = (a / k, b / k);
        if c.reverse { (src + cut_len - ob, ob - oa) } else { (src + oa, ob - oa) }
    };
    if looping {
        let more_turns = dur > ((d / cut_s).floor() + 1.0) * cut_s + 1e-6;
        if more_turns && turn_near(d, cut_s, dur, bar_s).is_some() {
            d = turn_near(d, cut_s, dur, bar_s).unwrap_or(d);
            snapped = Some((c.at as f64 * ts + d) / bar_s);
            r.loop_bars = Some((dur - d) / bar_s);
        } else if more_turns {
            let next = ((d / cut_s).floor() + 1.0) * cut_s;
            let phase = d - (d / cut_s).floor() * cut_s;
            let (s0, len) = source(phase, cut_s);
            r.loop_bars = None;
            r.src_start_s = s0;
            r.len_s = Some(len);
            r.fade_out_s = None;
            r_end = next;
            let mut x = c.clone();
            x.at = c.at + (next / ts).round() as i64;
            x.loop_bars = Some((dur - next) / bar_s);
            x.fade_in_s = None;
            x.gain_points = slice_gain(&c.gain_points, next / ts, f64::MAX);
            third = Some(x);
        } else {
            let phase = d - (d / cut_s).floor() * cut_s;
            let (s0, len) = source(phase, (phase + dur - d).min(cut_s));
            r.loop_bars = None;
            r.src_start_s = s0;
            r.len_s = Some(len);
        }
        l.loop_bars = Some(d / bar_s);
    } else {
        let p = pos(d).min(cut_s);
        let (ls, ll) = source(0.0, p);
        let (rs, rl) = source(p, cut_s);
        (l.src_start_s, l.len_s, r.src_start_s, r.len_s) = (ls, Some(ll), rs, Some(rl));
        if let Some((v0, _)) = speed {
            // A ramp is spread over the clip's own length, so each piece keeps its stretch of the ramp, and holds its
            // length with loop_bars (one turn, never repeated) because a slow piece would otherwise stop early.
            l.speed = Some([v0 as f32, vel(d) as f32]);
            r.speed = Some([vel(d) as f32, vel(dur) as f32]);
            l.loop_bars = Some(d / bar_s);
            r.loop_bars = Some((dur - d) / bar_s);
        }
    }
    let d_ticks = (d / ts).round() as i64;
    r.at = c.at + d_ticks;
    l.fade_out_s = None;
    r.fade_in_s = None;
    l.gain_points = slice_gain(&c.gain_points, 0.0, d_ticks as f64);
    r.gain_points = slice_gain(&c.gain_points, d_ticks as f64, if third.is_some() { r_end / ts } else { f64::MAX });
    Ok((l, r, third, snapped))
}

/// The start of a turn of a loop (turns of `turn` seconds, `dur` long in all) less than a bar from `d`, if there is
/// one past the first turn and before the end.
fn turn_near(d: f64, turn: f64, dur: f64, bar_s: f64) -> Option<f64> {
    let m = (d / turn).round().clamp(1.0, ((dur / turn).ceil() - 1.0).max(1.0));
    let at = m * turn;
    ((at - d).abs() < bar_s - 1e-9 && at > MIN_S && at < dur - MIN_S).then_some(at)
}

/// Gain points (ticks from the clip's start) for the stretch `a..b` of a clip, from its own start: the value at
/// each edge is kept with a point there, so the level does not jump.
fn slice_gain(gp: &[[f64; 2]], a: f64, b: f64) -> Vec<[f64; 2]> {
    if gp.is_empty() {
        return vec![];
    }
    let mut out = vec![[0.0, gain_at(gp, a)]];
    out.extend(gp.iter().filter(|q| q[0] > a && q[0] < b).map(|q| [q[0] - a, q[1]]));
    if b < f64::MAX {
        out.push([b - a, gain_at(gp, b)]);
    }
    out
}

fn gain_at(gp: &[[f64; 2]], x: f64) -> f64 {
    match gp.iter().position(|q| x < q[0]) {
        None => gp.last().map(|q| q[1]).unwrap_or(0.0),
        Some(0) => gp[0][1],
        Some(i) => {
            let (a, b) = (gp[i - 1], gp[i]);
            a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]).max(1e-9)
        }
    }
}

/// Splits a note clip at `cut` ticks from its section's start: notes starting before it stay left (whole, even when
/// they ring past the cut), the rest go right.
pub fn split_notes(c: &NoteClip, cut: i64) -> Result<(NoteClip, NoteClip)> {
    let (a, b): (Vec<_>, Vec<_>) = c.notes.iter().cloned().partition(|n| n.at < cut);
    ensure!(!a.is_empty() && !b.is_empty(), "the cut is not between that clip's notes");
    let mut l = c.clone();
    let mut r = c.clone();
    l.notes = a;
    r.notes = b;
    Ok((l, r))
}
