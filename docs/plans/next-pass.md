# Next pass: shared sound library, jazz-agent fixes, blocks on tracks, instant play

Written 2026-12-04. Inputs: the user's answers on the library proposal, the "Jazz quartet song with Miles and Evans"
agent's four problems (opencode `ses_dbe8966ebffebFQdP2rs33t1VX`, project `~/projects/milesAI/Blue Hour Ferry.sj`),
the user's note on blocks that change nothing, and the 25 s first open.

Hands off: the opencode plugin (`opencode-superjam/`) is being redone in another chat. Don't edit it. Keep `sj`'s
CLI and MCP surface backward compatible so that work isn't broken; note any tool added here so the plugin can pick it up.

Order: 1 → 2 → 3 → 4. 1 and 2 are small and the jazz agent is still running into them.

## 1. Jazz agent's problems

| Problem | Cause (checked) | Fix |
|---|---|---|
| `SJ_DRY=1 sj run` sent the song for real | `sj run` removes `SJ_DRY` (crates/sj/src/main.rs `env_remove("SJ_DRY")`) | Keep `SJ_DRY` and add `sj run --dry`. A dry run prints the change summary and the problems it would have, and sends nothing. |
| `DmMaj7` refused ("cannot read 'Maj7'") | `parse_chord` (crates/song/src/theory.rs) has no minor-major seventh | Accept `mMaj7 mmaj7 mM7 m(maj7) minMaj7 -Δ7 mΔ7` (and 9/11 extensions). Test with a table of spellings. |
| A level set at the start of one section carried into later ones | The package spreads one curve over every section between its first and last point (`_curve_points`), holding the last value | A point belongs to the section it is written in. Only a `ramp` that spans sections fills the ones between. A section with no points uses the track's own level (the renderer already does). |
| A small "turn down" cut far more than meant | A `level` curve is absolute dB and replaces `level_db` | `level` curves become **relative to the track's level** (0 = as set). Store a song format version and convert old songs on load (subtract `level_db`). render_song prints both, e.g. "Piano −3.5 dB from its −6 (so −9.5)". Do the same for `pan`? No: pan stays absolute. |

Docs: README, guide (Tracks), the set_curve description and the skill trap list each get one line per change.
Tests: a dry run sends nothing; the chord table; a set in section A is not heard in B; a −3 dB level curve on a track at −6 renders at −9.

## 2. Blocks belong to tracks and groups

The jazz song plays only on free tracks, but `create_block` can only aim at the band chains. Its Club Room and Harmon Mute
blocks went onto `keys` and `lead`, which play nothing, so switching them off changes nothing.

- `create_block`/`set_block` take any track or bus name (or `master`) as the target. The checks render that track's
  own audio (its clips in the loop, or the song's first section where it plays).
- A band-lane target that plays nothing in the song is refused: "keys plays nothing in this song; the piano is the
  track 'Piano'. Put the block there."
- The Blocks panel lists chains by track and group in the Song tab's order, including the tracks' own effects
  (today those show only in the Mixer). Band chains that play nothing stay hidden (already done).
- The skill and guide say: blocks go on the track or group you want to change.

## 3. Shared sound library

Already seeded (2026-12-04) at `~/Library/Application Support/superjam/library/`. It holds VSCO-2-CE strings and upright
piano, the happy3/happy4 kits, and 8 Faust instruments: 27 catalog entries made from APFS clones, so no extra disk.
The jazz agent was told about it.

**Songs point into the library, nothing is copied into the project** (the user's rule).
- Sound names `lib:<name>` (kits, samplers, instruments, one-shots) resolve to the library everywhere a sound is
  resolved: track_render, track_check, list_sounds, the audition path, create_instrument's loader.
- Entries can't change once used. Editing one makes `<name>` version 2, and a song stores the version it was made
  with (`lib:violins-long@1`), so an old song keeps sounding the same.
- Files are stored once by content (`library/store/<hash>.flac`). An entry's json names its files by hash, so the
  same sample in two kits is one file.
- Sharing a song with someone: `File > Gather sounds` / `export_project {gather:true}` copies only the library
  entries it uses into the project. This is the one time anything is copied.
- `catalog.json`: name, kind, tags (strings, cello, 808, riser…), source, licence, version and the songs using it.

**Agent tools**
- `search_sounds {words, kind?}`: catalog hits with a one-line description and how to play them.
- `save_sound {from, name, tags, source, licence}`: adds a project kit, sampler, instrument or a sound file to the
  library and points the song at it.
- Download cache: `library/downloads/<name>/` with `SOURCE.md` (url, licence, date). The skill says: search the
  library first; download into `library/downloads`, never into the work folder; then `save_sound`.
- No analysis cache (the user's decision: a remix starts fresh, or is pointed at an earlier agent's work).

**Window**: the existing sound picker gets a Library section with search and click to hear. No new panel.

**Moving what's there**
- After the jazz agent finishes: move `~/projects/milesAI/downloads/{iowa-bass, iowa-trumpet, salamander, piano-lite,
  samples}` (≈1.7 GB) into `library/downloads` (a symlink is left behind), and add its piano, bass and trumpet
  samplers and its kit to the catalog.
- Switch happy3, happy4 and Blue Hour Ferry to `lib:` sounds once 3 exists. Then their `sounds/` copies and the
  `work/dl` and `work/inst` folders can go. Check that every song renders the same (LUFS per section) before deleting.

## 4. Play at once when a song opens

What happens now: the window builds every track's stems before Play can start. It reads the same piece files as an
agent's `render_song`, so an open is about 1 s when those are warm and about 25 s when they are cold. Test runs were
pushing real songs out of the shared 3 GB cache; their leftovers (1.5 GB) are deleted, and the disk task moves test
caches out.

1. **Saved mix.** Every whole-song render (window or `render_song`) also writes the finished mix to the cache
   (16-bit FLAC, keyed by song rev + inputs stamp). On open, if it matches, Play plays that file straight away while
   the engine builds the stems. When the stems are ready, playback switches over at the same sample. It's the
   same audio, so nothing is heard. Until then mute, solo and faders say "getting the tracks ready…" and apply on
   switch. Since agents render before they hand a song over, an agent's song opens ready.
2. **Playhead first, when there's no saved mix.** Render the section under the playhead (all tracks) first, start
   playing it, and keep rendering ahead of the playhead in song order. Piece rendering is already per
   occurrence, so this is mostly ordering plus a "ready up to" mark the engine respects.
3. Target: any song rendered before plays within 1 s of opening. A never-rendered song plays its first section
   within about 3 s.

## Checks at the end

- A fresh opencode agent gets a jazz-trio prompt. It finds piano and bass in the library with no download, its
  blocks sit on its tracks, and its level curves do what it says.
- Open Blue Hour Ferry cold. Play starts within 1 s, and mute works once the stems are ready.
- `cargo test` for song, sj, render, app (one crate at a time, never two renders at once).
- Reinstall and tell the user.
