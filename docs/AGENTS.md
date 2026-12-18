# Using SuperJam with an agent

An agent (the AI you chat with in opencode, Claude Code or another app) works on SuperJam through its MCP server.
MCP (Model Context Protocol) is the standard way agent apps connect to outside tools. SuperJam's server is the
`sj` command, and it gives the agent the same tools the window uses: making blocks, writing drums, bass and other
parts, arranging the song, rendering it and measuring the result. Everything the agent changes arrives in the
window as a draft you keep or undo.

In opencode, the easiest way in is the [opencode-superjam plugin](../opencode-superjam/docs/SETUP.md). It adds
the MCP server for you and shows the song beside the chat, so you can skip step 1.

To have an agent do all of this for you (and install the app and sounds too), ask it to follow the
[superjam-setup skill](../skills/superjam-setup/SKILL.md).

## 1. Connect the MCP server

The server is `sj mcp`. Use the `sj` that matches how you installed SuperJam:

| Install | Path to `sj` |
| --- | --- |
| Installed app (`tools/install.py`) | `/Applications/SuperJam.app/Contents/MacOS/sj` |
| Launcher on your PATH (made by the installer) | `~/.local/bin/sj` |
| Development build in the repo | `target/debug/sj` |

The **Agents** panel shows this command with a **Copy** button, with the project added when one is needed.

By default the server works on the project the SuperJam window has open, and it follows the window when you open
another project. To pin it to one project folder, add `--session "/path/to/Name.sj"` (or set `SJ_SESSION`).

**Claude Code:**

```sh
claude mcp add superjam -- /Applications/SuperJam.app/Contents/MacOS/sj mcp
```

Or put it in a project's `.mcp.json`:

```json
{
  "mcpServers": {
    "superjam": {
      "command": "/Applications/SuperJam.app/Contents/MacOS/sj",
      "args": ["mcp"]
    }
  }
}
```

**opencode** without the plugin, in `opencode.json`:

```json
{
  "mcp": {
    "superjam": {
      "type": "local",
      "command": ["/Applications/SuperJam.app/Contents/MacOS/sj", "mcp"]
    }
  }
}
```

Newer opencode versions nest servers under `"mcp": {"servers": …}`; see [opencode's MCP docs](https://opencode.ai/docs/mcp-servers).

**Without MCP:** the same tools work from a terminal. `sj call TOOL '{json}'` runs one tool and prints the
answer, `sj tools` lists every tool with its arguments, and `sj guide` prints the agent's manual. For a whole
song, an agent can write a Python script with the bundled `superjam` package and run it with `sj run song.py`
(the package's manual is `README.md` in the folder `sj package` prints).

## 2. Pick a name for each agent

Every tool takes an `as` argument: the name of the agent making the call. Set a default for the whole server with
`sj mcp --as NAME` (or `SJ_AS`). Without one, every agent is called `agent`.

With its own name, each agent is told what you and the other agents changed since its last call, and the Agents
panel shows who did what. The name `human` stands for you: changes made under it are kept at once, and changes
under any other name are drafts.

## 3. Install the superjam-foundations skill

The [superjam-foundations](../skills/superjam-foundations/SKILL.md) skill teaches an agent how to work with
SuperJam: which project it is touching, where the work belongs, the draft-and-keep rules, writing a song as a
script, and checking music it cannot hear through numbers and pictures.

When `tools/install.py` installs the app into `/Applications`, it links the skill into `~/.claude/skills` for
you. Otherwise, copy or link the folder yourself:

```sh
ln -s "$PWD/skills/superjam-foundations" ~/.claude/skills/superjam-foundations
```

For one project only, put it in that project's `.claude/skills/` or `.opencode/skills/` folder instead. Install it
in only one place, so the agent doesn't see two copies.