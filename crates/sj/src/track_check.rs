//! Checks for free tracks and buses (`docs/song-v2.md`): sounds, kit rows, blocks and their options, buses, files,
//! positions inside sections and curve settings. Every track tool and `apply_song_change` runs them before writing.

use crate::ctx::Ctx;
use anyhow::{Result, anyhow, bail};
use song::model::{Section, Song, TPQ};
use song::tracks::{Bus, Clip, Curve, Fx, Key, KitDef, KitRow, Library, Note, Track, resolve_file};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Rows of the built-in acoustic kit.
pub const NAKED_ROWS: [&str; 20] = {
    let mut out = [""; 20];
    let mut i = 0;
    while i < 20 {
        out[i] = song::track_render::NAKED_ROWS[i].0;
        i += 1;
    }
    out
};
/// Rows of the built-in club kit when its `kit.json` is not found.
pub const CLUB_ROWS: [&str; 25] = [
    "kick", "kick-hard", "kick-sub", "clap", "snare", "snare-tight", "rim", "hat", "open-hat", "ride", "crash", "impact", "riser-2s", "riser-4s", "riser-8s", "downlifter", "noise-sweep", "siren", "air-horn", "reverse-cymbal", "snap", "shaker",
    "tom-lo", "tom-hi", "tom-mid",
];

/// Folders holding the kits that ship with SuperJam (`<dir>/<id>/kit.json`): the app bundle's Resources or the
/// repository's `assets/kits`.
pub fn kit_dirs() -> Vec<PathBuf> {
    let mut c: Vec<PathBuf> = vec![];
    if let Ok(d) = std::env::var("SJ_ASSETS") {
        c.push(PathBuf::from(d).join("kits"));
    }
    if let Some(exe) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        c.push(exe.join("../Resources/kits"));
        c.push(exe.join("../Resources/assets/kits"));
    }
    c.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/kits"));
    c.into_iter().filter(|p| p.is_dir()).collect()
}

/// The kits that ship with SuperJam (rows only matter here; their files are found by the renderer).
/// Checks a ready-made block's option value from a change: a choice is its number (0, 1, ...), a knob stays in its
/// range. Without this a slope of 24 would quietly become the last choice. Blocks made in the project pass as they are.
pub fn option_value(block: &str, opt: &str, v: f32) -> Result<()> {
    let Some(o) = crate::guide::recipe(block).and_then(|r| r.parsed().options.into_iter().find(|o| o.id == opt)) else { return Ok(()) };
    if !o.choices.is_empty() {
        if v.fract() != 0.0 || v < 0.0 || v as usize >= o.choices.len() {
            let list: Vec<String> = o.choices.iter().enumerate().map(|(i, c)| format!("{i} = {c}")).collect();
            bail!("block {block}: option {opt} is a choice by its number: {} (got {v})", list.join(", "));
        }
    } else if let (Some(lo), Some(hi)) = (o.min, o.max) {
        if !(lo..=hi).contains(&v) {
            bail!("block {block}: option {opt} runs from {lo} to {hi}{} (got {v})", if o.unit.is_empty() { String::new() } else { format!(" {}", o.unit) });
        }
    }
    Ok(())
}

pub fn builtin_kits() -> Vec<KitDef> {
    let rows = |names: &[&str]| names.iter().map(|r| (r.to_string(), KitRow { file: String::new(), vel_amount: 1.0, ..Default::default() })).collect::<BTreeMap<_, _>>();
    let mut out = vec![KitDef { id: "naked-drums".into(), rows: rows(&NAKED_ROWS) }];
    for d in kit_dirs() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut ids: Vec<String> = rd.flatten().filter_map(|e| e.file_name().to_str().map(String::from)).collect();
        ids.sort();
        for id in ids {
            if out.iter().any(|k| k.id == id) {
                continue;
            }
            if let Some(mut k) = std::fs::read(d.join(&id).join("kit.json")).ok().and_then(|b| serde_json::from_slice::<KitDef>(&b).ok()) {
                k.id = id;
                out.push(k);
            }
        }
    }
    if !out.iter().any(|k| k.id == "club") {
        out.push(KitDef { id: "club".into(), rows: rows(&CLUB_ROWS) });
    }
    out
}

/// What a sound name stands for.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// No sound: a track with only audio clips.
    None,
    /// Notes by pitch (built-in or project instruments, samplers); with its range when known.
    Pitched(Option<[u8; 2]>),
    /// Notes by row name.
    Kit(BTreeSet<String>),
}

