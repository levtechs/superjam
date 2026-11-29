# Install and setup

## Requirements

- opencode Desktop **2.2.5** (the plugin uses its experimental GUI plugin API)
- Node 22 or newer
- SuperJam's `sj` program, built from the SuperJam repository:

  ```sh
  cd /path/to/superjam
  cargo build -p sj        # makes target/debug/sj
  ```

## Install

```sh
cd /path/to/superjam/opencode-superjam
ELECTRON_SKIP_BINARY_DOWNLOAD=1 npm install
npm run build
```

Add the folder to the `plugins` array in `~/.config/opencode/opencode.jsonc`, keeping any
existing entries:

```jsonc
{
  "plugins": ["/absolute/path/to/superjam/opencode-superjam"]
}
```

That is the only step. The plugin also registers SuperJam's tools for the agent: it adds a local
MCP server named `superjam` that runs `sj mcp`, so you don't connect anything by hand. If you
already added `sj mcp` yourself under another name, remove that entry so the agent doesn't see
every tool twice.

In a session, open the side panel's **+ → SuperJam**, or run **SuperJam: show the song** from
the command palette. **Settings → Extensions → Plugins** turns the panel on or off.

## Finding `sj` and the session

The panel and the agent's tools look for `sj` in this order:

1. the panel's own setting (the gear at the top right),
2. `$SJ_BIN`,
3. SuperJam's development build, `/Users/lev/code/superjam/target/debug/sj`,
4. `sj` on the `PATH`.

If the setting names a path that doesn't exist, the panel says so instead of quietly using another
`sj`. When nothing is found, the panel shows what to do.

The session folder is the one `sj path` prints, unless `$SJ_SESSION` or the panel's **Session
folder** setting names another. The agent's tools use `$SJ_SESSION` too, so set it before you start
opencode if you want both to use a different folder.

## Settings

The gear at the top right of the panel opens them. They are kept on this computer and apply to
every session.

| Setting | What it is |
|---|---|
| **The sj program** | Full path to `sj`. Blank: `$SJ_BIN`, then SuperJam's own build, then the `PATH`. |
| **Session folder** | The folder SuperJam keeps your music in. Blank: the one SuperJam uses. |

## Environment overrides

| Variable | What it sets |
|---|---|
| `SUPERJAM_PLUGIN_SJ` | The `sj` program the panel uses when its setting is blank |
| `SUPERJAM_PLUGIN_SESSION` | The session folder the panel uses when its setting is blank |
| `SJ_BIN` | The `sj` program, for the panel and the agent's tools |
| `SJ_SESSION` | SuperJam's own session folder override, for both |

## Development

```sh
npm run check     # type-check
npm test          # build, then unit tests and integration tests on temporary session folders
npm run dev       # rebuild the GUI bundle on change
npm run preview   # browser harness at http://127.0.0.1:4319 with a temporary session
npx tsx dev/shoot.ts [song-session]   # retake the screenshots in docs/images
```

The tests and screenshots never play sound: Chrome runs with `--mute-audio`, the preview page's
player is muted, and nothing presses Play. The browser test needs Google Chrome; without it that
test is skipped. Tests that need `sj` are skipped when it can't be found, and the song test is
skipped when `sj` has no song tools.

Server-side changes need the opencode server plugin reloaded, not just a GUI rebuild.

| File | What |
|---|---|
| `src/server.ts` | Registers `sj mcp` for the agent |
| `src/main.ts`, `contract.ts` | Desktop main-process IPC, settings, watching the session |
| `src/backend/jam.ts` | Everything that talks to `sj`: state, decisions, audio, pictures |
| `src/backend/wav.ts` | Turns the exported audio into a small preview for the player |
| `src/model.ts` | The timeline, drafts and activity feed, in plain words |
| `src/timeline.tsx`, `panel.tsx` | The Solid UI |
| `dev/` | The browser harness and the screenshot script |

How it talks to SuperJam:

- It reads with `sj call --json get_state` and, for a song, `get_song_events`, but only when
  `state.json`, `song.json` or `log.jsonl` change.
- Keep, Discard and the strength slider run `sj call --json --as human accept | reject | set_slider`.
  Those are the only tools the panel can call.
- Play runs `export_song_wav` (or `export_wav` for the loop). **Before** turns the newest draft's
  strength to zero, exports, and puts the strength back.
- Pictures are only read from the session's `renders/` folder.
