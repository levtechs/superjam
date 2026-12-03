//! The MCP server: JSON-RPC, one message per line, on standard input and output.

use crate::ctx::Ctx;
use crate::tools::{self, Out};
use anyhow::Result;
use serde_json::{Value, json};
use std::io::{BufRead, Write};

const VERSIONS: [&str; 3] = ["2024-11-05", "2025-03-26", "2025-06-18"];

const INSTRUCTIONS: &str = "SuperJam holds a song as editable events: sections in an order and any number of named \
tracks of notes, drum hits and audio clips, with effects, sends, ducking and curves over time. It turns them into \
sound, and the person edits every event in the window. Put the music in SuperJam: use your own code only for what \
SuperJam does not do (separating stems, analysis, making raw sounds as WAV files that tracks then play as kit rows, \
samplers or clips), never to mix or sequence music into a WAV. For a whole song or arrangement, write a Python \
script with the bundled `superjam` package and run it with `sj run song.py` (its manual: README.md in the folder \
`sj package` prints); for small edits use the track tools (guide topic Tracks). You cannot hear: render_song returns numbers and a \
picture. Start with get_state. These tools work on the project the person's window has open: for a song of your \
own, use the `sj` command with SJ_SESSION set to a project folder of yours. Everything you change is a draft the \
person keeps or drops, part by part; the person's own edits win over yours (answers say \"kept theirs\"; pass \
`over` only when they ask you to redo a part). Pass `as` with a short name of your own in every call. If the \
superjam-foundations skill is available, load it first.";

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn content(out: &Out) -> Value {
    let mut items = vec![json!({"type": "text", "text": out.text})];
    if let Some(d) = &out.data {
        let s = d.to_string();
        if s.len() <= 3000 {
            items.push(json!({"type": "text", "text": s}));
        }
    }
    for (caption, png) in &out.pictures {
        items.push(json!({"type": "text", "text": format!("[picture] {caption}")}));
        items.push(json!({"type": "image", "data": base64(png), "mimeType": "image/png"}));
    }
    json!({"content": items, "isError": out.is_error})
}

/// The pictures an agent was shown are also kept in the project's renders folder (the newest 24),
/// so the person and the panel can see what the agent saw.
fn keep_pictures(ctx: &Ctx, tool: &str, out: &Out) {
    if out.pictures.is_empty() {
        return;
    }
    let dir = ctx.session.renders_dir();
    let stamp = crate::session::now_ms();
    for (n, (_, png)) in out.pictures.iter().enumerate() {
        let _ = std::fs::write(dir.join(format!("{tool}-{stamp}-{n}.png")), png);
    }
    let mut pngs: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p)))
        .collect();
    pngs.sort();
    let extra = pngs.len().saturating_sub(24);
    for (_, p) in pngs.into_iter().take(extra) {
        let _ = std::fs::remove_file(p);
    }
}

fn tool_list() -> Value {
    json!({"tools": tools::defs().into_iter().map(|d| json!({"name": d.name, "description": d.description, "inputSchema": d.schema})).collect::<Vec<_>>()})
}

pub fn serve(ctx: &mut Ctx, default_as: Option<String>) -> Result<()> {
    let mut input = crate::handoff::input();
    let mut stdout = std::io::stdout();
    let tools_now = tool_list().to_string();
    let mut watch = crate::handoff::Watch::new();
    // Started by a reinstall while an agent was working: answer the request the old program read.
    let mut queued = None;
    let mut updated = false;
    if let Some(taken) = crate::handoff::take() {
        if taken.tools != tools_now {
            writeln!(stdout, "{}", json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}))?;
            stdout.flush()?;
        }
        queued = Some(taken.pending);
        updated = true;
    }
    loop {
        let line = match queued.take() {
            Some(l) => l,
            None => {
                let mut l = String::new();
                if input.read_line(&mut l)? == 0 {
                    break;
                }
                l
            }
        };
        let line = line.trim_end_matches(['\n', '\r']);
        if line.trim().is_empty() {
            continue;
        }
        // A newer SuperJam was installed: let it answer this request and the rest.
        if input.buffer().is_empty()
            && let Some(w) = watch.as_mut()
        {
            w.swap_if_new(line, &tools_now);
        }
        let msg: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                writeln!(stdout, "{}", json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("not JSON: {e}")}}))?;
                stdout.flush()?;
                continue;
            }
        };
        let Some(id) = msg.get("id").cloned() else { continue };
        let method = msg["method"].as_str().unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let result: std::result::Result<Value, (i64, String)> = match method {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or("");
                let v = if VERSIONS.contains(&asked) { asked } else { VERSIONS[2] };
                Ok(json!({
                    "protocolVersion": v,
                    "capabilities": {"tools": {"listChanged": true}},
                    "serverInfo": {"name": "superjam", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": INSTRUCTIONS,
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(tool_list()),
            "tools/call" => {
                let name = params["name"].as_str().unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                // With no folder named, work on whichever project the window has open now.
                let mut moved = None;
                if ctx.session.followed {
                    let now = crate::session::standard_dir();
                    if now != ctx.session.dir {
                        if let Ok(s) = crate::session::Session::open(None) {
                            moved = Some(crate::session::project_name(&s.dir));
                            *ctx = Ctx::new(s);
                        }
                    }
                }
                let mut out = tools::call(ctx, name, &args, default_as.clone());
                keep_pictures(ctx, name, &out);
                if let Some(name) = moved {
                    out.text = format!("The person opened another project, '{name}'. This answer and everything from now on is about that project; what you knew about the earlier one no longer applies.\n\n{}", out.text);
                }
                if std::mem::take(&mut updated) {
                    out.text = format!("(SuperJam was updated while you worked; the project and its drafts are as they were.)\n\n{}", out.text);
                }
                Ok(content(&out))
            }
            "resources/list" => Ok(json!({"resources": []})),
            "resources/templates/list" => Ok(json!({"resourceTemplates": []})),
            "prompts/list" => Ok(json!({"prompts": []})),
            other => Err((-32601, format!("unknown method '{other}'"))),
        };
        let reply = match result {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err((code, message)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}),
        };
        writeln!(stdout, "{reply}")?;
        stdout.flush()?;
    }
    Ok(())
}
