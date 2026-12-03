# Storage: a 22-track remix should be about 100 MB, not 3 GB (worker "storage")

Read `docs/briefs/ui-fixes-common.md` first (rules; you work in Rust crates, not the window). The person: "why is
happy3 3GB! crazy for such a project. any way to optimize storage usage? ... we don't need to version so aggressively
and can probably do diffs over snapshots etc. project such as happy3.sj should be like 100mb".

Your copy, with its caches: `target/tmp/ui/storage/projects/Happy Club Remix.sj` (1.7 GB). Where the 2.5 GB of the
real one goes: tmp/pieces 1.5 GB (render-piece cache, crates/song/src/track_render.rs `mod disk`, capped 1.5 GB per
project), renders/ 769 MB (named renders like check-1..7 are never pruned: `prune_renders` in
crates/sj/src/song_tools.rs only prunes "song-" and "export-"), sounds/ 199 MB (the two biggest are 87 MB float32
WAVs), 20 song-N.json versions 19 MB (each ~1 MB; gzip makes one ~41 KB).

You own: crates/song/src/store.rs, `mod disk` in crates/song/src/track_render.rs, the render naming/pruning in
crates/sj/src/song_tools.rs (render/export functions only), crates/sj/src/convert.rs, and a new central sound-file
reader (put it where the crates that read project sounds can use it). Small named changes elsewhere are fine.

1. Caches out of the project: render pieces and automatic renders go to `~/Library/Caches/SuperJam/<project id>/`,
   with one size cap for all projects together (LRU, about 3 GB), so a project folder never holds a cache. Renders an
   agent named are kept a while (say the last 5 named per project) and the answer of render_song still prints their
   full path. Exports stay where asked. A project's old tmp/ and renders/ are removed when it is opened (they are
   only caches).
2. Sounds: store project sounds as FLAC (24-bit, or the source's depth if less; afconvert can write FLAC; claxon in
   Cargo.lock reads it) instead of float32/24-bit WAV. Everything that reads a project sound goes through one reader
   that handles FLAC and WAV (track_render, takes, samplers/kits in crates/inst, jam ideas, analyze). Old projects
   keep working: a stored `sounds/x.wav` reference finds `sounds/x.flac` if the WAV was converted. Converting an old
   project's sounds happens when it is opened by `sj` or the window, in the background, without a song version.
3. Versions: write song versions gzipped (`song-N.json.gz`), read both forms, keep every version (they are small then).
   `store.rs` becomes the only reader of version files: `app/src/ui/tracks.rs` reads `song-N.json` directly around
   line 993-1004 (the song worker owns that file: make the smallest change there and name it).
4. Measure your copy before and after (du per folder) and give the numbers. Target: the project folder under
   ~150 MB with every sound intact and a render that sounds the same (compare render_song LUFS per section).
5. Tests for the reader (FLAC and WAV give the same samples), the version round trip (gz and plain), the cache cap.
