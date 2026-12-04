import test from "node:test";
import assert from "node:assert/strict";
import { mkdir, mkdtemp, realpath, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { History, OPEN, projectPaths, shellPaths, worksOnOpenProject } from "../src/activity";
import { earlierMentions, mergeMentions } from "../src/history";
import type { HistoryClient } from "../src/history";
import { Follow } from "../src/backend/follow";

const FERRY = "/Users/lev/projects/milesAI/Blue Hour Ferry.sj";

test("follows cd, $PWD and the command's own variables", () => {
  // As an agent wrote them, in the folder the chat runs in or another one.
  assert.deepEqual(projectPaths({ command: `cd /Users/lev/projects/milesAI && SJ_SESSION="$PWD/Blue Hour Ferry.sj" sj call get_state '{}'` }, "/Users/lev/projects/milesAI"), [FERRY]);
  assert.deepEqual(projectPaths({ command: `S=/private/tmp/x/scratchpad; head -c 600 $S/t.json; echo; cd /Users/lev/projects/milesAI; export SJ_SESSION="$PWD/Blue Hour Ferry.sj"; sj call get_tracks '{"as":"arranger"}' > $S/t.json` }, "/Users/lev"), [FERRY]);
  assert.deepEqual(shellPaths(`cd ~/songs && sj run song.py --session "Late Bus.sj"`, "/w"), ["~/songs/Late Bus.sj"]);
  assert.deepEqual(shellPaths(`cd "/a/My Songs"; ls -la; SJ_SESSION=$PWD/Late.sj sj call get_state`), ["/a/My Songs/Late.sj"]);
  assert.deepEqual(shellPaths(`P="/b/Late Bus.sj"; sj call get_state --session "$P"`), ["/b/Late Bus.sj"]);
  assert.deepEqual(shellPaths(`cd sub/dir && cd .. && open Late.sj`, "/w"), ["/w/sub/Late.sj"]);
  // A variable it never saw names no folder we can find.
  assert.deepEqual(shellPaths(`SJ_SESSION="$UNKNOWN/Late.sj" sj call get_state`, "/w"), []);
  assert.deepEqual(shellPaths(`echo $PWD/Late.sj`), []);
  // sj's own usage text.
  assert.deepEqual(projectPaths("usage: sj call [--session DIR] TOOL; sj run --session <folder> song.py", "/w"), []);
});

test("Code Mode calls to SuperJam's tools work on the window's project", () => {
  assert.equal(worksOnOpenProject("execute", { code: "const s = await tools.superjam.get_state({ as: 'me' });" }), true);
  assert.equal(worksOnOpenProject("execute", { code: `await tools["superjam"].render_song({})` }), true);
  assert.equal(worksOnOpenProject("execute", { code: `await tools.composio.COMPOSIO_SEARCH_TOOLS({})` }), false);
});

const tool = (name: string, input: unknown, t: number, content = "") => ({
  type: "tool", name, state: { status: "completed", input, content: content ? [{ type: "text", text: content }] : [] }, time: { created: t, completed: t + 5 },
});
const assistant = (id: string, t: number, ...content: unknown[]) => ({ id, type: "assistant", time: { created: t }, content });

test("reads the projects a chat's earlier messages name", () => {
  const history = new History("/Users/lev/projects/milesAI");
  history.add([
    assistant("m3", 300, tool("execute", { code: "await tools.superjam.get_state({})" }, 300)),
    assistant("m2", 200, tool("shell", { command: `export SJ_SESSION="$PWD/Blue Hour Ferry.sj"; sj run song.py` }, 200)),
    { id: "m1", type: "user", time: { created: 100 }, text: "Start a song in ~/songs/Old.sj please" },
    assistant("m0", 50, tool("shell", { command: "ls ~/songs" }, 50, "A.sj\nB.sj\nC.sj\nD.sj\n")),
  ]);
  // The window's project counts only when nothing is named: the window may have moved on since.
  assert.deepEqual(history.mentions(), [{ path: "~/songs/Old.sj", t: 100 }, { path: FERRY, t: 200 }]);

  const onlyWindow = new History("/w");
  onlyWindow.add([assistant("m1", 10, tool("superjam_get_state", {}, 10))]);
  assert.deepEqual(onlyWindow.mentions(), [{ path: OPEN, t: 15 }]);

  const shell = new History("/w");
  shell.add([{ id: "s", type: "shell", time: { created: 7 }, command: "cd /a && sj call get_state --session Song.sj" }]);
  assert.deepEqual(shell.mentions(), [{ path: "/a/Song.sj", t: 7 }]);
});

/** A stand-in for opencode's client over a few chats, newest message first, in pages of `limit`. */
function client(chats: Record<string, { messages: unknown[]; parent?: string; fork?: string; created?: number }>): HistoryClient & { calls: string[] } {
  const calls: string[] = [];
  return {
    calls,
    message: {
      async list(input) {
        calls.push(`${input.sessionID}:${input.cursor ?? "start"}`);
        const all = chats[input.sessionID]?.messages ?? [];
        const from = Number(input.cursor ?? 0);
        const end = from + (input.limit ?? 100);
        return { data: all.slice(from, end), cursor: { next: end < all.length ? String(end) : null } };
      },
    },
    session: {
      async get(input) {
        const chat = chats[input.sessionID];
        return { id: input.sessionID, fork: chat?.fork ? { sessionID: chat.fork } : undefined, time: { created: chat?.created ?? 0 } };
      },
      async list(input) {
        return { data: Object.entries(chats).filter(([, c]) => c.parent === input.parentID).map(([id]) => ({ id })) };
      },
    },
  };
}

test("scans a chat newest first and stops at the first page that names a project", async () => {
  const filler = (from: number, n: number) => Array.from({ length: n }, (_, i) => assistant(`f${from + i}`, 10_000 - from - i, tool("read", { filePath: "/w/notes.txt" }, 10_000 - from - i)));
  const fake = client({
    main: { messages: [...filler(0, 150), assistant("old", 500, tool("shell", { command: "sj run song.py --session /p/Late.sj" }, 500)), ...filler(200, 300)] },
    helper: { parent: "main", messages: [assistant("h", 9_000, tool("shell", { command: "sj call get_state --session /p/Helper.sj" }, 9_000))] },
  });
  const found = await earlierMentions(fake, "main", "/w");
  assert.deepEqual(found.map((m) => m.path), ["/p/Late.sj", "/p/Helper.sj"]);
  assert.deepEqual(fake.calls.filter((c) => c.startsWith("main:")), ["main:start", "main:100"]);
});

test("a forked chat counts what its source chat named before the fork", async () => {
  const fake = client({
    source: { messages: [
      assistant("after", 900, tool("shell", { command: "sj run x.py --session /p/After.sj" }, 900)),
      assistant("before", 100, tool("shell", { command: "sj run x.py --session /p/Before.sj" }, 100)),
    ] },
    fork: { fork: "source", created: 500, messages: [] },
  });
  assert.deepEqual((await earlierMentions(fake, "fork", "/w")).map((m) => m.path), ["/p/Before.sj"]);
});

test("merges earlier and live mentions by their newest time", () => {
  assert.deepEqual(mergeMentions([{ path: "/a", t: 5 }, { path: "/b", t: 9 }], [{ path: "/a", t: 12 }]), [{ path: "/b", t: 9 }, { path: "/a", t: 12 }]);
});

test("the window's project stands in for calls that name no folder", async () => {
  const root = await realpath(await mkdtemp(join(tmpdir(), "superjam-open-")));
  const before = { projects: process.env.SJ_PROJECTS };
  process.env.SJ_PROJECTS = root;
  const follow = new Follow({ key: "k", serverID: "s", sessionID: "x", directory: root }, { project: "", t: 0 }, { sj: "" });
  try {
    const song = join(root, "Window Song.sj");
    await mkdir(song);
    await writeFile(join(song, "song.json"), JSON.stringify({ title: "Window Song", sections: [{ id: "a", bars: 4 }], order: ["a"] }));
    await writeFile(join(root, "current"), song);
    follow.discover([{ path: OPEN, t: 10 }]);
    await follow.refresh();
    assert.equal(follow.status.project, song);
  } finally {
    await follow.close();
    if (before.projects === undefined) delete process.env.SJ_PROJECTS;
    else process.env.SJ_PROJECTS = before.projects;
    await rm(root, { recursive: true, force: true });
  }
});
