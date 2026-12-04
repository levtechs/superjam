# Re-rendering only what changed

`song::render::stems_cached(song, perf, rate, &mut StemCache)` returns the same thing as `stems()`
(one stem per `SOURCES`, whole-song length) but keeps rendered pieces in memory, so after a change
only the changed pieces are rendered again. `stems()` is unchanged; it is the reference the tests
compare against. The bench is `crates/song/examples/rerender.rs` (`cargo run --release -p song
--example rerender [song folder]`, `SJ_TIMES=1` prints the phases; it only reads the folder).

## What is cached

A piece is one placed occurrence (`perf.placed[i]`) times one of: its drums, one note voice
(bass, guitar, keys, ...), or one take. A hit, note or take belongs to the occurrence it starts
in, with times relative to that start. The ending (hits and notes at or after `end_s`, the final
ring) is one more occurrence after the last.

A piece's drums are rendered in parts, on every core: the hi-hat (its keys choke each other) as
one part, the cymbals as one part when that occurrence has choke hits (keys 60-66), the rest of
the kit in 1 s slices (`DRUM_CHUNK_S`). Parts are summed into the piece; only the piece is kept
(keeping the slices separately took over 1 GB).

Things that depend on the whole song are applied after the pieces are added together: the trims,
the hi-hat pan, the takes' placement, the length, the fade ending.

## The key

Each part is hashed from everything that changes its sound: the song seed, the rate, and its
events relative to the piece start (drums: time, key, velocity, level group; notes: start, length,
key, velocity, plus instrument name, lane and voice level; takes: file path, size, modified time,
offsets, loop, gain). That hash is also the part's seed, so identical occurrences (the same chorus
played twice the same way) render once and share audio. The piece key is the hash of its parts'
names, offsets and keys.

The cache is least-recently-used with a cap (`cap_bytes`, default 1 GiB of samples);
`renders`, `hits` and `last_rendered` (place, what) are there for tests.

## Tail

A piece is rendered for its length plus a tail, then trimmed where it falls silent (below 1e-7):
drums 12.5 s (`DRUM_TAIL_S`: the ride sample, key 51, rings 12.1 s to -140 dB, measured with
`rerender --tails`), notes 1.5 s (`NOTE_TAIL_S`: the longest instrument release measured is under
0.5 s). Pieces overlap their neighbours by their tail, so joins are plain sums and do not click
(tested).

## Shared decoded samples (crates/kit/src/player.rs)

`Kit::render_straight` used to decode every FLAC it needed on each call. That cost 0.4 to 0.5 s per
call and set a floor on any re-render. Decoded samples are now shared by every render in the
process: keyed by path, behind `Arc`, oldest dropped past 1 GiB. That alone took the first render
from 10.0 s to about 4 s.

## Measured (release, bossa "Last Tram to Lapa", 8 places, 2:24)

Other workers were compiling on the same 8-core machine throughout (load average 30 to 75), so
these are the best of several runs and vary by up to 2x:

| | time |
|---|---|
| `stems()` (whole song, before) | 10.5 s at best (11 to 31 s under load) |
| `stems_cached`, first render | 3.7 to 4.2 s |
| same song again (perform + assemble only) | 0.24 to 0.4 s |
| one section's groove changed (drums + bass of 1 place) | 0.51 to 0.6 s (0.57 to 1.4 s under heavier load) |
| a middle section removed from the order | 1.0 to 1.1 s (7 pieces) |
| the last section removed | 0.15 to 0.2 s (1 piece) |

The goal for one-section changes was under 0.5 s, and it was not met on this loaded machine.
Rendering takes about 0.3 s of that time. The rest is the floor that every call pays: `perform`,
plus adding about 540 MB of output stems together, which is limited by memory speed. That floor
should drop on a quiet machine, but this was not measured.

Memory: 38 pieces, about 540 MB for this song; the shared decoded samples add whatever the song
uses (all of it is bounded by the two 1 GiB caps).

## Known limit: removing or moving a middle section

`perform` seeds the drums, bass and comping of each place by its index in the order
(`seed_for(song.seed, i, ..)`). Removing a middle section shifts the index of every later place,
so their events change and they render again (7 pieces above). Removing the last entry renders
only the new last place's drums (its fill led into the removed section) and the ending ring.
Seeding by section id and occurrence number in `perform.rs` would make a removal render nothing
new. That file was not part of this change.

