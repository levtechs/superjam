# The agent connection, tested end to end inside opencode

Tested 2026-11-29, 04:00–04:10, with opencode v2.4.2, `claude-agent/sonnet` child agents (agent `build`), and
`target/debug/sj` (built 03:52). Brief: `docs/briefs/mcp-end-to-end.md`.

## Result: the real path works

An opencode agent with `sj mcp` registered as a local MCP server sees all 39 SuperJam tools, calls them,
gets the pictures as real images, and leaves drafts and songs in the session. All five owner-style requests
finished in 13–56 seconds with no timeouts and no server crashes. Every tool error was a wrong argument name
or a correct refusal, and the agent recovered from each one on its own.

Two things are not right yet:
1. **Two agents on one session are not told about each other's changes.** "Since your last call ..." never
   appears, because both agents count as the same caller, `agent` (see problem 1).
2. **Pictures sent over MCP are not saved.** `sj mcp` sends the PNG inline and writes nothing to
   `<session>/renders/`. Only `sj call` saves PNGs there (problem 2).

In this opencode setup the tools show up through Code Mode as `tools.superjam.<name>` (for example
`tools.superjam.get_state`), not as top-level tools named `superjam_get_state`. opencode's validation errors
still use the name `superjam_<tool>`.

## Results per test

Each test ran as a fresh child agent with its own session folder. The only exception is test 5, where two
children shared one folder. I counted calls from the exported transcript (`opencode session export <id>`, in
`metadata.toolCalls` of each `execute` call), leaving out Code Mode `search` calls. "Seconds" is the time
from the start of `oc.sh` to its exit.

