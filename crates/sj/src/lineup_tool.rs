//! `add_lineup`: adds a ready set of free tracks (Band, Club, Jazz, Hip-hop) as one song version. Tracks
//! that already exist (same name, any case) are left alone.

use crate::ctx::Ctx;
use crate::tools::{Out, ToolDef};
use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};

pub fn has(name: &str) -> bool {
    name == "add_lineup"
}

pub fn defs() -> Vec<ToolDef> {
    let ids: Vec<&str> = song::lineups::lineups().iter().map(|l| l.id).collect();
    static ABOUT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let about = ABOUT.get_or_init(|| {
        let what: Vec<String> = song::lineups::lineups().iter().map(|l| format!("{} ({})", l.id, l.tracks.iter().map(|t| t.0).collect::<Vec<_>>().join(", "))).collect();
        format!("Adds a ready set of empty free tracks with their sounds, as one song version: {}. Tracks that already exist are left alone. Fill them with set_clip or apply_song_change.", what.join("; "))
    });
    vec![ToolDef {
        name: "add_lineup",
        description: about.as_str(),
        schema: json!({"type": "object", "properties": {
            "lineup": {"type": "string", "enum": ids, "description": "Which lineup."},
            "as": {"type": "string", "description": "Your name, when several agents share the session."}
        }, "required": ["lineup"]}),
    }]
}

pub fn call_by(ctx: &mut Ctx, a: &Value, who: &str) -> Result<Out> {
    let want = a.get("lineup").and_then(|v| v.as_str()).ok_or_else(|| anyhow!("say which lineup: {}", names()))?;
    let Some(l) = song::lineups::find(want) else { bail!("there is no lineup called {want}; pick one of {}", names()) };
    let song = song::store::load(&ctx.session.dir)?.ok_or_else(|| anyhow!("there is no song yet. Start with set_song and set_section"))?;
    let new: Vec<Value> = l
        .tracks
        .iter()
        .filter(|(n, _, _)| !song.tracks.iter().any(|t| t.name.eq_ignore_ascii_case(n)))
        .map(|(n, role, sound)| json!({"name": n, "role": role, "sound": sound}))
        .collect();
    if new.is_empty() {
        return Ok(Out { text: format!("The {} lineup is already here: nothing to add.", l.name), data: Some(json!({"added": []})), ..Default::default() });
    }
    let names: Vec<String> = new.iter().filter_map(|t| t["name"].as_str().map(String::from)).collect();
    let change = json!({"format": "superjam-change/1", "note": format!("{} lineup", l.name), "tracks": new});
    let mut out = crate::track_tools::call_by(ctx, "apply_song_change", &json!({"change": change, "base": song.rev}), who)?;
    out.text = format!("Added the {} lineup: {}.\n{}", l.name, names.join(", "), out.text);
    if let Some(d) = out.data.as_mut().and_then(|d| d.as_object_mut()) {
        d.insert("added".into(), json!(names));
    }
    Ok(out)
}

fn names() -> String {
    song::lineups::lineups().iter().map(|l| l.id).collect::<Vec<_>>().join(", ")
}