## Free tracks

The song's own tracks (`song.tracks`, rendered by `crates/song/src/track_render.rs`) have their own caches,
all in memory and shared by everything in the process (the window, `sj`, an MCP server):

- **Clips.** Every clip in every placed occurrence is rendered once per what it reads: the clip itself, its
  sound and that sound's library entry and sample files (by mtime), the section's tempo and meter and its
  `sound:` curves, the seed. A section that plays four times with the same tempo renders its clips once.
  512 MB cap. A track with no blocks keeps nothing else: it is put together from its clips on every render
  (a copy, tens of ms), so a chorus heard four times is held once.
- **Pieces.** A track's sound after its blocks is made in pieces: each placed occurrence, split into parts of
  at most 16 s. A piece runs fresh blocks from 5 s before it and crosses into the next over 10 ms, so a long
  echo or reverb carries across. A piece's key is the blocks (their settings and block files), the clips
  that reach into it and where, the `fx:` curves near it, and the occurrence starts and tempos. After a
  change only the pieces whose key changed run again; the track's last render is kept (3 GB cap) and the new
  pieces and their seams are written into a copy of it. The last render is kept piece by piece (one channel
  when both sides are the same, nothing for a silent piece), 1 GB cap. A test checks that pieces match one long run of the
  block within 1e-4.
- **Level, pan, ducking** go on after the pieces, only where the track has sound, so changing them runs no
  block. The finished track is not kept: it is made again from the kept pieces on every render.
- **Buses** run in the same pieces, keyed by their input, so a bus re-runs only where what reaches it
  changed. A change to a track sent to a bus everywhere (its level) runs the whole bus again.
- **Meters** (loudness per section per track) are kept by a hash of the section's audio.

The window's whole-song sound is kept by the song's version plus `track_render::inputs_stamp(song)`: the
mtimes of library.json, the sample and audio files the tracks name, and the project blocks they use. Editing
any of those plays the new sound without a new song version. The same stamp keys the per-section loops
in `sj::ctx`, and those now run the tracks' blocks too (a track whose block cannot be found plays without it).

Bench: `cargo run -q -p sj --example track_rerender <scratch folder>` builds a 4:55 song (295 s, 15
tracks: kit drums, synth basses and leads, pads, piano, three 60 s audio clips; 5820 notes played; drive,
chorus, delay, room, tilt, compression and transient blocks; a reverb bus with sends) and times each
change. `SJ_TIMES=1` prints the phases. `WINDOW_FIRST=1` times the window's path (band stems plus
`add_tracks`) before `render_song`; otherwise `render_song` goes first and the window's path finds
everything made. Dev profile (optimized), on a machine with a load of 12-17 from other builds, so the
numbers are high and vary by about a third:

| change | render_song, first | window path, first |
| --- | --- | --- |
| cold (nothing cached) | 13.0-14.2 s | 11.8 s |
| again, nothing changed | 0.64-0.66 s | 0.16-0.20 s |
| one pluck note in the chorus | 1.56 s | 0.86 s |
| one snare hit in a verse (sent to the reverb bus) | 0.98 s | 0.43 s |
| the vocal's level (sent to the reverb bus) | 2.10 s | 1.46 s |
| the lead's delay slider | 1.64 s | 0.90 s |

Where the time goes after a one-note change:
- **The clip itself.** The pluck's chorus clip (16 bars) is rendered again whole: about 400-600 ms of synth.
  Clips are the smallest unit; a note-level cache would cut this.
- **Its pieces.** The chorus plays four times, so 18 of 24 pieces of that track run their blocks again
  (about 330 ms on all cores).
- **render_song's floor** is about 0.6 s whatever changed: the band's mixer over the whole song (about 430
  ms, the same as for a song without tracks), meters, lanes and the picture. The band stems are not cached
  in `render_song` because `stems_cached` is not bit-identical to `stems()` and a song without tracks must
  render exactly as before. The window's path uses its own `StemCache`.

So a one-note change is under 1 s in the window (0.2-0.9 s) and about 1-1.6 s through `render_song`. The
target of well under 1 s is met in the window but not in `render_song`, where the fixed 0.6 s floor is the
mixer, not the tracks.

