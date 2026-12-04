# Brief: prove the agent connection end to end inside opencode

The launch story for SuperJam is "you talk to your agent in opencode and it drives the app". So far agents were
tested through a command-line stand-in (`sj call`). Your job: prove the real path, an opencode agent using the
`sj mcp` server, and find what breaks.

Rules: work in `/Users/lev/code/superjam`; owner asleep; no questions; no sound; no commits; never change the
real opencode config under `~/.config/opencode` or `~/.claude*`; edit only `docs/mcp-end-to-end.md` and files in
your scratchpad. Stop by **05:15** (check `date`). Report half-way and at the end with
`~/.claude/skills/opencode-subagents/oc.sh --tell "..."`.

## Set-up (no global config changes)
opencode merges a project-level `opencode.json` from the working folder with the global config. Make a scratch
project folder with an `opencode.json` that adds one local MCP server, for example:
`{"$schema":"https://opencode.ai/config.json","mcp":{"superjam":{"type":"local","command":["/Users/lev/code/superjam/target/debug/sj","mcp","--session","<abs scratch session>"],"enabled":true}}}`
(check the exact keys against `opencode-superjam/src` and its docs, which register the same server, and against
`opencode mcp --help`). Then run child agents in that folder with the skill's wrapper, as documented in
`~/.claude/skills/opencode-subagents/SKILL.md`: `oc.sh -C <scratch project> -m 'claude-agent/sonnet' -a build -t "..." "prompt"`.
Use only `claude-agent/*` models. First confirm with a trivial prompt that the child sees tools named like
`superjam_get_state`; if it does not, find out why (server start error, wrong key, timeout) before going on.
`./target/debug/sj check` says whether SuperJam's own needs are met.

## What to test (each as a fresh child agent, plain-language prompts as the owner would type them)
1. "Make the kick punchier." Expect: it reads the guide or searches, creates a block, the answer carries a
   before/after picture, and the block is a draft in the session (`sj call get_state --session ...`).
2. "The snare sounds thin, make it fatter, and show me what changed." (A word the checks find hard.)
3. "Write me a 16-bar rock song in E minor from scratch: intro, verse, chorus, and render it." Expect song tools,
   a song draft, a render.
4. With a recording: copy `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/rocky-groove.media/track-1-take-1.wav` into the session
   folder as `recordings/riff.wav` and ask "Build a short song around my riff in recordings/riff.wav (it is at
   116 bpm)."
5. Two agents at once on one session (two children started together, different requests): do the answers stay
   sane, does each see the other's changes ("Since your last call ...")?
For each: did the tools appear, how many calls, any tool error or timeout, did pictures reach the model (ask the
child to describe the picture it got, and compare with the PNG saved in `<session>/renders/`), how long, and was
the result installed. Read the child's transcript or output for the tool calls; do not trust its summary alone.

## Report: `docs/mcp-end-to-end.md`
Lead with whether the real path works. Then a table per test (worked / partly / failed, calls, seconds, problems),
then every problem found with the exact error text and where it comes from (opencode, the server in
`crates/sj/src/mcp.rs`, a tool), then what a first-time user must do to connect, as numbered steps you actually
ran. If a step needs something only the owner can do (a login, a permission), say exactly what.