pub struct Checker {
    pub dir: PathBuf,
    pub lib: Library,
    builtin: Vec<KitDef>,
    /// Project block id -> its option ids.
    blocks: BTreeMap<String, Vec<String>>,
    /// Project blocks whose slider runs from -1 to 1.
    bipolar: std::collections::BTreeSet<String>,
    pub warnings: Vec<String>,
}

fn here(t: &str, sec: Option<&str>, clip: Option<&str>) -> String {
    let mut s = format!("track {t}");
    if let Some(x) = sec {
        s.push_str(&format!(", section {x}"));
    }
    if let Some(c) = clip {
        s.push_str(&format!(", clip {c}"));
    }
    s
}

impl Checker {
    pub fn new(ctx: &Ctx, lib: Library) -> Checker {
        let mut blocks = BTreeMap::new();
        let mut bipolar = std::collections::BTreeSet::new();
        if let Ok(st) = ctx.session.load() {
            for (id, e) in &st.blocks {
                let m = std::fs::read_to_string(ctx.session.block_dir(id, e.versions).join("manifest.json"))
                    .ok()
                    .and_then(|t| serde_json::from_str::<pedal::manifest::Manifest>(&t).ok());
                if m.as_ref().map(|m| m.slider.bipolar).unwrap_or(false) {
                    bipolar.insert(id.clone());
                }
                blocks.insert(id.clone(), m.map(|m| m.options.into_iter().map(|o| o.id).collect()).unwrap_or_default());
            }
        }
        Checker { dir: ctx.session.dir.clone(), lib, builtin: builtin_kits(), blocks, bipolar, warnings: vec![] }
    }

    /// The lowest slider value of a block: -1 for two-way blocks (like weight: lighter..heavier), else 0.
    pub fn slider_min(&self, id: &str) -> f32 {
        let two_way = crate::guide::recipe(id).map(|r| r.parsed().slider.bipolar).unwrap_or(false) || self.bipolar.contains(id);
        if two_way { -1.0 } else { 0.0 }
    }

    pub fn kit(&self, id: &str) -> Option<&KitDef> {
        self.lib.kits.get(id).or_else(|| self.builtin.iter().find(|k| k.id == id))
    }

    pub fn builtin(&self) -> &[KitDef] {
        &self.builtin
    }

    /// What a sound name plays, or why it isn't one.
    pub fn kind(&self, sound: &str) -> Result<Kind> {
        let s = sound.trim();
        if s.is_empty() {
            return Ok(Kind::None);
        }
        if song::library::is_lib(s) {
            let (e, d) = song::library::resolve(s)?;
            return Ok(match d {
                song::library::Def::Kit(k) => Kind::Kit(k.rows.keys().cloned().collect()),
                song::library::Def::Sampler(sm) => {
                    let lo = sm.zones.iter().map(|z| z.lo).min().unwrap_or(0);
                    let hi = sm.zones.iter().map(|z| z.hi).max().unwrap_or(127);
                    Kind::Pitched(Some([lo, hi]))
                }
                song::library::Def::Instrument(_) => Kind::Pitched(e.range),
            });
        }
        if let Some(id) = s.strip_prefix("kit:") {
            return match self.kit(id) {
                Some(k) => Ok(Kind::Kit(k.rows.keys().cloned().collect())),
                None => {
                    let mut ids: Vec<String> = self.builtin.iter().map(|k| k.id.clone()).collect();
                    ids.extend(self.lib.kits.keys().cloned());
                    bail!("no kit '{id}'. Kits: {}. Add one with add_kit", ids.join(", "))
                }
            };
        }
        if let Some(id) = s.strip_prefix("sampler:") {
            return match self.lib.samplers.get(id) {
                Some(sm) => {
                    let lo = sm.zones.iter().map(|z| z.lo).min().unwrap_or(0);
                    let hi = sm.zones.iter().map(|z| z.hi).max().unwrap_or(127);
                    Ok(Kind::Pitched(Some([lo, hi])))
                }
                None => bail!("no sampler '{id}'. {}Add one with add_sampler", if self.lib.samplers.is_empty() { "There are none yet. ".to_string() } else { format!("Samplers: {}. ", self.lib.samplers.keys().cloned().collect::<Vec<_>>().join(", ")) }),
            };
        }
        if let Some(id) = s.strip_prefix(inst::faust::PREFIX) {
            return match inst::faust::entry(&self.dir, id) {
                Some(e) => Ok(Kind::Pitched(Some(e.manifest.range))),
                None => bail!("no instrument '{s}' in this project. Make one with create_instrument, or see list_sounds"),
            };
        }
        if inst::list().iter().any(|(n, _)| n == s) || inst::load(s).is_ok() {
            return Ok(Kind::Pitched(None));
        }
        let mut names: Vec<String> = inst::list().into_iter().map(|(n, _)| n).collect();
        names.extend(inst::faust::entries(&self.dir).into_iter().map(|e| format!("{}{}", inst::faust::PREFIX, e.manifest.id)));
        names.extend(self.builtin.iter().map(|k| format!("kit:{}", k.id)));
        names.extend(self.lib.kits.keys().map(|k| format!("kit:{k}")));
        names.extend(self.lib.samplers.keys().map(|k| format!("sampler:{k}")));
        let near = close(s, &names);
        bail!(
            "no sound '{s}'.{} Sounds: {}. list_sounds says what each is; search_sounds finds more in the shared library (lib:<name>)",
            if near.is_empty() { String::new() } else { format!(" Close: {}.", near.join(", ")) },
            names.join(", ")
        )
    }

