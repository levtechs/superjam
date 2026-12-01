# Parity: window and tools

Everything a person can do in the window should be doable by an agent through tools, and the other way round.
Audit of 2026-12-01 (makeover night). Read from `app/src/builder.rs` (`Job`), `app/src/ui.rs`, `app/src/ui/*.rs`
and `crates/sj/src/tools.rs`. Most window actions already run a tool as `human` (`Job::Call`), so they are the
same code path; the rows that matter are the ones marked as a gap.

## Window action -> tool

| Window (where) | How the window does it | Tool for an agent | State |
|---|---|---|---|
| Blocks: slider, option, move, remove, keep/discard (ui.rs) | `set_slider`, `set_option`, `move_block`, `remove_block`, `accept`, `reject` | same | same path |
| Blocks: make a block from words (ui.rs) | `create_block` | `create_block`, `revise_block` | same path |
| Mixer: level, mute, solo (ui.rs, playit.rs, song.rs) | `set_mix` | `set_mix` | same path |
| Mixer: "Balance it for me" (ui.rs) | `Job::Balance` (builder `balance`) | none; an agent can measure (`render_song`, `measure_tracks`) and set `set_mix` itself | **gap, tool side** (not closed: needs the window's rendered loops) |
| Practice loop style and tempo (jam.rs) | `set_loop` | `set_loop` | same path |
| Loop a section / play the song (song.rs, jam.rs) | `Job::Select` (no tool call) | `set_song_loop` | same effect |
| Play / stop (jam.rs, remote.rs) | transport in the window | `transport` | same |
| Keep what was just played (jam.rs) | `Job::Keep`, from the live tape | `read_recording` + `keep_phrase` (+ `bass_from_take`) on a recording file | agents work on files; the live tape is the window's alone, by design |
| Keep an idea again at another tempo / not only the best pass (jam.rs) | `Job::Rekeep` (builder `rekeep`) | `keep_phrase` with `known_bpm`/`best_pass` makes a new take, then `set_take`; the idea's band and kept chords are not redone | **gap, tool side** (not closed: the code lives in the window crate) |
| Song facts: title, key, tempo, ending, order (song.rs) | `set_song`, `set_key`, `set_tempo` | same | same path |
| Sections: add, copy, bars, chords (song.rs, roll.rs, jam.rs) | `set_section` (`copy_from`) | same | same path |
| Remove a part or section (jam.rs, roll.rs, takes.rs, playit.rs) | `remove_from_song` | same | same path |
| Drums, bass, parts (jam.rs, roll.rs, drums.rs) | `set_drums`, `set_bass`, `set_part` | same | same path |
| A part quieter / normal / bigger (roll.rs chips) | `Job::Energy` (builder `energy`) | `set_energy` | **closed tonight** (`crates/sj/src/parity_tools.rs`) |
| A part's drums/bass/lane "in every part" (roll.rs) | `Job::Everywhere` (builder `everywhere`) | `copy_part` (also `to` for some sections) | **closed tonight** |
| Bring back a built-in part replaced by a take (playit.rs) | `Job::PutPart` (builder `put_part`) | `bring_back_part` | **closed tonight** |
| Takes: level, stretch, place (takes.rs) | `set_take` | same | same path |
| Undo / Redo of a song change | `Job::Undo`/`Redo`, uses `undo_song` | `undo_song` (also `rev`) | undo yes; redo: `undo_song` with the later `rev` |
| Undo / Redo of blocks and the Mixer | `Job::Undo`/`Redo` with the window's own history | none | **gap, tool side** (an agent sets the old value back by hand; `get_state` shows it) |
| Agent's song draft: keep all, go back (ui.rs) | `accept_song`, `reject_song` | same | same path |
| Agent's draft part by part (review.rs) | `review_draft`, `keep_draft` | same | same path |
| Hear the song before the draft (ui.rs) | `Job::HearBefore` | none needed | listening only; an agent compares numbers (`render_song`) instead |
| Free tracks: add, settings, remove, clips, curves, buses (tracks.rs, editor.rs) | `add_track`, `set_track`, `remove_track`, `set_clip`, `remove_clip`, `set_curve`, `add_bus`, `set_bus`, `remove_bus` | same | same path |
| Instruments: keep / discard (roll.rs) | `accept_instrument`, `reject_instrument` | same | same path |
| Save the song as a file (song.rs) | `Job::Export`: at -16 loudness, the last chord cut 3 s after the end; `everything` ignores mutes and solo | `export_song_wav` (`loudness`, `start_s`/`len_s`) | **gap, tool side**: no `everything` (an agent unmutes with `set_mix` first). Not closed: `export_song_wav` belongs to the renderer worker tonight |
| Projects: new, open, rename (home.rs) | `sj::session::new_project`, `set_current`, `rename_project` | none; `sj` follows the window's project, the opencode plugin takes a `project` field | by design: the person picks the project |

## Tools with no window control (window-side gaps, listed only)

- `add_kit`, `add_sampler`: an agent can build a kit or sampler; the window shows the track using it but cannot make or
  edit one (pick files for rows, set a row's start and length).
- `apply_song_change`: the whole-song change is agent-only by nature; the window's edits are the small tools. Fine.
- `measure_tracks`: loudness and clashes per track; the window has no view of them (a "what's crowding" hint on
  the Tracks panel would be the match).
- `create_instrument`, `revise_instrument`, `audition_instrument`: the window can keep or discard a made instrument
  but not ask for one or change it.
- `match_tone`, `describe_tone`: no window control (guitar tone from a reference).
- `revise_block`, `probe_block`, `render_and_measure`: agent workflow; the window has "make a block from words"
  only.
- `undo_song` with `rev` (go back to any version): the window steps one change at a time; no version list.
- `set_section` `meter`, `set_song` `style`/`seed`: the window does not offer every field.
- `copy_part` `to` (only some sections): the window copies to every part.
- `export_wav` of one target (a single chain): the window saves the whole song only.
- `get_song_events`, `part_for_playing`, `find_grooves`, `get_song_options`, `list_sounds`, `get_tracks`,
  `list_instruments`: reading tools; the window shows the same things its own way.

## Notes for keeping the two in step

- `copy_part`, `set_energy` and `bring_back_part` repeat the rules of `builder.rs` `everywhere`, `energy` and
  `put_part` (same skips, same 2 dB step, same file `replaced-parts.json`). The window could call the tools as
  `human` instead and drop its copies; that change is in the window's files, so it is left for its owner.
- `bring_back_part` reads what the window remembers; the window writes it (`remember_part`) when a take replaces a
  built-in part. Agents that replace a part with a take do not write it.