### Memory

Measured with `/usr/bin/time -l` on the bench (`ONLY=window` or `ONLY=song` runs one path alone):

| | before | after |
| --- | --- | --- |
| both paths (`WINDOW_FIRST=1`), peak resident | 6.2 GB | 4.0 GB (footprint 4.6 GB) |
| window path alone | - | 3.8 GB |
| render_song alone | - | 4.5 GB |

What changed:
- A song with tracks no longer gets 11 full-length silent band stems (about 1.2 GB for this song): a source
  with nothing to play is an empty stem, and the mixer reads an empty stem as silence. A song without tracks
  still gets them, so it renders exactly as before.
- Each track is held once between renders (its kept pieces), not twice (pieces and the finished track).
- Silence is never written: a track starts as fresh zeroed memory, which the system gives no memory until it
  is written, and every step after (level, pan, ducking, the sum, the meters) reads only the stretches that
  hold sound.
- The window's path (`add_tracks`, `track_render::render_mix`) makes four tracks at a time and lets each go
  as soon as it is in the mix. `render_song` keeps every track, because it measures and returns them
  (`track_stems`), so it peaks higher.
- Caches by bytes, least recently used first: clips 512 MB, kept track pieces 1 GB, bus pieces 192 MB,
  decoded files 256 MB. Re-render times stay as in the table above (nothing changed 0.5-1.1 s, one note
  0.7-2.7 s, under a load of 20-37 from other builds).

The target of about 2 GB is not met. Between renders the caches hold about 1.6 GB for this song (the 15
tracks' sound after their blocks is about 0.9 GB of it), and about 1.6 GB more stays in use that these caches
do not count: the stretched audio (`stretch.rs`, 12 files), the synths' compiled code, the memory the system
keeps after it is freed. Getting under 2 GB would need keeping the kept pieces smaller (16-bit, which
changes the sound slightly) or not keeping the tracks with blocks (a change then runs every block again, 2-5
s).

### A real project: happy2's remix (30 tracks, 4 buses, 4:54)

`PROJECT=<folder.sj> [TRACK=<name>] target/debug/examples/track_rerender` times the window's whole-song path
on a real project: cold, nothing changed, then three edits that each make one note of TRACK (default
"Organ Bass") quieter. Measured on a copy of "Happy Hype Remix.sj", under a load of 25-35 from other builds:

| | before | after |
| --- | --- | --- |
| cold | 26.3 s | 19.5-22.6 s |
| nothing changed | 16.9 s | 0.8-1.0 s |
| one note of Organ Bass | 12.5-22.5 s | 0.8-1.1 s (0.9 on a quieter machine) |
| peak resident | 4.17 GB | 3.85-3.93 GB |

Why it was slow: the kept pieces of the tracks with blocks (about 20 here, about 110 MB each at full
length) and the bus pieces did not fit their caches, so every render ran most blocks and all four buses
over the whole song again. What changed:
- Kept pieces (tracks and buses) are stored as 16-bit numbers with a scale per piece (and one side when both
  sides are the same), half the room of before. What plays is always made from the kept copy, so a render
  from the cache sounds exactly like the first one. The rounding is about 90 dB under each piece's loudest
  moment.
- The bus pieces' cache is 512 MB (was 192 MB); the bus pieces' keys and their read-back run on all cores.
- The window's path no longer keeps each bus at full length after the mix.

Where the 0.8 s goes now: about 0.5 s putting the 30 tracks back together from their kept pieces (level, pan,
ducking, the sum), about 0.35 s for the buses (summing their inputs, recognising unchanged pieces by their
sound, reading them back). Going lower would mean keeping the summed mix and patching only the changed
pieces into it.

### Piece files: a new process starts warm

Each `sj` call is a new process, so the memory caches above were empty on every `render_song` an agent
made: on happy2's remix that was 18-20 s of tracks and 6-17 s of buses each time, about 48 s a call. Now
every track's last render and every bus piece is also written to `<project>/tmp/pieces/` (`t-<key>.bin` for
a track, with where its clips land; `b-<key>.bin` for a bus piece). A process that has none of them in
memory reads them back, so it only makes what changed.
- The files carry the build that wrote them (the stamps of the `sj` and `superjam` programs beside each
  other, and the version). Files from another build are passed over, never read: a reinstall starts cold
  once. The window and `sj` of one install share them.