    /// The controls a curve can move on a sound (None: not known here, so not checked).
    pub fn controls(&self, sound: &str) -> Option<Vec<inst::Control>> {
        if sound.starts_with("sampler:") || sound.starts_with("kit:") {
            return Some(vec![]);
        }
        if sound.starts_with(inst::faust::PREFIX) {
            return None;
        }
        if song::library::is_lib(sound) {
            return song::library::controls(sound).ok();
        }
        inst::load(sound).ok().map(|i| i.controls())
    }

    /// The option ids of a block, or why there is no such block.
    pub fn block(&self, id: &str) -> Result<Vec<String>> {
        if let Some(r) = crate::guide::recipe(id) {
            return Ok(r.parsed().options.into_iter().map(|o| o.id).collect());
        }
        if let Some(o) = self.blocks.get(id) {
            return Ok(o.clone());
        }
        let mut names: Vec<String> = crate::guide::RECIPES.iter().map(|r| r.id.to_string()).collect();
        names.extend(self.blocks.keys().cloned());
        let near = crate::guide::search_recipes(id).into_iter().take(3).map(|r| r.id).collect::<Vec<_>>();
        bail!("no block '{id}'.{} Blocks: {}", if near.is_empty() { String::new() } else { format!(" Close: {}.", near.join(", ")) }, names.join(", "))
    }

    fn file(&self, f: &str) -> Result<()> {
        if f.trim().is_empty() {
            bail!("a file is missing its path");
        }
        let p = resolve_file(Some(&self.dir), f);
        if !p.is_file() && f.starts_with(song::library::STORE) {
            bail!("'{f}' is not in the sound library's store ({}), so it plays nothing. Bring the file in again by its path", p.display());
        }
        if !p.is_file() {
            bail!("file '{f}' is not there ({}). Paths are absolute or from the project folder", p.display());
        }
        Ok(())
    }

    pub fn check_kit(&self, k: &KitDef) -> Result<()> {
        if k.id.trim().is_empty() || k.id.contains(':') {
            bail!("a kit needs an id without ':' like \"hits\"");
        }
        if k.rows.is_empty() {
            bail!("kit {} has no rows. Rows look like {{\"kick\": {{\"file\": \"sounds/kick.wav\"}}}}", k.id);
        }
        for (name, r) in &k.rows {
            for f in std::iter::once(&r.file).chain(r.alt.iter()) {
                self.file(f).map_err(|e| anyhow!("kit {}, row {name}: {e}", k.id))?;
            }
        }
        Ok(())
    }

    pub fn check_sampler(&self, s: &song::tracks::SamplerDef) -> Result<()> {
        if s.id.trim().is_empty() || s.id.contains(':') {
            bail!("a sampler needs an id without ':' like \"stab\"");
        }
        if s.zones.is_empty() {
            bail!("sampler {} has no zones. A zone looks like {{\"file\": \"sounds/stab-c4.wav\", \"root\": 60}}", s.id);
        }
        for (i, z) in s.zones.iter().enumerate() {
            self.file(&z.file).map_err(|e| anyhow!("sampler {}, zone {}: {e}", s.id, i + 1))?;
            if z.lo > z.hi || z.vel_lo > z.vel_hi {
                bail!("sampler {}, zone {}: lo is above hi", s.id, i + 1);
            }
        }
        Ok(())
    }

