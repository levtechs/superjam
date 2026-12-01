//! The master chain from the track side: `change.master = {fx, level_db}` and `set_bus {bus: "master"}`.
//! The master is the session's own chain (state.json, target "master") that everything plays through, so
//! the blocks go there as drafts the person keeps or not, the same as blocks put on by hand.

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use song::tracks::Fx;

use crate::ctx::Ctx;

/// Blocks an agent put on the master get this id prefix, so a later change can take them off again.
const PREFIX: &str = "master-";

fn fx_list(v: &Value) -> Result<Option<Vec<Fx>>> {
    let Some(list) = v.get("fx") else { return Ok(None) };
    let arr = list.as_array().ok_or_else(|| anyhow!("master fx is a list of blocks, like [{{\"block\": \"limit\", \"slider\": 0.4}}]"))?;
    let mut out = vec![];
    for (i, x) in arr.iter().enumerate() {
        let fx: Fx = match x {
            Value::String(b) => Fx { block: b.clone(), ..Default::default() },
            other => serde_json::from_value(other.clone()).map_err(|e| anyhow!("master fx {}: {e}", i + 1))?,
        };
        out.push(fx);
    }
    Ok(Some(out))
}

fn level(v: &Value) -> Result<Option<f32>> {
    match v.get("level_db") {
        None | Some(Value::Null) => Ok(None),
        Some(x) => {
            let db = x.as_f64().ok_or_else(|| anyhow!("master level_db must be a number"))? as f32;
            if !(-24.0..=12.0).contains(&db) {
                bail!("master level_db runs from -24 to 12 (0 leaves it as it is)");
            }
            Ok(Some(db))
        }
    }
}

/// The block id on the master chain for an fx: the block itself when it is already there, else `master-<recipe>`.
fn slot_id(ctx: &Ctx, fx: &Fx) -> String {
    let on_master = |id: &str| ctx.session.load().ok().and_then(|st| st.find(id)).map(|(t, _)| t == "master").unwrap_or(false);
    if on_master(&fx.block) {
        return fx.block.clone();
    }
    let n = if fx.name.trim().is_empty() { fx.block.clone() } else { fx.name.clone() };
    format!("{PREFIX}{n}")
}

/// Every check, before anything is changed.
pub fn check(ctx: &Ctx, v: &Value) -> Result<()> {
    if !v.is_object() {
        bail!("master is {{\"fx\": [...], \"level_db\": n}}");
    }
    level(v)?;
    let chk = crate::track_check::Checker::new(ctx, song::tracks::Library::default());
    let mut errs = vec![];
    for fx in fx_list(v)?.unwrap_or_default() {
        let me = format!("master fx {}", fx.label());
        let on_master = ctx.session.load().ok().and_then(|st| st.find(&fx.block)).map(|(t, _)| t == "master").unwrap_or(false);
        if !on_master && crate::guide::recipe(&fx.block).is_none() {
            errs.push(format!("{me}: no block '{}' (a recipe id from list_sounds, or a block already on the master)", fx.block));
            continue;
        }
        if let Some(s) = fx.slider {
            let lo = chk.slider_min(&fx.block);
            if !(lo..=1.0).contains(&s) {
                errs.push(format!("{me}: the slider runs from {lo} to 1 (got {s})"));
            }
        }
        if !on_master {
            if let Ok(ids) = chk.block(&fx.block) {
                for o in fx.options.keys().filter(|o| !ids.contains(o)) {
                    errs.push(format!("{me}: no option '{o}'. Options: {}", ids.join(", ")));
                }
            }
        }
    }
    crate::track_check::gathered(errs)
}

fn run(ctx: &mut Ctx, tool: &str, a: Value, who: &str) -> Result<String> {
    let out = crate::tools::call(ctx, tool, &a, Some(who.to_string()));
    if out.is_error {
        bail!("{}", out.text);
    }
    Ok(out.text.lines().next().unwrap_or("").to_string())
}

/// Puts the master chain in place. Returns one plain line per thing done.
pub fn apply(ctx: &mut Ctx, v: &Value, who: &str) -> Result<Vec<String>> {
    check(ctx, v)?;
    let mut lines = vec![];
    if let Some(list) = fx_list(v)? {
        let mut want = vec![];
        for fx in &list {
            let id = slot_id(ctx, fx);
            let there = ctx.session.load()?.find(&id).is_some();
            if !there {
                run(ctx, "create_block", json!({"recipe": fx.block, "target": "master", "id": id}), who)?;
                lines.push(format!("Master: put on {} ({id}), a draft the person keeps or not", fx.label()));
            }
            let slider = if fx.bypass { Some(0.0) } else { fx.slider };
            if let Some(s) = slider {
                run(ctx, "set_slider", json!({"block": id, "value": s}), who)?;
            }
            for (o, x) in &fx.options {
                run(ctx, "set_option", json!({"block": id, "option": o, "value": x}), who)?;
            }
            if there && (slider.is_some() || !fx.options.is_empty()) {
                lines.push(format!("Master: {} set", fx.label()));
            }
            want.push(id);
        }
        // Order as listed, then take off what an agent put on before and the list no longer has.
        for (i, id) in want.iter().enumerate() {
            run(ctx, "move_block", json!({"block": id, "position": i + 1}), who)?;
        }
        let st = ctx.session.load()?;
        let stale: Vec<String> = st
            .chains
            .get("master")
            .map(|c| c.iter().filter(|s| s.block.starts_with(PREFIX) && s.by != "human" && !want.contains(&s.block)).map(|s| s.block.clone()).collect())
            .unwrap_or_default();
        for id in stale {
            run(ctx, "remove_block", json!({"block": id}), who)?;
            lines.push(format!("Master: took off {id}"));
        }
    }
    if let Some(db) = level(v)? {
        run(ctx, "set_mix", json!({"target": "master", "level_db": db}), who)?;
        lines.push(format!("Master: level {db:+.1} dB (before the safety limiter)"));
    }
    if lines.is_empty() {
        lines.push("Master: nothing to change".into());
    }
    Ok(lines)
}

/// What is on the master now, in the change format's shape.
pub fn current(ctx: &Ctx) -> Value {
    let Ok(st) = ctx.session.load() else { return json!({}) };
    let fx: Vec<Value> = st
        .chains
        .get("master")
        .map(|c| c.iter().map(|s| json!({"block": s.block, "slider": s.slider, "options": s.options, "kept": s.accepted == Some(s.version)})).collect())
        .unwrap_or_default();
    json!({"fx": fx, "level_db": st.gains_db.get("master").copied().unwrap_or(0.0)})
}
