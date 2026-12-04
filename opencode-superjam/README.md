# SuperJam for opencode

<p align="center"><b>Watch your agent write music, right beside the chat.</b></p>

<p align="center">
  <img src="docs/images/last-tram-to-lapa.png" alt="The SuperJam panel showing the song Last Tram to Lapa: its parts, and each instrument's notes" width="760">
</p>

An [opencode](https://opencode.ai) Desktop plugin for SuperJam. When your agent starts a song or
works on one, the panel shows it, the way SuperJam's own song view does: the parts in order and
each instrument's notes. Press play to hear it. Every change the agent makes shows up as it
happens. Installing the plugin also gives the agent SuperJam's tools.

> **Requires SuperJam.** The panel and the agent both work through SuperJam's `sj` program, which
> comes with the app (`/Applications/SuperJam.app`) or builds with `cargo build -p sj`.

- **[Features](docs/FEATURES.md):** what the panel shows and how to use it.
- **[Install and setup](docs/SETUP.md):** installing, how the panel finds the song, and
  development.