    fn check_fx(&self, owner: &str, fx: &[Fx]) -> Result<BTreeMap<String, (Vec<String>, f32)>> {
        let mut labels = BTreeMap::new();
        for f in fx {
            let opts = self.block(&f.block).map_err(|e| anyhow!("{owner}: {e}"))?;
            for k in f.options.keys() {
                if !opts.contains(k) {
                    bail!("{owner}: block {} has no option '{k}'.{}", f.block, if opts.is_empty() { " It has no options".to_string() } else { format!(" Options: {}", opts.join(", ")) });
                }
                option_value(&f.block, k, f.options[k]).map_err(|e| anyhow!("{owner}: {e}"))?;
            }
            let lo = self.slider_min(&f.block);
            if let Some(s) = f.slider {
                if !(lo..=1.0).contains(&s) {
                    bail!("{owner}: the slider of {} runs from {lo} to 1 (got {s})", f.label());
                }
            }
            if labels.insert(f.label().to_string(), (opts, lo)).is_some() {
                bail!("{owner}: two blocks are called {}. Give one a \"name\" so curves can tell them apart", f.label());
            }
        }
        Ok(labels)
    }

    fn check_curve(&self, owner: &str, c: &Curve, fx: &BTreeMap<String, (Vec<String>, f32)>, song: &Song, sec: &Section, sound: Option<&str>) -> Result<()> {
        let p = c.param.as_str();
        // Every value the curve can take: its points and the lows and highs of its wobbles.
        let vals: Vec<f32> = c.points.iter().map(|x| x.value).chain(c.lfos.iter().flat_map(|l| [l.lo, l.hi])).collect();
        let ok = if p == "level" || p == "pan" {
            if p == "pan" && vals.iter().any(|x| !(-1.0..=1.0).contains(x)) {
                bail!("{owner}: pan runs from -1 (left) to 1 (right)");
            }
            if p == "level" && vals.iter().any(|x| !(-96.0..=24.0).contains(x)) {
                bail!("{owner}: a level curve is dB up or down from the track's own level (0 = as set, -6 = 6 dB quieter), from -96 to +24");
            }
            true
        } else if let Some(b) = p.strip_prefix("send:") {
            if !song.buses.iter().any(|x| x.name == b) {
                bail!("{owner}: curve {p} names bus '{b}', which is not there. Add it with add_bus");
            }
            true
        } else if let Some(rest) = p.strip_prefix("fx:") {
            let (name, opt) = match rest.split_once('.') {
                Some((n, o)) => (n, Some(o)),
                None => (rest, None),
            };
            let Some((opts, lo)) = fx.get(name) else {
                bail!("{owner}: curve {p} names block '{name}', which is not on it.{}", if fx.is_empty() { " It has no blocks".to_string() } else { format!(" Blocks: {}", fx.keys().cloned().collect::<Vec<_>>().join(", ")) })
            };
            if let Some(o) = opt {
                if !opts.contains(&o.to_string()) {
                    bail!("{owner}: block {name} has no option '{o}'.{}", if opts.is_empty() { " It has no options".to_string() } else { format!(" Options: {}", opts.join(", ")) });
                }
            } else if vals.iter().any(|x| !(*lo..=1.0).contains(x)) {
                bail!("{owner}: curve {p} moves the slider, which runs from {lo} to 1");
            }
            true
        } else if let Some(ctl) = p.strip_prefix("sound:") {
            let Some(name) = sound else { bail!("{owner}: curve {p} needs an instrument on the track") };
            if let Some(cs) = self.controls(name) {
                let Some(k) = cs.iter().find(|k| k.name == ctl) else {
                    bail!(
                        "{owner}: {name} has no control '{ctl}'. {}",
                        if cs.is_empty() { "It has none a curve can move".to_string() } else { format!("Controls: {}", cs.iter().map(|k| k.name.as_str()).collect::<Vec<_>>().join(", ")) }
                    )
                };
                if let Some(x) = vals.iter().find(|x| !(k.min..=k.max).contains(*x)) {
                    bail!("{owner}: {name}'s {ctl} runs from {} to {} (got {})", k.min, k.max, x);
                }
            }
            !ctl.trim().is_empty()
        } else {
            false
        };
        if !ok {
            bail!("{owner}: '{p}' is not a curve setting. Use level, pan, send:<bus>, fx:<block>, fx:<block>.<option> or sound:<control>");
        }
        if c.points.is_empty() && c.lfos.is_empty() {
            bail!("{owner}: curve {p} has no points (give [] in set_curve to remove it)");
        }
        let lo = -(sec.bar_ticks() as i64);
        for l in &c.lfos {
            if l.every <= 0 {
                bail!("{owner}: a wobble on curve {p} needs a cycle length above 0 (every, in ticks: {} is a beat)", song::model::TPQ);
            }
            if l.from >= l.to {
                bail!("{owner}: a wobble on curve {p} starts at tick {} and must end after it (to {})", l.from, l.to);
            }
            if l.from < lo || l.to > sec.ticks() as i64 {
                bail!("{owner}: a wobble on curve {p} runs from {} to {}, outside the section (0 to {})", l.from, l.to, sec.ticks());
            }
            if !(0.0..=1.0).contains(&l.phase) {
                bail!("{owner}: a wobble's phase on curve {p} runs from 0 to 1 (got {})", l.phase);
            }
        }
        for w in c.points.windows(2) {
            if w[1].at < w[0].at {
                bail!("{owner}: the points of curve {p} go in order of time");
            }
        }
        for x in &c.points {
            if x.at < lo || x.at > sec.ticks() as i64 {
                bail!("{owner}: curve {p} has a point at tick {}, outside the section (0 to {})", x.at, sec.ticks());
            }
        }
        Ok(())
    }

