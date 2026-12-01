# Song v2: free tracks, and songs written as code

The plan behind this is in `docs/research/happy-remix-1.md` (why) and the makeover plan (what, in phases). This page
is the contract the phases build to:
- the model
- the change format
- how a change becomes a draft

Agents read the package's own page, `python/superjam/README.md`.

Phase 0 builds the package as a dry run: it checks a script and writes the change to a file. Nothing in the app reads
it yet.

## 1. Model

A song is still a list of **sections** played in an **order**. A repeat plays the same content. A section keeps its id,
bars, tempo, meter and chords.

What changes is that the song has free **tracks**:

| Field | Meaning |
|---|---|
| `id` | Stable, made by SuperJam (`t1`, `t2`, ...). Names can change, ids don't. |
| `name` | Free text, unique in the song |
| `role` | Optional hint: `drums`, `bass`, `guitar`, `keys`, `lead`, `voice` or `fx`. Generators, the key check and Balance read it. |
| `sound` | An instrument: a built-in name, `custom:<id>` (Faust), `kit:<id>` or `sampler:<id>`. Optional: a track with only audio clips has none. |
| `out` | `master` or a bus name |
| `level_db`, `pan`, `mute`, `solo` | As on today's mixer |
| `sends` | Bus name → dB |
| `fx` | The chain: library blocks, each with its slider and options. This is today's per-target chain, moved onto the track. |
| `duck` | Optional: `{by: track, depth, release}` |
| `parts` | Section id → list of clips |
| `curves` | Section id → list of curves |

**Buses** have a name, `fx`, `level_db`, `out` and sends. A bus with a reverb or delay is a return. A bus other tracks
`out` into is a group.

**Clips**, inside one track's section:

