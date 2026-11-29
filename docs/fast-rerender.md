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
