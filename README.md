# SuperJam

A jam-first studio your agent can drive.

You play. SuperJam listens the whole time, keeps the phrases you like, tightens them, and puts a real
drummer's groove and a bass under them. An AI agent (in opencode, Claude Code or any MCP client) does the
studio work you ask for in plain words: it writes new effects, fills in parts and arranges the song. What
the agent changes arrives as a draft that you keep or undo.

This repository was built in one night (2026-11-28 to 29) as a test of the plan in `docs/plan.md`. Read
`docs/morning-report.md` first: it says what works, what was only measured and never heard, and what is
missing.

## Start

```sh
(cd tools/faust && npm ci)      # once, after cloning: the Faust compiler effects are written in
cargo build -p app -p sj        # the window (target/debug/superjam) and the agent side (target/debug/sj)
./target/debug/sj check         # says whether the drum kit, grooves, bass samples and compiler are found
./target/debug/superjam         # opens the window
```

Then follow `docs/getting-started.md`. To install it like SuperBrick (an app in `/Applications` with its icon,
`superjam` and `sj` commands, and the opencode plugin):

```sh
python3 tools/install.py --plugin
```

To see and hear it before playing anything:

```sh
open docs/tour/tour.mp4              # a 91 s walkthrough made from real window pictures
python3 tools/listen_first.py        # builds listen-first/index.html: the songs and every listening test
open listen-first/index.html
python3 tools/demo_projects.py       # adds four agent-written songs to the project list as "Demo - ..."
```

To connect an agent:

- **opencode**: install the plugin in `opencode-superjam/` (steps in `opencode-superjam/docs/SETUP.md`). It
  adds a SuperJam panel and the tools.
- **Claude Code or another MCP client**: add the command the window shows in its Agents panel, for example
  `claude mcp add superjam -- /path/to/superjam/target/debug/sj mcp`.

The agent follows whichever project the window has open.

## What is here

| Folder | What it is |
|---|---|
| `app/` | The window (`superjam`): Jam, Song, Drums, Loop, Blocks, Mixer and Agents panels; the sound engine. |
| `crates/sj` | The agent side (`sj`): an MCP server and a command line with 41 tools, the agent's guide, ready-made blocks. |
| `crates/pedal` | A block: Faust code compiled to WebAssembly, run in a sandbox, with one slider, safety guards and loudness matching. |
| `crates/render` | Offline rendering, measurements, before/after pictures and the checks every block must pass. |
| `crates/kit` | The drum kit player (multi-microphone samples). |
| `crates/band` | The library of real drummers' grooves, the drummer that follows a phrase, human feel, drum editing, bass styles. |
| `crates/inst` | Built-in instruments: sampled bass, keys, organ, guitar, lead. |
| `crates/song` | The song: sections with their own tempo and meter, parts, takes, order, versions and drafts. |
| `crates/analyze`, `crates/capture` | Reading a recording (tempo, bars, key, chords, notes), the always-on tape, finding phrases, the cleanest pass, tightening. |
| `crates/jam` | Turning a kept phrase into an idea with a band. |
| `crates/bass` | A bass part made from a guitar take. |
| `crates/tone` | Matching a guitar tone to a reference recording. |
| `opencode-superjam/` | The opencode plugin: a panel with the song, drafts and playback. |
| `tools/faust` | The Faust compiler (an npm package) and its libraries. |
| `tools/exp`, `tools/songs` | The experiments and the song-writing agents' briefs. |
| `tools/install.py`, `tools/icon.py` | The Mac app installer (`/Applications/SuperJam.app`, launchers, plugin) and the icon. |
| `tools/listen_first.py`, `tools/demo_projects.py`, `tools/tour` | The listening page, the demo projects and the walkthrough video. |
| `docs/` | The plan, results of every test, reviews by simulated first-time users, licences, the video. |

Data lives outside the repository, in `~/Library/Application Support/superjam/`: projects, the drum kit,
the groove library, bass samples, songs the agents wrote, and listening files.

## State

Nothing is committed yet. A project is a folder (`name.sj`), not yet a single file. See
`docs/morning-report.md` for the full list of what is not done.

Licences of everything used are in `docs/licences.md`. No licence has been chosen for SuperJam itself.