    fn check_notes(&self, owner: &str, notes: &[Note], kind: &Kind, sec: &Section) -> Result<()> {
        let lo = -(sec.bar_ticks() as i64);
        let hi = sec.ticks() as i64;
        let mut out_of_range = 0;
        for n in notes {
            if n.at < lo || n.at >= hi {
                bail!("{owner}: a note at {} is outside the section ({} bars; at most one bar before it)", tick_pos(n.at, sec), sec.bars);
            }
            if n.len < 1 {
                bail!("{owner}: a note at {} has no length", tick_pos(n.at, sec));
            }
            match (kind, &n.key) {
                (Kind::None, _) => bail!("{owner}: the track has no sound to play notes with. Set its sound (list_sounds) or the clip's sound"),
                (Kind::Kit(rows), Key::Row(r)) => {
                    if !rows.contains(r) {
                        bail!("{owner}: the kit has no row '{r}'. Rows: {}", rows.iter().cloned().collect::<Vec<_>>().join(", "));
                    }
                }
                (Kind::Kit(_), Key::Pitch(p)) => bail!("{owner}: a kit plays rows like \"kick\", not pitches ({} at {})", song::theory::key_name(*p), tick_pos(n.at, sec)),
                (Kind::Pitched(_), Key::Row(r)) => bail!("{owner}: '{r}' is not a note. Pitched sounds take names like C4 or MIDI numbers"),
                (Kind::Pitched(range), Key::Pitch(p)) => {
                    if let Some([a, b]) = range {
                        if p < a || p > b {
                            out_of_range += 1;
                        }
                    }
                }
            }
        }
        if out_of_range > 0 {
            if let Kind::Pitched(Some([a, b])) = kind {
                bail!("{owner}: {out_of_range} notes are outside the instrument's range ({} to {})", song::theory::key_name(*a), song::theory::key_name(*b));
            }
        }
        Ok(())
    }