| # | Request | Result | SuperJam calls | Seconds | Picture reached the model | Installed | Problems |
|---|---|---|---|---|---|---|---|
| 0 | Tool check: "List every tool whose name contains 'superjam', call get_state" | worked | 1 | 7 | n/a | n/a | Tools are only in the `superjam` Code Mode namespace (39 tools) |
| 1 | "Make the kick punchier." | worked | 4: get_state, get_guide, search_library, create_block (recipe `transient-shaper`) | 16 | yes. I pulled the PNG out of the transcript and it matches the child's description: title "kick: Punch at +50%", before/after/change spectrograms, white before and orange after in the 1/3-octave and 400 ms panels, orange line a little below the white one in the tail | draft "Punch" on kick at +50% (`sj call get_state`) | none |
| 2 | "The snare sounds thin, make it fatter, and show me what changed." | worked | 4: get_state, get_guide, search_library, create_block (recipe `body-lift`, target snare) | 31 | yes (one image came back; the description is plausible, but I did not open this one) | draft "Fatness" on snare at +50% | none. Here "fatter" became "more body and longer ring" (+37 ms sustain) |
| 3 | "Write me a 16-bar rock song in E minor from scratch: intro, verse, chorus, and render it." | worked | 23: get_state, get_song_options, get_song, set_song ×2, set_section ×6 (3 failed), set_drums ×3, set_bass ×3, set_part ×4, render_song, export_song_wav | 50 | yes. I opened the PNG and it matches the description: "Slow Burn", intro/verse/chorus borders, drums/bass/guitar lanes, eight small keys blocks in the chorus, LUFS −26.0 / −22.9 / −23.0 | song draft "Slow Burn", version 15: intro 4 + verse 4 + chorus 8 bars at 120 bpm, about 0:32. WAV in `renders/` | 3 × opencode argument validation on set_section (problem 3). The render says the chorus is not louder than the verse, and the agent reported this without fixing it |
| 4 | Recording `recordings/riff.wav` (copy of `lupe/projects/rocky-groove.media/track-1-take-1.wav`): "Build a short song around my riff in recordings/riff.wav (it is at 116 bpm)." | worked, after 2 failed rounds | 29: get_state, get_guide, read_recording, keep_phrase ×2, set_song ×2, set_section ×4, set_take ×6, set_drums ×4, set_bass ×4, render_song ×3 | 56 | yes, 3 images: the recording waveform with numbered bars, plus 2 song renders (I did not open these) | song draft "Riff Song", version 10: verse/chorus ×2 + chorus, about 0:57, both kept phrases on the guitar lane. WAVs in `renders/` | 2 × set_section and 2 × set_take failed opencode validation, then 2 × set_take were rejected by SuperJam (problem 3). 1 cascade failure from the bad set_section calls. The render reports mud at 125–250 Hz, a nearly mono mix, and choruses only about 0.5 LU louder than the verses; none of it was fixed |
| 5a | Shared session, at the same time as 5b: "Make the hats less harsh." | worked | 5: get_state, get_guide, search_library, create_block ×2 (1 failed) | 41 | yes (described; I did not open it) | draft "Softer Hats" on hats at +50% | the first create_block was rejected by SuperJam: "the manifest does not fit the format: missing field `params`" (the agent had put `params` beside the manifest, not inside it). Fixed on the next call |
| 5b | Shared session, at the same time as 5a: "Give the bass more growl." | failed, correctly | 4: get_state, get_guide, create_block (rejected), get_song | 31 | no picture (nothing was rendered) | nothing | SuperJam refused: "the target 'bass' is silent in this loop, so nothing can be checked on it." This is right, because the default loop has no bass. The agent explained this and did not overwrite the loop with a song |
| 5c | Shared session, second pair, at the same time as 5d: "Put the guitar through a crunchy amp" (and report any mention of other people's changes) | worked | 4: get_state, search_library, create_block (recipe `amp-crunch`), get_state | 26 | yes | draft "Crunch Amp" on guitar | No "Since your last call" note. The agent only spotted 5d's "Snare Snap" by reading get_state (rev went from 1 to 3) |
| 5d | Shared session, at the same time as 5c: "Make the snare snappier" | worked | 4: get_state, get_guide, search_library, create_block (recipe `transient-shaper`) | 26 | yes | draft "Snare Snap" on snare | No "Since your last call" note. The child said its first `execute` failed because of a wrong tool name, but the transcript has no failed call, so I could not confirm this |

After the second pair, the shared session held all three blocks (snare, hats, guitar), so nothing was lost
to the concurrent writes. The two agents' answers stayed sensible.

## Problems found

### 1. Agents sharing a session never see each other's changes
- What happened: in 5c/5d, both agents made changes during the other's run. Neither got
  "Since your last call, the human (or another agent): ...". 5c said: "No tool answer said so in words."
- Where it comes from: `crates/sj/src/tools.rs:230` names the caller
  `s(args, "as").or(default_as).unwrap_or_else(|| "agent".to_string())`, and `song_tools.rs:205` does the same.
  opencode starts **one** `sj mcp` process per configured server and project folder (ps showed one process for
  `s5` while two sessions used it). The process has no `--as`, and agents do not pass `as` unless told to, so
  both are `agent`. They share one `seen-agent.json`. Whoever calls last overwrites the snapshot, so
  `human_news` (`tools.rs:354`) finds `seen.rev == now.rev` and says nothing.
- Proof that names fix it: with `sj call ... '{"as":"alice"}'` then `set_slider` as `bob`, alice's next
  get_state began "Since your last call, the human (or another agent): - moved the Softer Hats (hat-soften)
  slider from +50% to +30%".
- Possible fixes, not tried: give each MCP connection its own identity (for example from the `initialize`
  `clientInfo` plus a counter), or tell agents in `INSTRUCTIONS` (`mcp.rs:11`) to always pass `as`. Note that
  in opencode all sessions in one folder share one connection, so a per-connection identity alone would
  not separate them either.

### 2. Pictures over MCP are not saved to `renders/`
- `mcp.rs:40-43` sends each picture as an MCP `image` item and never writes it to disk. `sj call` writes
  `renders/<tool>-<ms>-<n>.png` (checked: `render_and_measure` via `sj call` wrote one in `s1/renders/`). After
  the MCP tests, `renders/` held only WAVs, so there was no PNG to compare against.
- How I checked anyway: opencode keeps each image in the transcript as a `file` item with a
  `data:image/png;base64,...` uri. I decoded the images from tests 1 and 3, and both matched what the child
  said it saw.
- If the owner or the app panel needs to see what the agent saw, `mcp.rs` should save the PNG as `sj call`
  does.

### 3. Wrong argument names (opencode validation), all recovered
These come from **opencode**, which checks arguments against the tool's `inputSchema` before calling
`sj`. The exact text was:
```
Invalid arguments for tool "superjam_set_section":
- section: Missing key

Arguments provided:
{ "id": "intro", "bars": 4, "tempo": 120, "chords": "Em Em C D" }

Update the arguments and call the tool again.
```
- set_section: the agent sent `id` (test 3) or `name` (test 4) for the section name. The field is `section`.
- set_take: the agent sent only `file`, and opencode said `take: Missing key`. On the next try it sent the path
  as `take` with no `file`, and **sj** (`song_tools.rs`) answered: "take 'takes/t1.wav' is new in 'verse': give
  `file` (a WAV in the session folder, e.g. takes/t3.wav) and `lane` (guitar, lead, bass, keys or voice)".
  The third try (`take:"t1", file:"takes/t1.wav"`) worked.
- Knock-on errors from sj after the failed set_section calls (agents batch calls in one Code Mode script):
  "the order names 'verse' but there is no such section. Create it with set_section, or use one of:"
  (nothing follows the colon when there are no sections, so the message looks cut off), and "no section
  'verse'. Sections: none yet. Create it with set_section first".
- Fix to consider: accept `name`/`id` as aliases for `section` in set_section, and let set_take infer
  `take` from `file` when `take` is missing. Both mistakes came up independently in two runs.

### 4. Manifest placed at the top level (sj, recovered)
Test 5a's first create_block put `id/name/target/slider/params/options` beside `code`, not inside `manifest`.
sj answered: "the manifest does not fit the format: missing field `params`. get_guide with topic "Manifest"
shows a full example". The message is accurate but does not mention the real mistake, which was the fields
being outside `manifest`. The agent worked that out on the next try.

### 5. `opencode mcp list` says nothing is configured
In the scratch project, `opencode mcp list` and `opencode mcp list --standalone` both printed
`No MCP servers configured`. Even the global composio and chrome-devtools servers were not listed. Yet
`opencode debug config` showed the project `opencode.json` merged as `mcp.servers.superjam`, and every child
session got the tools. A first-time user who checks with `mcp list` will wrongly think the set-up failed.
This comes from opencode, not SuperJam.

### 6. Smaller notes
- opencode v2.4.2 accepts the v1 shape `{"mcp":{"superjam":{"type":"local","command":[...],"enabled":true}}}`
  and rewrites it internally to `mcp.servers.superjam` with `disabled:false`. These are the same keys the
  plugin uses in `opencode-superjam/src/server.ts`, so no change is needed.
- `sj mcp` processes keep running after the sessions end, because opencode's background service holds them.
  The process from the first tool check was still alive later. This is harmless, but a rebuilt `sj` is only
  picked up once that service restarts the server.
- `opencode-superjam/docs/SETUP.md` asks for opencode Desktop 2.2.5, but 2.4.2 is installed. I did not test
  the plugin route (it needs a change to the global config, which the brief forbids). I tested only the
  project-level `opencode.json` route.
- I did not check whether the server's `instructions` text (`mcp.rs:11`) reaches the model. The agents
  behaved as it says (get_state first, guide before the first block, search_library before writing), but the
  guide text in the tool descriptions says the same thing.
- Musical quality was not judged; that needs ears. The render checks did flag real issues in tests 3 and 4
  (chorus not louder, muddy and mono mix), and the agents reported them but did not act on them.

## Connecting for the first time (steps I actually ran)

1. Build `sj`. It was already built at `target/debug/sj` (03:52); I did not rebuild it. Normally:
   `cargo build -p sj`.
2. Check the machine: `./target/debug/sj check`. It printed "Everything SuperJam needs is here." (Node,
   Faust, kit, grooves, bass samples) and a note that no project had been opened yet.
3. In the folder you will run opencode from, create `opencode.json`:
   ```json
   {"$schema":"https://opencode.ai/config.json",
    "mcp":{"superjam":{"type":"local",
      "command":["/Users/lev/code/superjam/target/debug/sj","mcp","--session","/absolute/path/to/session"],
      "enabled":true}}}
   ```
   Without `--session`, the server works on whatever project the SuperJam window has open. The session
   folder is created on the first call.
4. Optional: `opencode debug config` in that folder shows the `superjam` entry. Do not rely on
   `opencode mcp list`, which says "No MCP servers configured" (problem 5).
5. Start opencode in that folder and ask something. For example, I ran
   `oc.sh -C <folder> -m claude-agent/sonnet -a build "List every tool ... superjam ... call get_state"`;
   it listed the 39 tools and quoted get_state's first line ("Loop: 4 bars at 117 bpm. ...") in 7 seconds.
6. Optional, for a recording: copy the WAV into `<session>/recordings/` and name it in the request.

Nothing in this path needed the owner: no login or permission prompt appeared, and the `claude-agent`
account was already signed in. The plugin route in `SETUP.md` needs one owner step: adding the plugin folder
to `plugins` in `~/.config/opencode/opencode.jsonc`. I did not do that (forbidden by the brief), so that route
is untested.

## Files
Scratchpad `/private/tmp/claude-501/-Users-lev-code-superjam/aa069cb1-96bb-4980-b9e7-80652b33d5f8/scratchpad/`:
`p1`–`p5` (project folders with `opencode.json`), `s1`–`s5` (session folders), `out-*.txt` (child replies),
`tr-*.json` (exported transcripts), `img-*.png` (pictures decoded from the transcripts), `analyze.py` and
`extract.py`.
