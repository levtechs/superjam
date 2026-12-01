//! Tools for things the window's song panel does with one press: put one part's drums, bass or a note
//! part in every other part (copy_part), make a part quieter or bigger (set_energy), and bring back a
//! built-in part the person replaced with their own take (bring_back_part). Each is one song version;
//! made by an agent it is a draft like every song change.
//!
//! The window (app/src/builder.rs: everywhere, energy, put_part) does the same; keep the two in step.

use crate::ctx::Ctx;
use crate::tools::{Out, ToolDef};
use anyhow::{Result, anyhow, ensure};
use serde_json::{Value, json};
use song::store;
use std::path::{Path, PathBuf};

pub const NAMES: [&str; 3] = ["copy_part", "set_energy", "bring_back_part"];

/// The three energy words, quietest first (the window's chips).
pub const ENERGY: [&str; 3] = ["quiet", "normal", "big"];

pub fn has(name: &str) -> bool {
    NAMES.contains(&name)
}

fn schema(props: Value, required: &[&str]) -> Value {
    let mut p = props;
    p["as"] = json!({"type": "string", "description": "Your short name, when several agents share the project."});
    json!({"type": "object", "properties": p, "required": required})
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        ToolDef {
            name: "copy_part",
            description: "Puts one section's drums, bass, or a guitar/keys/lead part in every other section (or only in `to`), as one song change. \
                Drums go only where the meter matches (and the length, when the drums were written by hand). Bass and comped parts follow each \
                section's own chords, so a section with no chords is left alone; a part of written notes passes only its sound to sections \
                that already have that part. The answer says which sections took it and which were left as they were.",
            schema: schema(
                json!({
                    "from": {"type": "string", "description": "The section to copy from."},
                    "lane": {"type": "string", "description": "drums, bass, guitar, keys or lead."},
                    "to": {"type": "array", "items": {"type": "string"}, "description": "Only these sections (default: every other one)."}
                }),
                &["from", "lane"],
            ),
        },
        ToolDef {
            name: "set_energy",
            description: "Makes a section quiet, normal or big in one change, like the window's chips. Quiet: softer drums with no crash, \
                a simpler bass. Big: harder drums with a crash and a fill at the end, a busier bass with octave jumps. The section's other \
                parts and takes move 2 dB per step with it. Written-out bass notes are left alone.",
            schema: schema(
                json!({
                    "section": {"type": "string"},
                    "level": {"type": "string", "enum": ENERGY, "description": "quiet, normal or big."}
                }),
                &["section", "level"],
            ),
        },
        ToolDef {
            name: "bring_back_part",
            description: "Puts back the built-in drums, bass or part of a section that the person replaced with their own take \
                (the window remembers it when the take goes in). The error lists what is remembered when the part asked for is not.",
            schema: schema(
                json!({
                    "section": {"type": "string"},
                    "lane": {"type": "string", "description": "bass, guitar, keys or lead: the part that was replaced."}
                }),
                &["section", "lane"],
            ),
        },
    ]
}

pub fn call_by(ctx: &mut Ctx, name: &str, a: &Value, who: &str) -> Result<Out> {
    let dir = ctx.session.dir.clone();
    let before = store::load(&dir)?.map(|s| s.rev).ok_or_else(|| anyhow!("there is no song yet. Start with set_song and set_section."))?;
    let text = match name {
        "copy_part" => copy_part(&dir, a, who)?,
        "set_energy" => set_energy(&dir, a, who)?,
        "bring_back_part" => bring_back(&dir, a, who)?,
        other => return Err(anyhow!("no tool {other}")),
    };
    let mut out = Out { text, ..Default::default() };
    let after = store::load(&dir).ok().flatten().map(|s| s.rev).unwrap_or(before);
    if after != before {
        song::draft::after_change(&dir, before, after, who)?;
        if let Some((d, _)) = song::draft::pending(&dir)? {
            if !out.text.contains("Song draft pending") {
                out.text.push_str(&format!("\n{}", song::draft::line(&d)));
            }
        }
    }
    Ok(out)
}

