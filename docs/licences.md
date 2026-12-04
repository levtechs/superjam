# Licence ledger

What SuperJam uses, under what terms, and what each one would mean if the app is ever sold. Nothing here
limits the tests; it is a record so that a later decision to open-source or to sell is an informed one.
Checked on 2026-11-29. Where a line says "per its page", I read the licence on the project's page or in
its files and did not check further.

## Short version

- **Rust code we depend on** (485 packages): all permissive (MIT, Apache-2.0, BSD, Zlib, ISC, Unlicense),
  with four exceptions that do not bind us, listed below.
- **The sound-program compiler** (Faust) is LGPL and runs as a separate helper program, so it does not
  bind the app. Its **libraries** are mixed: most functions are permissive, 37 are GPL or AGPL. A block
  that uses one of those now carries a warning.
- **Sounds and grooves**: the drum kit and the groove library need a credit line (CC BY 4.0). The bass
  and the sampled guitars are public domain (CC0).
- **To sell SuperJam**, three things would need attention: ship the Faust compiler in a way that meets
  the LGPL (or replace it), keep GPL-tagged library functions out of blocks that ship with the app, and
  show the credit lines. None of this blocks an open-source release.

## Code

| What | Version | Licence | Used for | If sold |
|---|---|---|---|---|
| Rust crates, 481 of 485 | | MIT, Apache-2.0, BSD, Zlib, ISC, Unlicense, BSL-1.0 | everything | Include their notices. |
| `wasmtime` | 48.0.10 | Apache-2.0 with LLVM exception | runs each block's code in a sandbox | Fine. |
| `cpal` | 0.18.2 | Apache-2.0 | sound in and out | Fine. |
| `eframe`, `egui` | 0.36.2 | MIT or Apache-2.0 | the window | Fine. |
| `egui_dock` | 0.21.1 | MIT | movable panels | Fine. |
| `beat-this` | 1.1.0 | MIT | finding beats in a recording | Fine; model weights are MIT per its page. |
| `epaint_default_fonts` | 0.36.2 | also OFL-1.1 and Ubuntu Font Licence | the built-in fonts | Fine; keep the font notices. |
| `colored` | 2.2.0 | MPL-2.0 | terminal colours, pulled in by another crate | Fine unmodified. |
| `self_cell` | 1.3.0 | Apache-2.0 or GPL-2.0 | pulled in by another crate | We take the Apache-2.0 choice. |
| `r-efi` | 6.0.0 | MIT, Apache-2.0 or LGPL | pulled in by another crate | We take MIT. |
| `@grame/faustwasm` (the Faust compiler) | 0.23.0, Faust 2.95.0 | LGPL-2.1 | turns a block's source text into a wasm module; run as a separate Node program in `tools/faust` | Allowed if users can swap in their own copy and we say where the source is. It also means SuperJam needs Node today; bundling the compiler is a later job. |
| Faust libraries (55 files in `tools/faust/libs`) | 2.95.0 | per function, see below | building blocks inside generated blocks | See below. |

The plan also names pieces not yet used: `nam-rs` (MIT) for amp captures, `fft-convolver` (MIT),
`signalsmith-stretch` (MIT), Basic Pitch (Apache-2.0). Rubber Band, aubio, Chordino, madmom's models,
Essentia, pedalboard and DawDreamer were ruled out or kept out of the app because they are GPL, AGPL or
non-commercial.

### Faust library functions

Each function in the Faust libraries declares its own licence, and the compiler reports which ones a
program pulled in. SuperJam stores that list with every block (`block.json`) and warns when it includes
a share-alike one.

| Licence tag | Functions | Meaning for a block that uses it |
|---|---|---|
| STK-4.3 | 272 | Permissive. |
| MIT | 192 | Permissive. |
| LGPL 2.1 or later with the Faust exception | 33 | The exception lets generated code be used under any terms. |
| Apache-2.0, ISC, BSD-3-Clause | 10 | Permissive. |
| LGPL without the exception | 10 | Share-alike for that function's code. |
| GPL-3.0-only | 33 | The block's compiled code is bound by the GPL. |
| GPL-2.0-or-later | 2 | Same. |
| AGPL-3.0-only | 2 | Same, plus network use. |

