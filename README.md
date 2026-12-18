<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="app/assets/wordmark.png">
    <img src="app/assets/wordmark-light-bg.png" alt="SuperJam" width="420">
  </picture>
</p>

<p align="center"><b>A jam-first studio your agent can drive.</b></p>

<p align="center">
  <img src="docs/images/app.jpg" alt="SuperJam playing a song: the timeline, blocks, mixer and the agent's activity" width="800">
</p>

SuperJam is a Mac app for a guitarist who wants to make songs. You play, and it listens the whole time. Press
**K** after a phrase you liked: SuperJam keeps it, tightens the timing a little, works out its tempo, key and
chords, and puts a real drummer's groove and a bass under it. An AI agent (in opencode, Claude Code or any MCP
client) does the studio work you ask for in plain words: it writes new effects, fills in parts and arranges the
song. What the agent changes arrives as a draft that you keep or undo.

- **[Features and controls](docs/FEATURES.md):** a tour of the app, with screenshots.
- **[opencode plugin](opencode-superjam/):** a live view of the song beside an opencode chat.
- **[Using it with an agent](docs/AGENTS.md):** connecting Claude Code, opencode or another MCP client, and
  installing the [superjam-foundations skill](skills/superjam-foundations).
- **[Setting up locally](docs/SETUP.md):** building from source, the drum kit and samples, where files live,
  and development.

There is no download: build it from source with `python3 tools/install.py`
([SETUP.md](docs/SETUP.md)). The app runs on macOS only. It is signed only on your own Mac (an ad hoc signature), so
it isn't registered with Apple. The drum kit, the drummers' grooves and the bass samples are not
in the repository; `sj check` says which are missing and where to get them.

**First launch:** macOS asks whether SuperJam may use the microphone the first time you press **Listen**.

> Experimental. Most of SuperJam was built and checked by agents that cannot hear, through automated tests,
> measurements and simulated first-time users. [docs/morning-report.md](docs/morning-report.md) and
> [docs/status.md](docs/status.md) say what was checked and what is missing.

Licences of everything SuperJam uses are in [docs/licences.md](docs/licences.md). No licence has been chosen for
SuperJam itself.