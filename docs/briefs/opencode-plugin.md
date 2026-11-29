# Brief: the SuperJam panel for opencode

You are building `opencode-superjam`: an opencode Desktop plugin that shows, beside the chat, what the
agent is doing to the owner's music in SuperJam. It is the sibling of the SuperBrick plugin at
`/Users/lev/code/lego/opencode-superbrick`, which you should read first and mirror in structure, build
setup, tests and docs. That plugin got the owner's last project a lot of attention, so this one matters.

The owner is asleep. Nobody can answer questions or approve anything. Decide and keep going.

## What SuperJam is

A jam-first music app (Rust, repo `/Users/lev/code/superjam`). The person plays; an agent that cannot
hear is the sound engineer. The agent works through an MCP server, `sj mcp`, and every tool is also
reachable from the shell as `sj call TOOL '{json}'`. Read `docs/plan.md` for the whole idea and
`sj tools` for the tool list (`/Users/lev/code/superjam/target/debug/sj`; build it with
`cargo build -p sj` if it is missing).

Two things exist today:

- **Blocks.** A block changes one sound in one way and has one strength slider (-100% to +100%, or 0 to
  100%) and up to two small options. The agent writes each block as a small sound program; the app
  compiles and checks it. A block the agent made is a **draft** until the person keeps or discards it.
  Blocks sit in chains on targets: kick, snare, hats, toms, overheads, room, bass, guitar, keys, lead,
  drums (whole kit) and master.
- **Songs.** Another worker is adding these right now: sections (verse, chorus, …) each with its own
  tempo and metre, parts per instrument, and tools for the agent to write and change them. When that
  work lands, `sj tools` will list the song tools and `docs/song-results.md` will describe them. If
  they are not there when you start, build the block and activity parts first and check again every
  few minutes. Do not edit the song worker's files.

Everything lives in a session folder (`sj path` prints it; `$SJ_SESSION` overrides it): `state.json`
with a `rev` number that goes up on every change, `blocks/<id>/v<N>/`, `renders/` with pictures and
audio the tools made, and `log.jsonl`, one line per tool call and build attempt.

## What the panel shows

The owner's words: "can show music timeline and maybe a couple other things, very NOT confusing, point
to work together with agent so def not all of the features superjam will have but kind of a
subcomponent of it".

So: few things, each obvious at a glance.

1. **The song timeline**, across the top, the main thing. Sections as labelled coloured spans with bar
   numbers; one lane per instrument with its parts drawn small (drum hits as ticks, notes as a tiny
   piano roll); a playhead. Anything the agent changed since the person last looked is marked so the
   eye lands on it. When there is no song yet, show the loop the session plays instead (4 bars) and say
   in one line what to ask the agent for.
2. **Listen.** One play button that plays what the timeline shows (use the tool that exports audio and
   an audio element), with the playhead moving. A "before / after" toggle when the newest change is a
   draft.
3. **What the agent wants you to decide.** Drafts, each with one line in plain words of what it is, a
   Keep and a Discard button, and for a block its strength slider so the person can try it before
   deciding. Changes made in the panel go through `sj call` as the human (`--as human`).
4. **What the agent is doing**, a short activity feed in plain words ("made Kick Punch", "tried twice:
   the first made the kick spikier"), built from `log.jsonl`, and the newest before/after picture a
   tool produced.

Leave out everything else. No mixer, no file browser, no settings page beyond what SuperBrick's has.

Words on screen are for a musician who has never produced music: no "compressor", "LUFS", "manifest",
"wasm", "target". Say "sound" or the instrument's name; say "strength", "keep", "discard".

The look should belong next to SuperBrick's panel and inside opencode: same layout habits, flat, no
gradients. SuperJam's accent is orange `#FF7A2F`; drafts are amber. The desktop app's colours per
instrument are in `app/src/widgets.rs` (`target_colour`).

## How it talks to SuperJam

- Read state by calling `sj call --json get_state` (prints one JSON object: `ok`, `text`, `data`,
  `pictures` with `caption` and `path`). Poll cheaply by watching the `rev` in `state.json`.
- Act by calling `sj call --json --as human TOOL '{...}'`.
- Find the binary from a setting, then `$SJ_BIN`, then `/Users/lev/code/superjam/target/debug/sj`, then
  `sj` on the path. Say clearly in the panel when it cannot be found and how to fix that.
- Register the `sj mcp` server for the agent the way the SuperBrick plugin registers its server, so
  installing the plugin is the only step.

If you need something from `sj` that is missing (a field in the state, a cheaper way to get the song as
data, audio for a time range), do not edit `crates/`. Tell the lead with `--tell`, saying exactly what
you need, and work around it meanwhile.

## Rules for tonight

- Work only inside `/Users/lev/code/superjam/opencode-superjam/`. Read anywhere.
- **No sound.** The laptop is in a bedroom at volume zero and must stay silent: never play audio, in
  tests or otherwise. Mute any audio element in tests and screenshots.
- Do not change opencode's real configuration, install the plugin into the owner's opencode, or touch
  `~/.config/opencode`. To try the plugin inside opencode, use a throwaway configuration folder.
- No git commits. No downloads beyond npm packages the SuperBrick plugin already uses.
- Nothing may need a permission prompt or a login.

## Done means

- `npm run check` and `npm test` pass, with tests in the style of the SuperBrick plugin's, including one
  that drives the panel against a real session folder made with `sj call` (create a block from a
  recipe, see it as a draft, keep it, see the feed change).
- `docs/FEATURES.md` with real screenshots of the panel in each state (empty, loop with drafts, a song),
  and `docs/SETUP.md` with the exact install steps, as in the SuperBrick plugin.
- A `README.md` in the same shape as SuperBrick's.
- Look at your own screenshots as a first-time user would and fix what is confusing before you finish.
  Then do it once more.

## Reporting

Tell the lead at the halfway point and when blocked:
`~/.claude/skills/opencode-subagents/oc.sh --tell "message"`. Your final message must say what works,
what you tested and how, what you decided, and what is not done or not verified.