- Writes go to a temporary file renamed into place, so a half-written file is never read; a file that does
  not read back whole is skipped and the track is made again (test `a_new_process_reads_the_piece_files`).
- At most 1.5 GB per project: after each render the least recently read files go first. Reading a file
  touches it.
- Tracks without blocks also go through pieces now, so they are kept like the rest (16-bit, scaled per
  piece, as above).
- `SJ_NO_PIECE_FILES=1` turns the files off.

The `render_song` answer also reads each track's loudness per section from the render's own meters (one
measure, shared with the Tracks block) and buses and ducks from the one render, where it used to render the
free tracks again once per bus and once with the ducks off.

Measured on a copy of happy2's remix, debug build, `sj call render_song` (whole call, answer and picture
included):

| | before | after |
| --- | --- | --- |
| cold (no files) | 66 s | 28-39 s |
| nothing changed (new process) | 48 s | 8.7 s |
| one note of Organ Bass changed | about 48 s | 15 s (that track's blocks run again: 3.6 s) |

Of the 8.7 s: tracks 1.1 s, the mixer (the band lanes and the master chain over the whole song) 3.1 s, the
meters 1.4 s, the answer's measures and picture about 2.3 s. After a change the meters read every track again (2.8 s):
their per-section memory is in the process, not in the files. The installed release build, same copy:

| | release |
| --- | --- |
| cold (files from another build) | 21.9 s |
| nothing changed (new process) | 8.4 s |
| one note of Organ Bass changed | 7.9 s (tracks 1.1 s, mixer 2.1 s, meters 1.6 s, answer about 2 s) |

What is left is mostly the mixer (the eleven band sources and the master chain over the whole song, even
where the band lanes are silent) and the meters; both could be kept per piece the same way.

## Opening a song: the saved mix and the first part first

`song::saved_mix` keeps the finished stereo mix of a song in the project's cache folder (`<cache>/mixes`,
16-bit, about 55 MB for a 5-minute song, the newest 3 of each kind). It is keyed by the song version, its order,
`track_render::inputs_stamp` (library, samples, blocks on disk), the mixer setup (levels, mutes, solos, pans,
chains and their settings) and the blocks in each chain with their versions (`sj::song_tools::mix_extra`).
Two kinds with separate files, because their sound differs slightly: the window's (written on a thread after each
whole-song build, a block at a time, so no second full-precision copy is held) and `render_song`'s (written after
each render). A fader, mute or edit changes the key.

On opening, the window plays a saved mix at once if one matches (the window's kind first), with Play, Stop and
seeking working; levels, mutes and edits say "Getting the tracks ready…" and are heard when the tracks arrive.
The tracks replace it at the same sample, through the engine's usual 30 ms crossfade (tested sample for sample).
Without a saved mix, a song never made here (no kept track pieces) makes its first part first and plays it; the
timeline dims what is not ready, and playing into it waits with "Getting bar N ready…" until the whole song
arrives. A song with kept pieces is made whole at once (about as fast). `SJ_OPEN_PLAIN=1` opens the old way.

Measured with `cargo run -p app --example open_time -- <copy> <out>` (`SJ_CACHE` in a scratch folder), on a
machine under a load of 10-90 from other builds:

| | before | after |
| --- | --- | --- |
| happy4 disco remix (27 tracks, 4:48), cold | 23.0 s | 7.5 s to first sound (whole song 34.4 s) |
| happy4, pieces kept | 1.4-1.9 s | the same (part-first is skipped) |
| happy4, saved mix | (none) | 0.2-0.5 s |
| Demo - Rise, cold | 4.0 s | 1.0 s (whole song 2.7 s) |
| Demo - Rise, saved mix | 0.4 s | 0.2 s |

Peak memory of the window on happy4 is 5.9-6.6 GB both before and after (over a third of 16 GB; the cause is the
whole-song build itself, not the saved mix). Cold, the first part costs about 11 s more in total, because the
whole-song build does not reuse its pieces; and two long stems stretched to the section tempo (each whole file,
about 7-8 s) are most of the 7.5 s. Stretching only the cuts a clip plays would bring it to about 2-3 s.
