//! Choices that belong to this computer, not to a project: which sound devices to use.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    /// The sound output by name; `None` is whatever the Mac uses.
    pub output: Option<String>,
    /// The sound input by name; `None` is whatever the Mac uses.
    pub input: Option<String>,
    /// Which of the input's channels the instrument is on (0 is the first).
    pub input_channel: usize,
    /// Whether the player hears the instrument through the blocks. `None`: decide from the devices
    /// (off for the laptop's own microphone and speakers, which would howl).
    pub hear_myself: Option<bool>,
    /// The panel arrangement the window starts with: "default", "jam" or "song".
    #[serde(default)]
    pub layout: Option<String>,
    /// Listen was on when the person last used it: it is turned on again when a project opens,
    /// so an idea can be played and kept without a click first.
    #[serde(default)]
    pub listen: Option<bool>,
}

pub fn path() -> PathBuf {
    sj::session::home().join("settings.json")
}

pub fn load() -> Settings {
    std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(s: &Settings) {
    let p = path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(t) = serde_json::to_string_pretty(s) {
        let _ = std::fs::write(p, t);
    }
}

/// True when listening through these two devices would feed the speakers back into the microphone.
pub fn would_howl(input: &str, output: &str) -> bool {
    let (i, o) = (input.to_lowercase(), output.to_lowercase());
    i.contains("microphone") && (i.contains("macbook") || i.contains("built-in") || i.contains("imac")) && o.contains("speakers")
}
