//! Compiling Faust source to WebAssembly, and reading what the compiler says
//! about the result.

use anyhow::{Context, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct ParamInfo {
    pub label: String,
    pub shortname: String,
    pub address: String,
    /// Byte offset inside the program's state; this is what `setParamValue` takes.
    pub index: i32,
    pub init: f32,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub kind: String,
}

#[derive(Clone, Debug, Default)]
pub struct FaustInfo {
    pub name: String,
    pub inputs: usize,
    pub outputs: usize,
    /// Bytes of state the program keeps at address 0.
    pub size: usize,
    pub params: Vec<ParamInfo>,
    /// Licences of the library functions the program pulled in.
    pub licences: Vec<(String, String)>,
}

impl FaustInfo {
    pub fn parse(json: &str) -> Result<Self> {
        let v: Value = serde_json::from_str(json).context("Faust JSON is not valid JSON")?;
        let mut info = FaustInfo {
            name: v["name"].as_str().unwrap_or("").to_string(),
            inputs: v["inputs"].as_u64().unwrap_or(0) as usize,
            outputs: v["outputs"].as_u64().unwrap_or(0) as usize,
            size: v["size"].as_u64().unwrap_or(0) as usize,
            ..Default::default()
        };
        if let Some(ui) = v["ui"].as_array() {
            for item in ui {
                walk_ui(item, &mut info.params);
            }
        }
        if let Some(meta) = v["meta"].as_array() {
            for m in meta {
                if let Some(obj) = m.as_object() {
                    for (k, val) in obj {
                        if k.ends_with("license") || k.ends_with("licence") {
                            info.licences.push((k.clone(), val.as_str().unwrap_or("").to_string()));
                        }
                    }
                }
            }
        }
        Ok(info)
    }

    /// Finds a control by label, short name or address. Case does not matter.
    pub fn find(&self, name: &str) -> Option<&ParamInfo> {
        let n = name.trim();
        self.params
            .iter()
            .find(|p| p.shortname == n || p.label == n || p.address == n)
            .or_else(|| {
                let l = n.to_lowercase();
                self.params.iter().find(|p| {
                    p.shortname.to_lowercase() == l || p.label.to_lowercase() == l || p.address.to_lowercase() == l
                })
            })
    }

    pub fn names(&self) -> Vec<String> {
        self.params.iter().map(|p| p.label.clone()).collect()
    }
}

fn num(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0) as f32
}

fn walk_ui(item: &Value, out: &mut Vec<ParamInfo>) {
    let kind = item["type"].as_str().unwrap_or("");
    if let Some(items) = item["items"].as_array() {
        for it in items {
            walk_ui(it, out);
        }
        return;
    }
    match kind {
        "hslider" | "vslider" | "nentry" | "button" | "checkbox" => {
            let is_switch = kind == "button" || kind == "checkbox";
            out.push(ParamInfo {
                label: item["label"].as_str().unwrap_or("").to_string(),
                shortname: item["shortname"].as_str().unwrap_or("").to_string(),
                address: item["address"].as_str().unwrap_or("").to_string(),
                index: item["index"].as_i64().unwrap_or(-1) as i32,
                init: num(&item["init"]),
                min: if is_switch { 0.0 } else { num(&item["min"]) },
                max: if is_switch { 1.0 } else { num(&item["max"]) },
                step: num(&item["step"]),
                kind: kind.to_string(),
            });
        }
        _ => {}
    }
}

#[derive(Debug)]
pub struct CompileError {
    pub message: String,
    pub ms: u128,
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for CompileError {}

pub struct Compiled {
    pub wasm: Vec<u8>,
    pub json: String,
    pub ms: u128,
}

/// Folder holding `compile.mjs` and the Faust compiler package.
pub fn faust_dir() -> PathBuf {
    if let Ok(p) = std::env::var("SJ_FAUST_DIR") {
        return PathBuf::from(p);
    }
    // Inside SuperJam.app the compiler travels with the program: Contents/Resources/faust.
    if let Some(bundled) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("../Resources/faust")))
        && bundled.join("compile.mjs").is_file()
    {
        return bundled;
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/faust")
}

/// The Node program that runs the Faust compiler. A Mac app started from the
/// Finder gets a bare PATH without Homebrew or nvm, so the usual places are
/// tried too. `SJ_NODE` names one outright.
pub fn node() -> PathBuf {
    static FOUND: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    FOUND
        .get_or_init(|| {
            if let Some(p) = std::env::var_os("SJ_NODE") {
                return PathBuf::from(p);
            }
            let works = |p: &Path| Command::new(p).arg("--version").output().map(|o| o.status.success()).unwrap_or(false);
            let plain = PathBuf::from("node");
            if works(&plain) {
                return plain;
            }
            let mut tries: Vec<PathBuf> = vec!["/opt/homebrew/bin/node".into(), "/usr/local/bin/node".into()];
            if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
                tries.push(home.join(".volta/bin/node"));
                // nvm: the newest installed version.
                if let Ok(dir) = std::fs::read_dir(home.join(".nvm/versions/node")) {
                    let mut v: Vec<PathBuf> = dir.flatten().map(|e| e.path().join("bin/node")).collect();
                    v.sort();
                    v.reverse();
                    tries.extend(v);
                }
            }
            tries.into_iter().find(|p| p.exists() && works(p)).unwrap_or(plain)
        })
        .clone()
}

/// Compiles Faust source. Writes `<name>.dsp`, `<name>.wasm` and `<name>.json`
/// into `out_dir`.
pub fn compile(code: &str, name: &str, out_dir: &Path) -> std::result::Result<Compiled, CompileError> {
    let t0 = Instant::now();
    let fail = |message: String, t0: Instant| CompileError { message, ms: t0.elapsed().as_millis() };
    std::fs::create_dir_all(out_dir).map_err(|e| fail(format!("cannot create {}: {e}", out_dir.display()), t0))?;
    let src = out_dir.join(format!("{name}.dsp"));
    std::fs::write(&src, code).map_err(|e| fail(format!("cannot write source: {e}"), t0))?;
    let script = faust_dir().join("compile.mjs");
    let out = Command::new(node())
        .arg(&script)
        .arg("build")
        .arg(&src)
        .arg(out_dir)
        .arg(name)
        .output()
        .map_err(|e| fail(format!("cannot run Node, which the Faust compiler needs ({}): {e}. Install Node, or set SJ_NODE to its path", script.display()), t0))?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stderr);
        let lines: Vec<&str> = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.contains("Aborted(Assertion failed") && !l.trim_start().starts_with("at "))
            .collect();
        let mut msg = lines.join("\n");
        // The compiler names the temporary file; the caller knows it as "the program".
        msg = msg.replace(&format!("{}.dsp", name), "program");
        if msg.trim().is_empty() {
            msg = "the Faust compiler failed without a message".to_string();
        }
        return Err(fail(msg, t0));
    }
    let wasm = std::fs::read(out_dir.join(format!("{name}.wasm"))).map_err(|e| fail(format!("no wasm produced: {e}"), t0))?;
    let json =
        std::fs::read_to_string(out_dir.join(format!("{name}.json"))).map_err(|e| fail(format!("no JSON produced: {e}"), t0))?;
    Ok(Compiled { wasm, json, ms: t0.elapsed().as_millis() })
}