| Kind | Holds |
|---|---|
| `notes` | `[at, len, key, vel]` items. `key` is a MIDI number (pitched) or a row name of a kit (`"kick"`). An optional 5th item holds per-note extras: `{glide: ticks}` for now. |
| `gen` | A generator and its settings: `groove` (today's `DrumPart`), `bass` (`BassPart` with a style), `comp` (`NotePart` with a comp). **Freeze** turns it into a `notes` clip. |
| `audio` | `file`, `at`, `src_start_s`, `len_s`, `gain_db`, `fade_in_s`, `fade_out_s` (0 allowed), `semitones`, `played_bpm` (stretch to the section's tempo), `reverse`, `speed` (`[from, to]` for a tape stop or start), `loop` |

Every clip has an `id` that is unique in its track and section. Re-running a script gives the same ids, so diffs stay
small.

**Times** are ticks from the section's start, at 960 per quarter note:
- A clip or note may start up to one bar before 0 (a pickup), which plays at the end of whatever comes before.
- Sound rings past the section's end (a tail), and a note's own `len` may run past it.

**Curves** hold `param` and `points` `[tick, value, shape]`, where the shape (`step`, `lin` or `exp`) is how the
value moves to the next point. They are section-relative like clips. A ramp across sections is stored as one curve
per section. Parameters:

| Param | Moves |
|---|---|
| `level`, `pan` | The track's fader and pan |
| `send:<bus>` | A send level |
| `fx:<block>` | That block's slider |
| `fx:<block>.<option>` | One of its options |
| `sound:<control>` | A control of a Faust instrument (e.g. `sound:cutoff`). It's rendered into the notes, not run live. |

**Instruments** are key maps: zones of keys, each **pitched** (moved from a root) or **fixed** (played as recorded,
named rows). Kits are maps of fixed zones, samplers of pitched ones. A map may mix both kinds.

**Lineups** are the tracks a new song starts with: `band` (today's six lanes), `jazz`, `club` and `empty`.

**Migration from v1, on load:**
- The fixed lanes become tracks with the same names and roles.
- `DrumPart`, `BassPart` and `NotePart` become `gen` or `notes` clips.
- Takes become `audio` clips.
- `set_mix` levels become track levels.
- Chains move onto their tracks. The drum mic buses become the drum kit's outputs.

## 2. The change format

A change is one JSON object. The package builds it, and `apply_song_change` (phase 2) applies it.

```json
{
  "format": "superjam-change/1",
  "as": "remixer",
  "note": "first full pass",
  "script": "work/build.py",
  "song":   {"title": "Happy (Club Remix)", "key": "F# major", "style": "club", "ending": "ring",
             "order": ["intro", "verse-1", "build-1", "drop-1"]},
  "sections": [{"id": "drop-1", "bars": 24, "tempo": 169.37, "meter": [4, 4], "chords": "F#m D C#m C#m"}],
  "library": {
    "kits":        [{"id": "hits", "rows": {"kick": {"file": "sounds/kick.wav"}, "clap": {"file": "sounds/clap.wav", "gain_db": -2}}}],
    "samplers":    [{"id": "stab", "zones": [{"file": "sounds/stab-c4.wav", "root": 60, "lo": 36, "hi": 96}]}],
    "slices":      [{"id": "hook", "file": "audio/vocals.wav", "cuts": [[12.30, 12.71, "hap"], [12.71, 13.05, "py"]]}],
    "instruments": [{"id": "wobble", "faust": "import(\"stdfaust.lib\"); ...", "oneshot": false}]
  },
  "buses":  [{"name": "Reverb", "fx": [{"block": "plate", "slider": 0.4}], "level_db": 0, "out": "master"}],
  "tracks": [{
    "name": "Kick", "sound": "kit:hits", "role": "drums", "out": "master", "level_db": -3, "pan": 0,
    "fx": [{"block": "transient-shaper", "slider": 0.3}],
    "sends": {"Reverb": -24},
    "duck": null,
    "parts":  {"drop-1": [{"id": "main", "kind": "notes", "notes": [[0, 240, "kick", 110], [960, 240, "kick", 104]]}],
               "verse-1": []},
    "curves": {"build-1": [{"param": "fx:filter.cutoff", "points": [[0, 200, "exp"], [92160, 8000, "step"]]}]}
  }],
  "remove": {"tracks": [], "buses": [], "sections": []},
  "replace_all": false
}
```

- **Scope.** A change speaks only for what it names:
  - The song fields it gives.
  - The sections it lists.
  - The tracks and buses it lists. Their settings are set to what's given; fields left out keep their values.
  - Each (track, section) under `parts` or `curves`: its content becomes exactly the given list, so `[]` empties it.
  - Everything else is untouched.
  - `replace_all: true` makes the change the whole song: tracks, buses and sections it doesn't list are removed.
- **Library items** (`kits`, `samplers`, `slices`, `instruments`) are added to the project's library straight away,
  not as drafts. Using them in a track is what gets reviewed.
- **Names, not ids.** Tracks and buses are matched by name, and a new name makes a new track. Renaming is
  `{"name": "Kick", "rename": "Kick 2"}`.
- **Order of checks.** All of it is checked before anything is written: unknown sections, positions out of a section,
  unknown sounds or rows, keys out of an instrument's range, unknown blocks or options, missing files. Errors name the
  track, section and clip.

## 3. From change to draft

1. The change is applied to the song the agent last read (its **base**), making the agent's next draft version. One
   change is one version, so one undo.
2. The answer lists:
   - what changed, per track and section ("Kick drop-1: +96 notes")
   - warnings: key clashes, silence, a curve on an option that doesn't exist
   - **what it would undo of the person's edits** made since the base
3. The person reviews the draft as a tree:
   - song and sections
   - tracks
   - track × section
   - clips
   - notes and points

   They keep or drop any node. Nodes that undo the person's edits start unticked.
4. Re-running a script is just another change. It sets what it names, as a suggestion, and the review shows what would
   come back that the person had changed.

## 4. Phase 0: dry run

`python/superjam/` builds and checks the change but can't send it yet. `song.submit()` writes it to
`superjam-change.json` beside the script (or `$SJ_CHANGE_OUT`) and prints the per-track, per-section summary.
`song.render()` says rendering isn't there yet.

The paper test gives a fresh agent the remix brief and the package page only, and has it write a whole remix as a
script. Every place where it reaches for something the package doesn't have, or uses it wrongly, is fixed in the API
before phase 1.

## 5. Tools (MCP and `sj call`), shared by the window and the package

A track or bus is named by its name or its id. Sections are named by id. Every tool that changes the song makes one
version, a draft when called by an agent, as today.

| Tool | Arguments | Does |
|---|---|---|
| `get_tracks` | `section?` | The free tracks and buses as the JSON of section 1, plus `library` (kits with their rows, samplers) and `sections` (id, bars, tempo, meter, chords) and `order`. The package's `sj.open()` reads this. |
| `apply_song_change` | `change` (the object of section 2), or `file` (a path to it) | Applies it (section 3). Answers with the summary, warnings and what it would undo. |
| `add_track` | `name`, `sound?`, `role?`, `out?`, `level_db?`, `pan?`, `color?`, `after?` (a track) | Adds an empty track |
| `set_track` | `track`, then any of `name` (rename), `sound`, `role`, `out`, `level_db`, `pan`, `mute`, `solo`, `sends`, `fx`, `duck` (null removes), `color`, `index` (move) | Changes only what's given |
| `remove_track` | `track` | |
| `set_clip` | `track`, `section`, `clip` (id); for notes: `notes` (arrays) or `text` ("1.1 C4 1/4 90, ..."), `sound?`, `gain_db?`; for audio: `kind: "audio"` and the audio fields | Puts or replaces one clip |
| `remove_clip` | `track`, `section`, `clip` | |
| `set_curve` | `track` or `bus`, `section`, `param`, `points` (`[]` removes it) | |
| `add_bus` / `set_bus` / `remove_bus` | `name`, `fx?`, `level_db?`, `pan?`, `out?`, `mute?`, `duck?` | |
| `add_kit` | `id`, `rows` ({row: {file, ...}}) | Adds or replaces a kit in the project's library |
| `add_sampler` | `id`, `zones`, `release_s?`, `attack_s?`, `oneshot?` | |
| `list_sounds` | | Built-in instruments, custom instruments, built-in and project kits with their rows, samplers |
| `review_draft` | | The draft against the person's kept song as a tree: paths like `track:Kick`, `track:Kick/drop-1`, `track:Kick/drop-1/main`, `section:drop-1`, `song`, `bus:Reverb` with a one-line change each |
| `keep_draft` | `paths?` (none keeps all) | Keeps the chosen parts, drops the rest of the draft. Agents only when the person says so. |

`render_song` also answers per track: its loudness per section and its peak.