    /// Every check on one track as it would stand in `song`. All problems are gathered, one per line.
    pub fn check_track(&mut self, song: &Song, t: &Track) -> Result<()> {
        let mut errs: Vec<String> = vec![];
        let me = here(&t.name, None, None);
        if t.name.trim().is_empty() {
            bail!("a track needs a name");
        }
        if song.tracks.iter().filter(|x| x.name == t.name).count() > 1 {
            errs.push(format!("two tracks are called {}. Names are unique", t.name));
        }
        let kind = match self.kind(&t.sound) {
            Ok(k) => Some(k),
            Err(e) => {
                errs.push(format!("{me}: {e}"));
                None
            }
        };
        if t.out != "master" && !song.buses.iter().any(|b| b.name == t.out) {
            errs.push(format!("{me}: out is '{}', which is not a bus. Use master or add the bus with add_bus", t.out));
        }
        for b in t.sends.keys() {
            if !song.buses.iter().any(|x| &x.name == b) {
                errs.push(format!("{me}: it sends to '{b}', which is not a bus. Add it with add_bus"));
            }
        }
        if !(-60.0..=12.0).contains(&t.level_db) {
            errs.push(format!("{me}: level_db runs from -60 to +12 dB (got {})", t.level_db));
        }
        if !(-1.0..=1.0).contains(&t.pan) {
            errs.push(format!("{me}: pan runs from -1 (left) to 1 (right)"));
        }
        if !t.role.is_empty() && !song::tracks::ROLES.contains(&t.role.as_str()) {
            self.warnings.push(format!("{me}: role '{}' is not one of {}", t.role, song::tracks::ROLES.join(", ")));
        }
        if let Some(d) = &t.duck {
            if d.by == t.name || d.by == t.id {
                errs.push(format!("{me}: a track cannot duck under itself"));
            } else if !song.tracks.iter().any(|x| x.name == d.by || x.id == d.by) {
                errs.push(format!("{me}: it ducks under '{}', which is not a track", d.by));
            }
            if !(0.0..=1.0).contains(&d.depth) {
                errs.push(format!("{me}: duck depth runs from 0 to 1"));
            }
        }
        let fx = match self.check_fx(&me, &t.fx) {
            Ok(f) => Some(f),
            Err(e) => {
                errs.push(e.to_string());
                None
            }
        };
        for (sid, clips) in &t.parts {
            let Some(sec) = song.section(sid) else {
                errs.push(format!("{me}: there is no section '{sid}'. Sections: {}", sec_ids(song)));
                continue;
            };
            let mut ids = BTreeSet::new();
            for c in clips {
                let at = here(&t.name, Some(sid), Some(c.id()));
                if c.id().trim().is_empty() {
                    errs.push(format!("{}: a clip needs an id like \"main\"", here(&t.name, Some(sid), None)));
                    continue;
                }
                if !ids.insert(c.id().to_string()) {
                    errs.push(format!("{at}: two clips have this id"));
                }
                let r: Result<()> = (|| {
                    match c {
                        Clip::Notes(n) => {
                            let k = if n.sound.is_empty() {
                                match &kind {
                                    Some(k) => k.clone(),
                                    None => return Ok(()),
                                }
                            } else {
                                self.kind(&n.sound).map_err(|e| anyhow!("{at}: {e}"))?
                            };
                            self.check_notes(&at, &n.notes, &k, sec)?;
                        }
                        Clip::Audio(a) => {
                            self.file(&a.file).map_err(|e| anyhow!("{at}: {e}"))?;
                            if a.at < -(sec.bar_ticks() as i64) || a.at >= sec.ticks() as i64 {
                                bail!("{at}: it starts at {}, outside the section", tick_pos(a.at, sec));
                            }
                            if a.len_s.is_some_and(|l| l <= 0.0) || a.src_start_s < 0.0 {
                                bail!("{at}: src_start_s is 0 or more and len_s more than 0");
                            }
                        }
                    }
                    Ok(())
                })();
                if let Err(e) = r {
                    errs.push(e.to_string());
                }
                if let Clip::Audio(a) = c {
                    if a.made_by.is_empty() && a.file.contains("render") {
                        self.warnings.push(format!("{at}: baked audio without made_by; say how it was made so it can be made again"));
                    }
                }
            }
        }
        for (sid, curves) in &t.curves {
            let Some(sec) = song.section(sid) else {
                errs.push(format!("{me}: there is no section '{sid}'. Sections: {}", sec_ids(song)));
                continue;
            };
            let mut seen = BTreeSet::new();
            for c in curves {
                let at = format!("{}, curve {}", here(&t.name, Some(sid), None), c.param);
                if !seen.insert(c.param.clone()) {
                    errs.push(format!("{at}: two curves move the same setting"));
                    continue;
                }
                let Some(fx) = &fx else { continue };
                let Some(kind) = &kind else { continue };
                if let Err(e) = self.check_curve(&at, c, fx, song, sec, if matches!(kind, Kind::None | Kind::Kit(_)) { None } else { Some(t.sound.as_str()) }) {
                    errs.push(e.to_string());
                }
            }
        }
        gathered(errs)
    }

