# Make blocks clearly audible

The owner listened to the demo song "Tres Vozes" (horns trade solos) and said: "the blocks modifying the
instruments are very subtle, too subtle. when i turn them all off i hear a slight difference where i know its
working but it barely does anything". Fix that, with measurements, without making anything ugly or unsafe.

Repo: /Users/lev/code/superjam. Read AGENTS.md first. Blocks are Faust programs with a manifest
(`crates/pedal`), checked by `crates/render/src/check.rs`, made through `crates/sj/src/tools.rs`
(`create_block`, `revise_block`, `render_and_measure`, `probe_block`). Ready-made recipes are in
`crates/sj/recipes/` (listed in `crates/sj/src/guide.rs` `RECIPES`); the agent guide is `crates/sj/guide/guide.md`.
The check's marks were already doubled today (band 3 dB, crest 2, punch 3, width 0.15, sustain 30%, range 3).

## What to do

1. **Measure first.** Write a small tool (`tools/exp/block_strength.py` or a Rust example) that, for each block
   in a project, renders that block's target with the block on (at its current slider) and off, loudness-matched
   as the app does, and reports the size of the change in plain numbers (level per octave band, crest, width,
   onset strength, distortion). Run it on the installed demo projects in
   `~/Library/Application Support/superjam/projects/Demo - *.sj` (copy them to scratch first; never edit the
   installed ones until step 4) and on each recipe at its default slider on the practice loop.
   Also check whether loudness compensation, the slider default, or a small `mix` makes blocks sound weak.
2. **Recipes**: make each ready-made recipe's default position an obvious, musical change (a guitarist
   switching it on should hear it at once), keeping slider 0 exactly neutral and the end of the slider strong
   but not broken. Keep every recipe passing `create_block`. Reword descriptions only if the sound changed.
3. **Guide**: make sure `guide.md` tells agents to aim for an obvious change at the default position and to
   check it with `render_and_measure` (it already says something; strengthen it with the numbers you found).
4. **Demo songs**: for the demo projects (start with Tres Vozes), revise their blocks the way an agent would
   (through `sj call revise_block` / `set_slider` with `SJ_AS=agent` on a scratch copy) so each one is clearly
   heard, then apply the same to the source sessions in `~/Library/Application Support/superjam/songs/<name>/`
   (`trade/session` for Tres Vozes, `session-v2` for the others) and re-run `python3 tools/demo_projects.py`
   only if it can update installed demos safely (it never overwrites; if it cannot, write the revised blocks
   into the installed demos with `sj call` as agent, and mark the song changes kept like the script's `kept()`).
   Note the before/after numbers per block.
5. Write `docs/audible-blocks.md`: what made blocks weak, what changed, before/after numbers, and a short
   listening list (paths to before/after WAVs in `~/Library/Application Support/superjam/testdata/audible-blocks/`).

## Rules

- You own `crates/sj/recipes/**`, `crates/sj/guide/guide.md`, `tools/exp/block_strength*`, the demo projects'
  `blocks/` folders and the song sessions' blocks. Small edits to `crates/render/src/check.rs` are fine if a
  check is clearly wrong; say so. Do not edit `app/`, `crates/song`, `crates/inst`, `crates/sj/src/*.rs`
  (tell the parent if a tool needs a change).
- No commits. Never play sound. Debug builds only; disk is tight (keep scratch under 1 GB, delete renders you
  do not need). `cargo test -p sj -p render -p pedal` must pass at the end.
- Report to the parent with `~/.claude/skills/opencode-subagents/oc.sh --tell "..."` at half-way and when done
  (one message: what made them weak, what changed, numbers).
