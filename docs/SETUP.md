# Setting up locally

To just use SuperJam, [download the latest release](https://github.com/levtechs/superjam/releases/latest). This page covers building it from source on your Mac.

## Build from source

You need macOS, [Rust](https://rustup.rs) 1.95, Node 20 or newer with npm, and Python 3.

```sh
git clone https://github.com/levtechs/superjam.git
cd superjam
python3 tools/install.py
```

The installer builds the window and `sj` in release mode and makes `/Applications/SuperJam.app`. Inside it are
the window, `sj`, the Faust compiler (Faust is the language blocks are written in), the built-in drum kits, the
`superjam` Python package and the skills. Then it:

- signs the app ad hoc (`codesign --sign -`). That is a signature made on your own Mac, not one registered with
  Apple, and it is enough for macOS to remember that you allowed the microphone;
- writes two launchers, `~/.local/bin/superjam` and `~/.local/bin/sj`;
- links each skill into `~/.claude/skills` (a real folder already there is left alone);
- removes `target/release` to save space, and runs `sj check`.

Useful flags:

| Flag | What it does |
| --- | --- |
| `--plugin` | Also builds the opencode plugin and adds it to `~/.config/opencode/opencode.jsonc` (keeping a backup) |
| `--dev` | Debug build |
| `--no-build` | Packs what is already built |
| `--dir DIR` | Installs the app somewhere other than `/Applications` |
| `--prefix DIR` | Puts the launchers in `DIR/bin` instead of `~/.local/bin` |
| `--no-launchers` | Skips the launchers |
| `--force` | Replaces `superjam` or `sj` commands the installer didn't make |
| `--keep-build` | Keeps `target/release` |

### Sounds that are not in the repo

The drum kit, the drummers' grooves and the sampled bass are downloaded separately into
`~/Library/Application Support/superjam`. `sj check` lists each one, says whether it is there and how to get it:

| What | Where it goes | Where it comes from |
| --- | --- | --- |
| Drum kit (Naked Drums) | `kits/naked-drums/Wilkinson Audio/Naked Drums` | [WilkinsonAudio.NakedDrums](https://github.com/sfzinstruments/WilkinsonAudio.NakedDrums) |
| Drum grooves | `grooves/groove` (with its `info.csv`) | The Groove MIDI Dataset |
| Bass samples | `instruments/growlybass` | [karoryfer.growlybass](https://github.com/sfzinstruments/karoryfer.growlybass) |
| Electric guitar samples | `instruments/freepats-electric-guitar-FSBS-clean` | [freepats/electric-guitar-FSBS-clean](https://github.com/freepats/electric-guitar-FSBS-clean) |
| Nylon guitar samples | `instruments/freepats-spanish-classical-guitar` | [freepats/spanish-classical-guitar](https://github.com/freepats/spanish-classical-guitar) |

Without the bass or guitar samples, those instruments are synths. `sj check` doesn't list the two guitars yet.
The [superjam-setup skill](../skills/superjam-setup/SKILL.md) downloads all of these for you: ask your agent to follow it.

```sh
sj check
```

`sj check` also checks Node and the Faust compiler and its libraries, prints the project the window has open, and
exits with an error if anything is missing.

## Where files live

| What | Where |
| --- | --- |
| The app | `/Applications/SuperJam.app` |
| Launchers | `~/.local/bin/superjam`, `~/.local/bin/sj` |
| Data (kits, grooves, instruments, settings) | `~/Library/Application Support/superjam` (move it with `SJ_DATA`) |
| Projects | `~/Library/Application Support/superjam/projects/Name.sj` (move them with `SJ_PROJECTS`) |
| Which project the window has open | `~/Library/Application Support/superjam/current` |
| Backups | `~/Library/Application Support/superjam/backups` |
| Plugin play cache | `~/Library/Caches/opencode-superjam` |

A project folder holds `state.json` (blocks, mix, loop), `song.json` and every earlier version of the song,
`accepted-song.json` (what you last kept), `ideas.json`, `takes/` (your recordings), `blocks/`, `log.jsonl`,
`renders/` and `exports/`. Change a project through the window or the tools, not by hand: the window and agents
watch the folder, and a hand edit skips the checks and the undo history.

## Layout

| Folder | What is in it |
| --- | --- |
| `app/` | The window, with the sound engine |
| `crates/sj` | The MCP server and command line, the agent's guide, ready-made blocks |
| `crates/pedal` | Blocks: Faust code compiled to WebAssembly and sandboxed, with one slider, guards and loudness matching |
| `crates/render` | Rendering offline, measurements, pictures and checks |
| `crates/kit` | The drum kit player |
| `crates/band` | Grooves, the drummer, human feel, drum editing, bass styles |
| `crates/inst` | Sampled bass, keys, organ, guitar and lead |
| `crates/song` | The song model |
| `crates/analyze`, `crates/capture` | Reading a recording, and the tape |
| `crates/jam` | A kept phrase becomes an idea with a band |
| `crates/bass` | A bass part from a guitar take |
| `crates/tone` | Tone matching |
| `python/superjam` | The `superjam` package for song scripts |
| `opencode-superjam/` | The opencode plugin |
| `skills/` | The superjam-foundations skill |
| `assets/kits` | Built-in drum kits |
| `tools/faust` | The Faust compiler |
| `tools/exp`, `tools/songs` | Experiments and song briefs |
| `tools/install.py`, `tools/icon.py` | The installer and the icon |
| `tools/listen_first.py`, `tools/demo_projects.py`, `tools/tour` | The listening page, the demo projects, the walkthrough |
| `docs/` | The plan, results, status log and these docs |

## Development

For a debug build without installing:

```sh
(cd tools/faust && npm ci)
cargo build -p app -p sj
./target/debug/sj check
./target/debug/superjam
```

Tests:

```sh
cargo test --workspace --no-fail-fast   # about 3 minutes
cargo test -p app                       # the window only
cd opencode-superjam && npm run check && npm test && npm run build
```

Rules for working on a 16 GB Mac (the full list is in [AGENTS.md](../AGENTS.md)):

- Run one heavy process at a time. Don't run renders (`render_song`, `export_song_wav`, `measure_tracks`,
  `sj run`) in parallel with each other or next to builds and tests. `sj` waits its turn on a lock file and stops
  if it would use more than a third of the memory (`SJ_MAX_MEM_GB` changes the limit).
- Tests must never play sound or open the microphone.
- `cargo run -q -p app --example drive -- SCRIPT --projects DIR --out DIR` drives the real window from a script
  and saves pictures of it, without sound.

## Verify

```sh
sj check
sj path
```

`sj check` should list nothing missing, and `sj path` prints the project folder the tools will use. Then open
SuperJam, press **Play** and check that the practice drummer plays.