The GPL and AGPL ones are, in full: in `compressors.lib` the `*_compression_gain_*`,
`FFcompressor_N_chan`, `FBcompressor_N_chan`, `FBFFcompressor_N_chan`, `RMS_FB*`, the `expander*` and
`peak_expansion_gain_*` families, `limiter_lad_*`, `ratio2strength` and `strength2ratio`; in
`reverbs.lib` `vital_rev` and `kb_rom_rev1` (and `jprev`, `greyhole` through their demos); in
`basics.lib` `parallelOp`, `parallelMax`, `parallelMin`, `parallelMean`, `parallelRMS`, `processArray`
and `tabulateNd`.

What was measured: the 24 blocks agents wrote in the reliability run pulled in 296 library functions,
every one under STK-4.3, MIT or LGPL with the Faust exception. None of the 14 built-in recipes uses a
GPL-tagged function. The guide steers agents to `co.compressor_mono` and the envelope followers in
`an.`, which are permissive.

A block a person makes for their own songs is theirs to use whatever it pulls in. The warning matters
only for blocks that would ship inside SuperJam.

## Sounds and data

| What | Licence | Where it is | Used for | Credit needed |
|---|---|---|---|---|
| Naked Drums, Wilkinson Audio | CC BY 4.0 (licence file in the download) | `~/Library/Application Support/superjam/kits/naked-drums` (1.2 GB) | the drum kit: 16 microphones, several loudness layers and round-robin takes | Yes: name Wilkinson Audio and the licence. |
| Groove MIDI Dataset, Google Magenta | CC BY 4.0 per its page | SuperJam's copy, `~/Library/Application Support/superjam/grooves` (1,150 performances) | real-drummer grooves and fills; the timing and loudness model for human feel | Yes. |
| Growlybass, Karoryfer Samples | CC0 per its page | `~/Library/Application Support/superjam/instruments/growlybass` (about 340 MB) | the sampled bass | No. |
| FreePats Electric Guitar FSBS (clean), version 2026-08-07 | CC0 (README in the download) | `~/Library/Application Support/superjam/instruments/freepats-electric-guitar-FSBS-clean` (127 MB), from github.com/freepats | the electric guitar ("guitar"): a Fender, bridge pickup, through a clean amp; two loudness layers, four takes | No. |
| FreePats Spanish Classical Guitar, 2019-06-18 | CC0 (README in the download) | `~/Library/Application Support/superjam/instruments/freepats-spanish-classical-guitar` (5 MB), from github.com/freepats | the nylon guitar ("nylon-guitar") | No. |
| FreePats Electric Bass YR, 2019-09-30 | CC0 (README in the download) | `~/Library/Application Support/superjam/instruments/freepats-electric-bass-YR` (6 MB) | not played; a reference for measuring the bass | No. |
| GuitarSet | CC BY 4.0 per its page | `~/Library/Application Support/superjam/testdata/guitarset` | testing only: checking beat, chord and note reading against labelled guitar recordings | Not shipped. |
| The owner's recordings in lupe | the owner's | `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/*.media` | testing only | |
| Salamander drum kit (lupe's old kit) | CC BY-SA 3.0 per one page | lupe's folder | not used by SuperJam | |

Keys, organ, lead and the steel-string acoustic guitar (and the electric and nylon guitars when their
samples are not installed) are synthesised by our own code and carry no outside licence.

## Services used in tests only

- A Gemini listening model judged unlabeled before/after clips in the blind direction test. It is not
  part of the app.
- The same model was asked to judge the three agent-written songs, the drummer trios and the bass-from-guitar
  clips (`docs/listening-check.md`). Three of those bass-from-guitar sets were made from the owner's own
  recordings (`bassa`, a line from `jam-4`, a lead from `jam-7`), so short clips of his playing, dry and turned
  into bass, were sent to that service through the local setup he already uses for image generation. Nothing
  else of his left the machine. The model proved unreliable as a judge, so it is not used for anything now.
- Claude models, through opencode, acted as the sound-designing agent in the experiments.

## Not decided

- The licence SuperJam itself is released under. Nothing above forces a choice.
- SuperBrick's repository has no licence file. SuperJam copies ideas and some code patterns from it
  (drafts, the MCP front end). Both are the owner's, so this is only a note to pick licences together.
