# Songs ready to play sooner after opening

Opening a song shows it at once; Play waits until `whole_song()` in `app/src/builder.rs` has the
whole song rendered (`song::render::stems_cached_in`). This round made that render cheaper and,
when a project is opened again, skips it: the rendered pieces are now kept on disk in the project.

The bench is `crates/song/examples/open_speed.rs`:

    python3 tools/demo_projects.py <scratch>     # copies of the demos
    cargo run --release -p song --example open_speed -- <scratch>/projects/*.sj

For each song it times `perform` and a first render in a fresh process (nothing decoded yet, as
when the window starts), then a render with a fresh cache (samples already decoded), then the
same with the pieces kept on disk: the first open (renders and writes) and the second open (a
fresh cache that reads them back). It also times a tempo change to the middle section, and prints
the largest difference between the renders. It writes only `<project>/cache` and deletes it.

## Numbers

Release build, 8 cores, with other workers compiling throughout (load average 18 to 135). Wall
times vary by up to 2x from run to run, so these are typical values from two or three runs. The
window's debug build uses `opt-level` 2/3 and comes out close to these.

| song (length) | first open, before | first open, after | second open, before | second open, after |
|---|---|---|---|---|
| Rise (2:06) | 2.6 s | 1.6 to 2.3 s | 1.8 to 2.6 s | 0.26 to 0.32 s |
| Dorian Sauce (2:35) | 4.9 to 8.6 s | 4.2 to 5.2 s | 4.9 to 8.6 s | 0.27 to 0.38 s |
| Last Tram to Lapa (2:24) | 5.2 to 6.4 s | 1.8 to 2.9 s | 5.2 to 6.4 s | 0.39 to 0.57 s |
| Tres Vozes, horns (3:00) | 7.7 to 7.9 s | 3.2 to 4.4 s | 7.7 to 7.9 s | 0.48 to 0.73 s |
| Two Bars of Sunday, takes (2:27) | 2.2 to 2.5 s | 1.5 to 2.6 s | 2.2 to 2.5 s | 0.42 to 0.45 s |

In the "before" column, "second open" is a fresh in-memory cache (the old code had nothing
else). The window's own times for Rise and Tres Vozes in the brief were 2.5 to 4 s and 9 to
15 s. That included a busier machine and the window's other work. They were not measured
again in the window.

CPU time is steadier than wall time. With Rise and Dorian together in one process, it fell from
65 to 66 s user before to 47 s after the mixing and short-render changes. The block decoding came
after that and was not measured on its own: wall time for decode-heavy first opens dropped another
10 to 30 %.

The second open of Two Bars of Sunday still renders 8 pieces: its takes, which are read from
their own files and not kept.

A tempo change to one section (with a warm cache) renders only that section's pieces: 0.9 to
2.0 s here. This round did not change that path, except that the faster drums help it.

## Where the time went (before)

`perform` costs 0.01 to 0.1 s, and assembly plus `finish` cost 0.2 to 0.9 s. The rest is
rendering the pieces, almost all of it drums. Summed over threads, Tres Vozes spent 47 s on
drums, 2.9 s on the horns (keys and sax) and 1.5 s on the lead. Dorian spent 45 s on drums and
under 1 s on each other part. The horn synth is not the bottleneck, so it was left alone. A
profile of the drums showed the time in three places:

- decoding the kit's FLAC files sample by sample (claxon `samples()`), sometimes the same file on
  several threads at once;
- a Hermite interpolation for every output frame of every voice, because the kit is not
  recorded at 48 kHz;
- each drum part rendered to the full 12.5 s tail and then trimmed.

## What changed

`crates/kit/src/player.rs`:

- **A sample kept at the output rate.** Each decoded sample keeps a copy resampled to the output
  rate (`Sample::resampled`, made once per playback ratio, Hermite as before). Mixing a voice is
  now a plain scaled add up to its cut, followed by the fade. The output is bit-identical to the
  old per-frame mix. The test `straight_render_matches_the_reference_mix` keeps the old loop and
  compares against it at 48 kHz and 44.1 kHz, with choked hats.
- **`Kit::render_straight_short`.** Its stems end at their last sound instead of being padded to
  the requested length. `render_job` uses it for the drum parts, so a part with a short tail
  does not allocate and sum 12.5 s of zeros.
- **Each file decoded once, block by block.** `shared_sample` holds a `OnceLock` per path, so
  threads that need the same file wait for the first decode. Other files keep decoding on other
  threads meanwhile. `load_flac` reads whole FLAC blocks (`blocks().read_next_or_eof`). The
  values are identical, which `block_decode_matches_sample_decode` checks on real kit files. A
  failed decode is not kept, so a file that is put right is read again. The shared cap counts
  the resampled copy too (x8 bytes).

`crates/song/src/stem_disk.rs` (new) and `crates/song/src/render.rs`:

- **`stems_cached_in(song, perf, rate, cache, Some(project))`.** This is `stems_cached` with
  pieces kept in `<project>/cache/stems/<build>/<key>.bin`. Before anything is rendered, the
  missing pieces are looked up on disk, read on every core. Pieces that had to be rendered are
  written afterwards on a thread of their own, so Play is not held up; `StemCache::flush()`
  waits for that write. `stems_cached` is the same call with no project. Takes are never
  written, since they come from their own files. `StemCache::from_disk` counts the pieces read
  back.
- **The key.** It is the piece key `stems_cached` already uses: the song seed, the rate and
  every event, instrument, lane, level and offset of the piece. `<build>` is a hash of the
  running program's size and modification time, so a rebuilt or updated program (which may
  sound different) never reuses old pieces. The two newest build folders are kept and older
  ones deleted.
- **Size.** Samples are stored as 16 bits with a scale per block of 256 frames, and silent
  blocks take 4 bytes. The error stays at least 96 dB under the loudest sound in its block. The
  largest difference measured on the demos was 1e-5 to 4e-5 of full scale, against 1e-7 between
  two plain renders. The demos take 186 to 301 MB each, about 45 % of the in-memory size. Each
  project is capped at 400 MB (`stem_disk::CAP_BYTES`); past it, the pieces used longest ago
  are deleted (reading a piece marks it as used).
- **Safety.** Every file ends in a checksum. A piece is written under a temporary name and
  renamed into place only once it is complete, so a reader never sees half a file. A file that
  does not read back whole is deleted and the piece rendered again. Temporary files more than an
  hour old are removed. Write errors such as a full disk or a read-only folder are ignored, and
  the piece is simply rendered again next time.
- `app/src/builder.rs`: only the `whole_song()` call changed, to
  `stems_cached_in(.., Some(&self.ctx.session.dir))`. `start()` is unchanged.
- `tools/demo_projects.py` skips `cache` when it copies the demos.

## Tests

- `cargo test -p kit`: `straight_render_matches_the_reference_mix` and
  `block_decode_matches_sample_decode`. Both are skipped when the drum kit is not installed.
- `cargo test -p song --lib stem_disk`: the round trip stays within half a 16-bit step of its
  block, damaged or short files are refused, older builds and pieces past the cap are deleted,
  and a damaged file on disk is deleted.
- `cargo test -p song --test stem_cache opening_again_reads_the_pieces_from_disk`: a fresh cache
  renders nothing and reads every piece back, the sound stays within the 16-bit step, and a
  damaged piece is the only one rendered again.

## Not done / not verified

- Not timed in the window itself, and never heard. The disk pieces differ from a fresh render
  only below -90 dB.
- A first open is still 1.5 to 5 s. Most of that is drums, on a machine shared with other
  builds. Rendering a song's opening first, so that Play could start before the rest, would
  make even a first open feel immediate. That needs `whole_song()` and the player to accept a
  song that is still growing, which this round could not change.
- The disk cache costs 200 to 300 MB per opened song. `cache/` can be deleted at any time.