fn need(a: &Value, k: &str) -> Result<String> {
    a.get(k).and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).ok_or_else(|| anyhow!("give `{k}`"))
}

fn by(who: &str) -> String {
    if who == "human" { "the human".into() } else { who.to_string() }
}

fn copy_part(dir: &Path, a: &Value, who: &str) -> Result<String> {
    let section = need(a, "from")?;
    let lane = need(a, "lane")?.to_lowercase();
    ensure!(["drums", "bass", "guitar", "keys", "lead"].contains(&lane.as_str()), "lane is drums, bass, guitar, keys or lead (got '{lane}')");
    let mut song = store::load(dir)?.ok_or_else(|| anyhow!("there is no song yet"))?;
    let src = song.section(&section).ok_or_else(|| anyhow!("no section '{section}'"))?.clone();
    let only: Option<Vec<String>> = a.get("to").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect());
    let mut ids: Vec<String> = vec![];
    for id in song.order.iter().chain(song.sections.iter().map(|s| &s.id)) {
        if *id != section && !ids.contains(id) && only.as_ref().is_none_or(|o| o.contains(id)) {
            ids.push(id.clone());
        }
    }
    if let Some(o) = &only {
        for id in o {
            ensure!(song.section(id).is_some(), "no section '{id}'");
        }
    }
    let sound_only = lane != "drums" && lane != "bass" && src.parts.get(&lane).is_some_and(|p| p.comp.is_none());
    let (mut done, mut skipped) = (vec![], vec![]);
    for id in &ids {
        let Some(sec) = song.section_mut(id) else { continue };
        match lane.as_str() {
            "drums" => {
                let d = src.drums.clone().ok_or_else(|| anyhow!("{section} has no drums"))?;
                if sec.meter != src.meter {
                    skipped.push(format!("{id} (another meter)"));
                    continue;
                }
                if d.tab.is_some() && sec.bars != src.bars {
                    skipped.push(format!("{id} (another length, and these drums were written by hand)"));
                    continue;
                }
                sec.drums = Some(d);
            }
            "bass" => {
                let mut b = src.bass.clone().ok_or_else(|| anyhow!("{section} has no bass"))?;
                ensure!(b.style.is_some() || b.follow_kick, "the bass notes of {section} are written for it alone; give it a style first (set_bass)");
                if sec.chords.trim().is_empty() {
                    skipped.push(format!("{id} (no chords yet)"));
                    continue;
                }
                b.notes.clear();
                sec.bass = Some(b);
            }
            _ => {
                let p = src.parts.get(&lane).cloned().ok_or_else(|| anyhow!("{section} has no {lane}"))?;
                if sound_only {
                    match sec.parts.get_mut(&lane) {
                        Some(q) => q.instrument = p.instrument.clone(),
                        None => {
                            skipped.push(format!("{id} (no {lane} part)"));
                            continue;
                        }
                    }
                } else {
                    if sec.chords.trim().is_empty() {
                        skipped.push(format!("{id} (no chords yet)"));
                        continue;
                    }
                    let mut p = p;
                    p.notes.clear();
                    sec.parts.insert(lane.clone(), p);
                }
            }
        }
        done.push(id.clone());
    }
    let skip = if skipped.is_empty() { String::new() } else { format!(" Left as they were: {}.", skipped.join(", ")) };
    ensure!(!done.is_empty(), "no other section could take it.{skip}");
    let what = if sound_only { format!("the {lane} sound") } else { format!("the {lane}") };
    store::save(dir, song, &format!("{} put {what} of {section} in {}", by(who), done.join(", ")))?;
    Ok(format!("Put {what} of {section} in {}.{skip}", done.join(", ")))
}

