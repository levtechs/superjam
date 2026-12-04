# Install and setup

## Requirements

- opencode Desktop **2.2.5** (the plugin uses its experimental GUI plugin API)
- Node 22 or newer
- SuperJam: the app in `/Applications`, or `sj` built from the SuperJam repository with
  `cargo build -p sj`

## Install

```sh
cd /path/to/superjam/opencode-superjam
ELECTRON_SKIP_BINARY_DOWNLOAD=1 npm install
npm run build
```

Add the folder to the `plugins` array in `~/.config/opencode/opencode.jsonc`, keeping any
existing entries. opencode picks it up when the file is saved:

```jsonc
{
  "plugins": ["/absolute/path/to/superjam/opencode-superjam"]
}
```

That is the only step. The plugin also gives the agent SuperJam's tools: it adds a local MCP server
named `superjam` that runs `sj mcp`. If you already added `sj mcp` yourself under another name,
remove that entry so the agent doesn't see every tool twice.

In a session, open the side panel's **+ > SuperJam**, or run **SuperJam: show the song** from the
command palette.

## How the panel finds the song

The panel follows the newest SuperJam project, a folder ending in `.sj`, that the session's tool
calls name in their input or result, once the folder holds a song. That covers `sj run song.py`
with `SJ_SESSION=...` or `--session ...` (after `cd`, `$PWD` and the command's own variables),
scripts that create a project, and file edits inside one. A call to SuperJam's own tools (directly
or from Code Mode), or `sj` without a project named, works on the project open in the SuperJam
window, so the panel shows that one.

When the panel opens on a chat, it first reads the chat's earlier messages, newest first, and the
chats of its subagents and of the chat it was forked from, so a chat that has worked on a song for
hours opens on that song. A chat that only ever used the window's project opens on whatever the
window has open now, since that is all it named. From then on, the server half of the plugin
reports each call as it happens.

Each session remembers its project, so reopening the session shows the same song. A new session
starts empty.

## Finding `sj`

In this order: `$SUPERJAM_PLUGIN_SJ` (the panel) or the `sj` option (the agent's tools), `$SJ_BIN`,
`/Applications/SuperJam.app/Contents/MacOS/sj`, SuperJam's development build
(`/Users/lev/code/superjam/target/debug/sj`), then `sj` on the `PATH`.

## Options

Give them in the `plugins` entry as
`{ "package": "/path/to/opencode-superjam", "options": { ... } }`:

| Option | What it does |
|---|---|
| `sj` | Path to the `sj` program for the agent's tools |
| `session` | A project folder for the agent's tools (otherwise `$SJ_SESSION`, otherwise the window's) |
| `mcp: false` | Don't register SuperJam's tools (if you add `sj mcp` yourself) |

## How it talks to SuperJam

- It reads the project's `song.json` when it changes. For the notes of the band's parts it copies
  `song.json` into a temporary folder of its own and asks `sj call --json get_song_events` there,
  so showing a song writes nothing into its project.
- Play runs `export_song_wav` on the project, as the SuperJam window does when you export (made
  `--as window`, so SuperJam doesn't list it as the agent's work). The sound goes to
  `~/Library/Caches/opencode-superjam`, is converted to a small AAC file, and is played from there.
  The cache keeps the song playing now and up to five others. Two panels on the same song share
  one render, and `sj` runs one render at a time on the Mac: a second one waits for the first.
- **Open in SuperJam** starts the app on the project. If the app is already open on another
  project, a second window opens.
- It never changes the song.

## Development

```sh
npm run check     # type-check
npm test          # build, then unit tests, and integration tests on copies of SuperJam's demos
npm run dev       # rebuild the GUI bundle on change
npm run preview   # browser harness at http://127.0.0.1:4319
npx tsx dev/shoot.ts [Song.sj ...]   # retake the screenshots in docs/images (SHOOT_OUT=dir to write elsewhere)
```

In the preview, `SUPERJAM_DEMO_PROJECT=/path/Song.sj` starts on a song, and a POST to
`/api/mention` with `{"path": "/path/Song.sj"}` plays the agent naming a project.

The tests and screenshots never play sound: Chrome runs muted and nothing presses play. The render
test runs only with `SUPERJAM_TEST_RENDER=1`. Browser tests need Google Chrome and are skipped
without it, as are tests that need `sj`.

Changes to `src/server.ts` or `src/activity.ts` take effect after `/reload` in opencode; GUI
changes need `npm run build` and the window reloaded.

| File | What |
|---|---|
| `src/server.ts`, `activity.ts`, `rpc.ts` | Registers `sj mcp`, notes the projects each session's tool calls name |
| `src/main.ts`, `contract.ts` | Desktop main process: one follower per session, remembered per session |
| `src/backend/follow.ts` | Picks the project, reads the song, renders and opens it |
| `src/backend/sj.ts` | Finding `sj`, the app and the window's project |
| `src/song.ts` | Song layout: parts, rows, notes, names and colours as SuperJam draws them |
| `src/panel.tsx`, `styles.ts` | The Solid UI |
| `dev/` | The browser harness and the screenshot script |
