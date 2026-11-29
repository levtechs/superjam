# Brief: re-render only what changed

You work in `/Users/lev/code/superjam` (Rust workspace). Read `AGENTS.md` first. No sound may be played,
no commits, no changes outside the files named here. Other workers edit other files at the same time; if
`cargo build` fails in a file you do not own, wait a minute and retry.

## Why

The owner finds SuperJam slow: switching a drum groove, discarding an idea or changing a section takes
seconds before it is heard. The window is moving to "always play the whole song; looping a section is just a
loop range", so after every song change the background thread renders the whole song's stems with
`song::render::stems(song, &perf, rate)` (`crates/song/src/render.rs`). That renders every drum hit and note
of the whole song from samples, 2 to 16 s. Most changes touch one section.

## What to build (only `crates/song/src/render.rs`, plus new files under `crates/song/examples/` and
`crates/song/tests/`)

1. `pub struct StemCache` (Default, `Send`), an in-memory cache of rendered pieces, with a size cap
   (default about 1 GB of samples, least recently used dropped first) and counters `renders` and `hits`
   for tests.
2. `pub fn stems_cached(song: &Song, perf: &Performance, rate: u32, cache: &mut StemCache) -> Result<Vec<Stem>>`
   returning the same thing as `stems()` (one `Stem` per `render::SOURCES`, whole-song length, trims, hi-hat
   pan, fade ending, takes, drum level groups, the doubled rock guitar).
   - Split the performance by placed occurrence (`perf.placed`): the drum hits, notes per voice and takes
     that START inside an occurrence belong to it, with times made relative to its start.
   - Key each piece by a hash of everything that changes its sound (its events, instrument names, levels,
     the seed). Give each piece a seed derived from its content, so identical occurrences (a chorus played
     three times) render once and share audio.
   - Render a piece at its occurrence length plus a tail long enough for drums and notes to ring out
     (measure; about 3 to 4 s), then add the pieces into the whole-length buffers at their start times.
   - Things that depend on the whole song (fade ending, hi-hat pan, trims) are applied after assembly.
   - Keep `stems()` working; it may call `stems_cached` with a throwaway cache if the results stay as good.
3. Tests (`crates/song/tests/stem_cache.rs`):
   - rendering the same song twice with one cache is bit-identical and the second pass renders nothing;
   - changing one section's groove re-renders only that section's occurrences (and, if their fill or crash
     changes, the occurrence just before or after), nothing else;
   - removing a section from the order renders nothing new;
   - per-section loudness of `stems_cached` is within 0.5 dB of `stems()` on a demo song;
   - no clicks at piece joins (largest sample step at each join no larger than inside the pieces).
4. A bench example `crates/song/examples/rerender.rs`: load a song from a folder given as argument (use
   `~/Library/Application Support/superjam/songs/bossa/session-v2`, read-only: copy it first if your code
   writes anything), time the first render, a re-render after changing one section's groove, and after
   removing one section from the order. Run it in release.

## Done means

- In release, re-render after a one-section change is under 0.5 s for that 2:24 song (say what you got);
  the first render is no slower than `stems()` today.
- `cargo test -p song` passes. `cargo build -p app -p sj` still builds.
- A short `docs/fast-rerender.md`: what is cached, the key, the tail length, the measured times, memory use.
- Tell the parent when done: `~/.claude/skills/opencode-subagents/oc.sh --tell "..."`.