fn set_energy(dir: &Path, a: &Value, who: &str) -> Result<String> {
    let section = need(a, "section")?;
    let word = need(a, "level")?.to_lowercase();
    let level = ENERGY.iter().position(|w| *w == word).ok_or_else(|| anyhow!("level is quiet, normal or big (got '{word}')"))? as u8;
    let mut song = store::load(dir)?.ok_or_else(|| anyhow!("there is no song yet"))?;
    let sec = song.section_mut(&section).ok_or_else(|| anyhow!("no section '{section}'"))?;
    let was = energy_of(sec).unwrap_or(1);
    let step = (level as f32 - was as f32) * 2.0;
    let mut what: Vec<&str> = vec![];
    let mut lifted = false;
    if step != 0.0 {
        for t in sec.takes.iter_mut() {
            t.gain_db = (t.gain_db + step).clamp(-24.0, 12.0);
            lifted = true;
        }
        for p in sec.parts.values_mut() {
            p.level_db = (p.level_db + step).clamp(-24.0, 12.0);
            lifted = true;
        }
    }
    if let Some(d) = sec.drums.as_mut() {
        match level {
            0 => {
                d.intensity = 0.3;
                d.crash = false;
                what.push("softer drums, no crash");
            }
            1 => {
                d.intensity = 0.55;
                what.push("the drums as usual");
            }
            _ => {
                d.intensity = 0.92;
                d.crash = true;
                if d.fill == "none" || d.fill.is_empty() {
                    d.fill = "end".into();
                }
                what.push("harder drums with a crash and a fill");
            }
        }
    }
    if let Some(b) = sec.bass.as_mut().filter(|b| b.notes.is_empty()) {
        b.simpler = level == 0;
        b.busier = level >= 2;
        b.octave_jumps = level >= 2;
        what.push(["a simpler bass", "the bass as usual", "a busier bass"][level as usize]);
    }
    if lifted {
        what.push(if step > 0.0 { "the rest a little louder" } else { "the rest a little quieter" });
    }
    ensure!(!what.is_empty(), "{section} has no drums or bass style to change");
    store::save(dir, song, &format!("{} made {section} {word}", by(who)))?;
    Ok(format!("{section} is {word}: {}.", what.join("; ")))
}

/// 0 quiet, 1 normal, 2 big, read from the drums (or a bass style when there are no drums).
pub fn energy_of(sec: &song::Section) -> Option<u8> {
    if let Some(d) = &sec.drums {
        return Some(if d.intensity < 0.42 { 0 } else if d.intensity < 0.78 { 1 } else { 2 });
    }
    let b = sec.bass.as_ref().filter(|b| b.notes.is_empty())?;
    Some(if b.simpler { 0 } else if b.busier { 2 } else { 1 })
}

/// The window's memory of replaced built-in parts (app/src/builder.rs: replaced_path), keyed "section/lane".
fn replaced_path(dir: &Path) -> PathBuf {
    dir.join("replaced-parts.json")
}

fn bring_back(dir: &Path, a: &Value, who: &str) -> Result<String> {
    let section = need(a, "section")?;
    let lane = need(a, "lane")?.to_lowercase();
    let mut all: serde_json::Map<String, Value> =
        std::fs::read_to_string(replaced_path(dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let part = all.remove(&format!("{section}/{lane}")).ok_or_else(|| {
        let kept: Vec<&String> = all.keys().collect();
        if kept.is_empty() {
            anyhow!("no built-in part is remembered in this project")
        } else {
            anyhow!("the built-in {lane} of {section} is not remembered. Remembered: {}", kept.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(", "))
        }
    })?;
    let mut song = store::load(dir)?.ok_or_else(|| anyhow!("there is no song yet"))?;
    let sec = song.section_mut(&section).ok_or_else(|| anyhow!("no section '{section}'"))?;
    match lane.as_str() {
        "bass" => sec.bass = Some(serde_json::from_value(part)?),
        "drums" => sec.drums = Some(serde_json::from_value(part)?),
        _ => {
            sec.parts.insert(lane.clone(), serde_json::from_value(part)?);
        }
    }
    store::save(dir, song, &format!("{} brought the built-in {lane} back in {section}", by(who)))?;
    std::fs::write(replaced_path(dir), serde_json::to_string_pretty(&all)?)?;
    Ok(format!("The built-in {lane} of {section} is back."))
}
