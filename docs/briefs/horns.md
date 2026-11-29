# Brief: a trumpet and a saxophone for SuperJam

The owner wants an instrumental jazzy bossa where trumpet, guitar and saxophone trade solos. SuperJam's
built-in instruments (`crates/inst`: bass, synth-bass, keys, organ, guitar, lead, acoustic/nylon, voice) have
no horns. Add two, good enough that a listener hears "trumpet" and "tenor sax" without being told.

## Scope (you own these; nothing else)

- `crates/inst/src/trumpet.rs`, `crates/inst/src/sax.rs` (new), and the lines in `crates/inst/src/lib.rs`
  that list and load them (`list()`, `load()`): names `trumpet` (aliases `horn`, `flugelhorn` may map to a
  softer setting) and `sax` (aliases `tenor-sax`, `alto-sax` as a brighter, higher setting, `saxophone`).
- Tests in `crates/inst/tests/horns.rs`.
- One guide line in `crates/sj/guide/guide.md` (Songs topic) naming the new instruments and that any note part
  (`set_part` on guitar, keys or lead) can use them, so soloists can trade by section or share a section on
  two lanes.
- Write-up `docs/horns.md`; listening files in `~/Library/Application Support/superjam/testdata/horns/`.
- No commits. Never play sound. Keep scratch small (about 5 GB free disk).

## How they should sound (no samples needed; synthesize, as `voice.rs` and `lead.rs` do)

Read `crates/inst/src/lead.rs`, `voice.rs`, `keys.rs` and the `Instrument` trait first.
- Trumpet: bright brass. A buzzing source (band-limited pulse or waveguide with a lip non-linearity), a
  brightness that rises with loudness (soft notes dark and round, loud notes brassy), a short attack with a
  small pitch scoop up into the note, breath noise at the start, delayed vibrato on long notes, a slight
  fall-off at the end of short notes. Range about E3 to D6 (written notes outside it get the warning
  `notes_echo` already gives).
- Tenor sax: reed tone, warmer and breathier than the trumpet, strong low-mid body, a hint of growl on loud
  notes, more breath noise between notes, scoops and delayed vibrato. Range about Ab2 to E5 (alto: Db3 to Ab5).
- Both must follow `vel` (dynamics), sound legato when notes touch (no restart click), and stay free of
  aliasing and clicks. Per-note variation from `seed`, deterministic for the same seed.

## Done means

- `inst::load("trumpet")` and `inst::load("sax")` work; `get_song_options` lists them.
- Tests: pitch within 10 cents across the range, deterministic output, louder `vel` gives a brighter spectrum
  (centroid up), no NaN, no clicks at note joins (largest sample step at a join near the note's own).
- `cargo test -p inst -p song -p sj` passes; `cargo build -p app -p sj` builds.
- Listening files: a short phrase on each at soft and loud, plus the same phrase on `lead` for comparison,
  with a README of what to listen for. Nobody can listen tonight; measure and say so.
- Tell the parent with `--tell` when done: what was built, test result, honest limits.
