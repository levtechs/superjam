//! The writing guide and the recipes that ship with the program.

use pedal::manifest::Manifest;

pub const GUIDE: &str = include_str!("../guide/guide.md");

pub struct Recipe {
    pub id: &'static str,
    pub code: &'static str,
    pub manifest: &'static str,
}

macro_rules! recipe {
    ($n:literal) => {
        Recipe { id: $n, code: include_str!(concat!("../recipes/", $n, ".dsp")), manifest: include_str!(concat!("../recipes/", $n, ".json")) }
    };
}

pub const RECIPES: &[Recipe] = &[
    recipe!("transient-shaper"),
    recipe!("tape-juice"),
    recipe!("tilt"),
    recipe!("body-lift"),
    recipe!("glue-compress"),
    recipe!("weight"),
    recipe!("room"),
    recipe!("tighten"),
    recipe!("amp-crunch"),
    recipe!("chorus-wide"),
    recipe!("slap-echo"),
    recipe!("bass-octave"),
    recipe!("air"),
    recipe!("crack"),
    recipe!("filter"),
    recipe!("delay"),
    recipe!("reverb"),
    recipe!("drive"),
    recipe!("width"),
    recipe!("limit"),
    recipe!("bitcrush"),
    recipe!("gate"),
    recipe!("lowcut"),
    recipe!("highcut"),
    recipe!("bell"),
    recipe!("shelf"),
];

impl Recipe {
    fn tagged(&self, tag: &str) -> String {
        let mut out = String::new();
        let mut on = false;
        for l in self.code.lines() {
            let Some(c) = l.strip_prefix("//") else { break };
            let c = c.trim();
            if let Some(rest) = c.strip_prefix(tag) {
                on = true;
                out.push_str(rest.trim());
            } else if c.contains(": ") && c.split(':').next().is_some_and(|w| w.chars().all(|ch| ch.is_ascii_lowercase())) {
                on = false;
            } else if on {
                out.push(' ');
                out.push_str(c);
            }
        }
        out
    }

    /// Words a person might use for this sound.
    pub fn words(&self) -> String {
        self.tagged("words:")
    }

    /// How it works, in a sentence or two.
    pub fn how(&self) -> String {
        self.tagged("how:")
    }

    pub fn parsed(&self) -> Manifest {
        serde_json::from_str(self.manifest).expect("recipe manifest")
    }
}

pub fn recipe(id: &str) -> Option<&'static Recipe> {
    RECIPES.iter().find(|r| r.id == id)
}

/// Words that say nothing about the sound.
pub const STOP: [&str; 34] = [
    "make", "makes", "more", "less", "the", "sound", "sounds", "like", "want", "with", "and", "that", "this", "very", "much", "really", "little", "bit", "have", "has", "should", "would", "could", "can", "for", "its", "get", "give", "feel", "feels", "but", "not", "too", "some",
];

/// The part of a word that stays when its ending changes: punchier, punchy and punch all give "punch".
pub fn stem(w: &str) -> String {
    let mut s = w.to_lowercase();
    for end in ["iest", "ier", "ness", "est", "er", "ly", "y", "s"] {
        if s.len() > end.len() + 2 && s.ends_with(end) {
            s.truncate(s.len() - end.len());
            break;
        }
    }
    let b = s.as_bytes();
    if b.len() > 3 && b[b.len() - 1] == b[b.len() - 2] {
        s.pop();
    }
    s
}

pub fn query_words(query: &str) -> Vec<String> {
    query.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| w.len() >= 2 && !STOP.contains(w)).map(String::from).collect()
}

/// Recipes that match some words, best first.
pub fn search_recipes(query: &str) -> Vec<&'static Recipe> {
    let words = query_words(query);
    let mut scored: Vec<(i32, &Recipe)> = Vec::new();
    for r in RECIPES {
        let tags: Vec<String> = r.words().to_lowercase().split_whitespace().map(String::from).collect();
        let m = r.parsed();
        let rest = format!("{} {} {} {}", r.id, m.name, m.description, m.target).to_lowercase();
        let mut s = 0;
        for w in &words {
            let st = stem(w);
            if tags.iter().any(|t| t == w) {
                s += 8;
            } else if tags.iter().any(|t| stem(t) == st) {
                s += 6;
            }
            if rest.split(|c: char| !c.is_alphanumeric()).any(|t| t == w || stem(t) == st) {
                s += 2;
            }
        }
        if s > 0 {
            scored.push((s, r));
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.into_iter().map(|(_, r)| r).collect()
}

/// The guide's sections: (title, text).
pub fn topics() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for l in GUIDE.lines() {
        if let Some(t) = l.strip_prefix("## ") {
            out.push((t.trim().to_string(), String::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push_str(l);
            last.1.push('\n');
        }
    }
    out
}

pub fn topic(name: &str) -> Option<String> {
    let n = name.trim().to_lowercase();
    topics().into_iter().find(|(t, _)| t.to_lowercase() == n || t.to_lowercase().starts_with(&n)).map(|(t, b)| format!("## {t}\n{b}"))
}