    pub fn check_bus(&mut self, song: &Song, b: &Bus) -> Result<()> {
        let mut errs: Vec<String> = vec![];
        let me = format!("bus {}", b.name);
        if b.name.trim().is_empty() || b.name == "master" {
            bail!("a bus needs a name other than master");
        }
        if song.buses.iter().filter(|x| x.name == b.name).count() > 1 {
            errs.push(format!("two buses are called {}", b.name));
        }
        if b.out != "master" {
            // Follow outs: they must reach master without a loop.
            let mut at = b.out.clone();
            let mut seen = BTreeSet::from([b.name.clone()]);
            while at != "master" {
                if !seen.insert(at.clone()) {
                    errs.push(format!("{me}: its out goes round in a loop back to {at}"));
                    break;
                }
                let Some(n) = song.buses.iter().find(|x| x.name == at) else {
                    errs.push(format!("{me}: out is '{at}', which is not a bus"));
                    break;
                };
                at = n.out.clone();
            }
        }
        if let Some(d) = &b.duck {
            if !song.tracks.iter().any(|x| x.name == d.by || x.id == d.by) {
                errs.push(format!("{me}: it ducks under '{}', which is not a track", d.by));
            }
        }
        let fx = match self.check_fx(&me, &b.fx) {
            Ok(f) => f,
            Err(e) => {
                errs.push(e.to_string());
                return gathered(errs);
            }
        };
        for (sid, curves) in &b.curves {
            let Some(sec) = song.section(sid) else {
                errs.push(format!("{me}: there is no section '{sid}'"));
                continue;
            };
            for c in curves {
                if c.param.starts_with("send:") || c.param.starts_with("sound:") {
                    errs.push(format!("{me}: a bus curve moves level, pan, fx:<block> or fx:<block>.<option>"));
                } else if let Err(e) = self.check_curve(&format!("{me}, section {sid}, curve {}", c.param), c, &fx, song, sec, None) {
                    errs.push(e.to_string());
                }
            }
        }
        gathered(errs)
    }

    /// Checks the whole song's tracks and buses (`only`: just these track and bus names). Every problem is named,
    /// one per line, so a script can fix them all in one round.
    pub fn check_song(&mut self, song: &Song, only: Option<&BTreeSet<String>>) -> Result<()> {
        let pick = |n: &str| only.is_none_or(|o| o.contains(n));
        let mut errs = vec![];
        for b in &song.buses {
            if pick(&b.name) {
                if let Err(e) = self.check_bus(song, b) {
                    errs.push(e.to_string());
                }
            }
        }
        for t in &song.tracks {
            if pick(&t.name) {
                if let Err(e) = self.check_track(song, t) {
                    errs.push(e.to_string());
                }
            }
        }
        gathered(errs)
    }
}

/// One error naming every problem, or Ok when there are none.
pub fn gathered(errs: Vec<String>) -> Result<()> {
    match errs.len() {
        0 => Ok(()),
        1 => Err(anyhow!("{}", errs[0])),
        _ => {
            let n = errs.iter().map(|e| e.lines().count()).sum::<usize>();
            Err(anyhow!("{n} problems, nothing was changed:\n{}", errs.join("\n")))
        }
    }
}

/// Names close to `want`: sharing a part, or a few letters apart.
pub fn close(want: &str, names: &[String]) -> Vec<String> {
    let w = want.to_lowercase();
    let bare = |n: &str| n.split(':').next_back().unwrap_or(n).to_lowercase();
    let mut out: Vec<(usize, String)> = names
        .iter()
        .filter_map(|n| {
            let b = bare(n);
            let d = edits(&w, &b);
            let near = d <= 2.max(w.len() / 4) || (w.len() >= 3 && (b.contains(&w) || w.contains(&b)));
            near.then(|| (d, n.clone()))
        })
        .collect();
    out.sort();
    out.into_iter().take(3).map(|x| x.1).collect()
}

