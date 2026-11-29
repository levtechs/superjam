//! The documentation inside the bundled Faust libraries, made searchable.

use std::sync::OnceLock;

pub struct Doc {
    pub lib: String,
    /// Such as `an.`.
    pub prefix: String,
    pub name: String,
    pub text: String,
    /// The first lines of the definition that follows the documentation.
    pub code: String,
}

impl Doc {
    pub fn full_name(&self) -> String {
        format!("{}{}", self.prefix, self.name)
    }

    /// First sentence of the description.
    pub fn summary(&self) -> String {
        let mut s = String::new();
        for l in self.text.lines() {
            let l = l.trim();
            if l.starts_with("####") || l.starts_with("```") {
                break;
            }
            if l.is_empty() {
                if s.is_empty() { continue } else { break }
            }
            if !s.is_empty() {
                s.push(' ');
            }
            s.push_str(l);
        }
        if s.len() > 200 {
            let mut end = 200;
            while !s.is_char_boundary(end) {
                end -= 1;
            }
            s.truncate(end);
            s.push_str("...");
        }
        s
    }

    /// The usage line from the documentation.
    pub fn usage(&self) -> String {
        let mut inside = false;
        for l in self.text.lines() {
            if l.trim().starts_with("```") {
                if inside {
                    break;
                }
                inside = true;
                continue;
            }
            if inside && !l.trim().is_empty() {
                return l.trim().to_string();
            }
        }
        String::new()
    }
}

static DOCS: OnceLock<Vec<Doc>> = OnceLock::new();

pub fn docs() -> &'static [Doc] {
    DOCS.get_or_init(load)
}

const SKIP: [&str; 12] = ["all.lib", "stdfaust.lib", "filter.lib", "effect.lib", "oscillator.lib", "math.lib", "music.lib", "maxmsp.lib", "doc.lib", "instruments.lib", "version.lib", "platform.lib"];

fn load() -> Vec<Doc> {
    let mut out = Vec::new();
    let dir = pedal::faust::faust_dir().join("libs");
    let Ok(rd) = std::fs::read_dir(&dir) else { return out };
    let mut paths: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "lib")).collect();
    paths.sort();
    for p in paths {
        let lib = p.file_name().unwrap().to_string_lossy().to_string();
        if SKIP.contains(&lib.as_str()) {
            continue;
        }
        let Ok(src) = std::fs::read_to_string(&p) else { continue };
        let lines: Vec<&str> = src.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            let l = lines[i];
            if l.starts_with("//-") && l.contains("`(") {
                let a = l.find('`').unwrap();
                let rest = &l[a + 1..];
                if let Some(b) = rest.find('`') {
                    let tag = &rest[..b];
                    if let Some(close) = tag.find(')') {
                        let prefix = tag[1..close].to_string();
                        let name = tag[close + 1..].trim().to_string();
                        let mut text = String::new();
                        i += 1;
                        while i < lines.len() && lines[i].starts_with("//") && !(lines[i].starts_with("//-") && lines[i].contains("`(")) {
                            let t = lines[i].trim_start_matches('/');
                            if !t.trim_start().starts_with("-----") && !t.trim_start().starts_with("=====") {
                                text.push_str(t.strip_prefix(' ').unwrap_or(t));
                                text.push('\n');
                            }
                            i += 1;
                        }
                        let mut code = String::new();
                        let mut n = 0;
                        let mut j = i;
                        while j < lines.len() && n < 24 {
                            let c = lines[j];
                            if c.starts_with("//-") || c.starts_with("//=") {
                                break;
                            }
                            if c.trim().is_empty() && !code.trim().is_empty() {
                                break;
                            }
                            if !c.trim().is_empty() {
                                code.push_str(c);
                                code.push('\n');
                                n += 1;
                            }
                            j += 1;
                        }
                        if !name.is_empty() && prefix.ends_with('.') {
                            out.push(Doc { lib: lib.clone(), prefix, name, text, code });
                        }
                        continue;
                    }
                }
            }
            i += 1;
        }
    }
    out
}

pub fn find(name: &str) -> Option<&'static Doc> {
    let name = name.trim().trim_matches('`');
    let d = docs();
    d.iter().find(|x| x.full_name() == name).or_else(|| d.iter().find(|x| x.name == name)).or_else(|| {
        let bare = name.rsplit('.').next().unwrap_or(name);
        d.iter().find(|x| x.name == bare)
    })
}

/// The best matches for some words, best first.
pub fn search(query: &str, limit: usize) -> Vec<&'static Doc> {
    let words = crate::guide::query_words(query);
    let mut scored: Vec<(i32, &Doc)> = Vec::new();
    for d in docs() {
        let name = d.name.to_lowercase();
        let summary = d.summary().to_lowercase();
        let text = d.text.to_lowercase();
        let mut s = 0;
        for w in &words {
            if name == *w {
                s += 12;
            } else if name.contains(w.as_str()) {
                s += 6;
            }
            if summary.contains(w.as_str()) {
                s += 3;
            } else if text.contains(w.as_str()) {
                s += 1;
            }
        }
        // A word that only appears deep in the text is not a match.
        if s >= 3 {
            scored.push((s, d));
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.len().cmp(&b.1.name.len())));
    scored.into_iter().take(limit).map(|(_, d)| d).collect()
}
