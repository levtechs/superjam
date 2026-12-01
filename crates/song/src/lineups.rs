//! Lineups: ready sets of free tracks to start a song from ("+ Track" in the window, `add_lineup` for an
//! agent). Each track is (name, role, sound); the sounds are the built-in instruments and kits.

#[derive(Clone, Debug, PartialEq)]
pub struct Lineup {
    pub id: &'static str,
    pub name: &'static str,
    /// (name, role, sound) per track, in the order they are added.
    pub tracks: Vec<(&'static str, &'static str, &'static str)>,
}

pub fn lineups() -> Vec<Lineup> {
    vec![
        Lineup {
            id: "band",
            name: "Band",
            tracks: vec![
                ("Drums", "drums", "kit:naked-drums"),
                ("Bass", "bass", "bass"),
                ("Guitar", "guitar", "guitar"),
                ("Keys", "keys", "keys"),
                ("Lead", "lead", "lead"),
                ("Voice", "voice", "voice"),
            ],
        },
        Lineup {
            id: "club",
            name: "Club",
            tracks: vec![
                ("Kick", "drums", "kit:club"),
                ("Clap", "drums", "kit:club"),
                ("Hats", "drums", "kit:club"),
                ("Perc", "drums", "kit:club"),
                ("Sub", "bass", "sub"),
                ("Bass", "bass", "reese"),
                ("Lead", "lead", "supersaw"),
                ("Pad", "keys", "pad"),
                ("Chords", "keys", "pluck"),
                ("FX", "fx", "kit:club"),
                ("Vocal chops", "voice", "voice"),
            ],
        },
        Lineup {
            id: "jazz",
            name: "Jazz",
            tracks: vec![
                ("Drums", "drums", "kit:naked-drums"),
                ("Bass", "bass", "bass"),
                ("Piano", "keys", "fm-piano"),
                ("Sax", "lead", "sax"),
                ("Trumpet", "lead", "trumpet"),
                ("Guitar", "guitar", "nylon-guitar"),
            ],
        },
        Lineup {
            id: "hip-hop",
            name: "Hip-hop",
            tracks: vec![
                ("Kick", "drums", "kit:club"),
                ("Snare", "drums", "kit:club"),
                ("Hats", "drums", "kit:club"),
                ("808", "bass", "sub"),
                ("Keys", "keys", "keys"),
                ("Pad", "keys", "pad"),
                ("Vox", "voice", "voice"),
            ],
        },
    ]
}

/// A lineup by its id or its name, in any case.
pub fn find(id: &str) -> Option<Lineup> {
    let id = id.trim();
    lineups().into_iter().find(|l| l.id.eq_ignore_ascii_case(id) || l.name.eq_ignore_ascii_case(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lineups_are_whole() {
        let all = lineups();
        assert_eq!(all.iter().map(|l| l.id).collect::<Vec<_>>(), vec!["band", "club", "jazz", "hip-hop"]);
        for l in &all {
            let mut names: Vec<&str> = l.tracks.iter().map(|t| t.0).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), l.tracks.len(), "{}: names repeat", l.id);
            for (_, role, sound) in &l.tracks {
                assert!(crate::tracks::ROLES.contains(role), "{}: role {role}", l.id);
                assert!(!sound.is_empty());
            }
        }
        assert_eq!(find("Hip-Hop").unwrap().id, "hip-hop");
        assert!(find("polka").is_none());
    }
}