fn edits(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let cur = row[j + 1];
            row[j + 1] = (prev + (ca != b[j]) as usize).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

pub fn sec_ids(song: &Song) -> String {
    if song.sections.is_empty() { "none yet".into() } else { song.sections.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(", ") }
}

/// A tick as "bar.beat" (bars from 1; a pickup shows as bar 0).
pub fn tick_pos(at: i64, sec: &Section) -> String {
    if at >= 0 {
        song::model::pos_text(at as u64, sec)
    } else {
        let b = sec.bar_ticks() as i64;
        let p = song::model::pos_text((at + b) as u64, sec);
        format!("0{}", &p[p.find('.').unwrap_or(0)..])
    }
}

fn parse_len(s: &str) -> Option<i64> {
    if let Some(t) = s.strip_suffix("tk") {
        return t.parse::<i64>().ok().filter(|v| *v > 0);
    }
    let (s, n, d) = if let Some(x) = s.strip_suffix('.') {
        (x, 3, 2)
    } else if let Some(x) = s.strip_suffix('t') {
        (x, 2, 3)
    } else {
        (s, 1, 1)
    };
    let whole = (TPQ * 4) as i64;
    let v = match s.split_once('/') {
        Some((a, b)) => whole * a.parse::<i64>().ok()? / b.parse::<i64>().ok().filter(|d| *d > 0)?,
        None => whole * s.parse::<i64>().ok()?,
    };
    (v > 0).then_some(v * n / d)
}

/// Notes written as text: "BAR.BEAT[.16TH] KEY [LENGTH [VELOCITY]]", separated by commas, ';' or new lines. Bars and
/// beats count from 1 (bar 0 is the pickup bar before the section). KEY is a note name (C4, F#3), a MIDI number, a
/// kit row (kick) for kits, '+' joins several.
pub fn parse_text(text: &str, sec: &Section, kit: bool) -> Result<Vec<Note>> {
    let mut out = Vec::new();
    for item in text.split([',', ';', '\n']) {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let w: Vec<&str> = item.split_whitespace().collect();
        if w.len() < 2 || w.len() > 4 {
            bail!("'{item}': a note is 'BAR.BEAT[.16TH] KEY [LENGTH [VELOCITY]]', like '1.1 C4 1/4 90' or '2.3 kick 1/16 110'");
        }
        let pos: Vec<&str> = w[0].split('.').collect();
        if pos.len() < 2 || pos.len() > 3 {
            bail!("'{item}': the position is BAR.BEAT or BAR.BEAT.16TH, like 2.3 or 2.3.3");
        }
        let num = |s: &str, what: &str| -> Result<i64> { s.parse::<i64>().map_err(|_| anyhow!("'{item}': {what} '{s}' is not a whole number")) };
        let (bar, beat) = (num(pos[0], "bar")?, num(pos[1], "beat")?);
        let six = if pos.len() == 3 { num(pos[2], "sixteenth")? } else { 1 };
        let q = (TPQ / 4) as i64;
        if bar < 0 || bar > sec.bars as i64 || beat < 1 || beat > sec.meter[0] as i64 || six < 1 || (six - 1) * q >= sec.beat_ticks() as i64 {
            bail!("'{item}': position out of the section (bars 1-{} and 0 for a pickup, beats 1-{}, sixteenths 1-{})", sec.bars, sec.meter[0], sec.beat_ticks() as i64 / q);
        }
        let at = (bar - 1) * sec.bar_ticks() as i64 + (beat - 1) * sec.beat_ticks() as i64 + (six - 1) * q;
        let len = match w.get(2) {
            Some(l) => parse_len(l).ok_or_else(|| anyhow!("'{item}': length '{l}' should be like 1/4, 1/8, 1/16, 1/2, 1, 1/8t, 1/4. or 120tk"))?,
            None => TPQ as i64 / 4,
        };
        let vel = match w.get(3) {
            Some(v) => v.parse::<u8>().map_err(|_| anyhow!("'{item}': velocity is 1 to 127"))?.clamp(1, 127),
            None => 100,
        };
        for k in w[1].split('+') {
            let key = if let Ok(n) = k.parse::<u8>() {
                Key::Pitch(n.min(127))
            } else if kit || !k.starts_with(|c: char| c.is_ascii_uppercase()) {
                Key::Row(k.to_string())
            } else {
                Key::Pitch(song::theory::parse_key(k).map_err(|e| anyhow!("'{item}': {e}"))?)
            };
            out.push(Note { at, len, key, vel, glide: 0 });
        }
    }
    out.sort_by(|a, b| (a.at, &a.key).cmp(&(b.at, &b.key)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_notes_take_rows_names_and_pickups() {
        let sec = Section::new("a");
        let n = parse_text("1.1 kick 1/16 110, 0.4 snare; 2.3.3 hat", &sec, true).unwrap();
        assert_eq!(n.len(), 3);
        assert_eq!(n[0].at, -960);
        assert_eq!(n[2].at, 3840 + 1920 + 480);
        let p = parse_text("1.1 C4+E4 1/4 90", &sec, false).unwrap();
        assert_eq!(p[0].key, Key::Pitch(60));
        assert_eq!(p[0].len, 960);
        assert!(parse_text("9.1 C4", &sec, false).is_err());
        assert_eq!(tick_pos(-960, &sec), "0.4");
    }
}
