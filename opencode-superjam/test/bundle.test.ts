import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { runInNewContext } from "node:vm";
import * as effect from "effect";
import * as solid from "solid-js";

test("shared GUI bundle evaluates without renderer Node globals or a main-process DOM", async () => {
  const code = await readFile(new URL("../dist/gui-experimental.cjs", import.meta.url), "utf8");
  const require = createRequire(import.meta.url);
  const exports: { default?: { main?: unknown; setup?: unknown } } = {};
  const gui = {
    Plugin: { define: (spec: unknown) => spec },
    Ipc: { define: (spec: { methods: object }) => {
      for (const reserved of ["state", "on", "spec"]) assert.ok(!(reserved in spec.methods), `Reserved IPC client method: ${reserved}`);
      return spec;
    } },
  };
  runInNewContext(code, {
    exports,
    require(name: string) {
      if (name === "@opencode/plugin/gui") return gui;
      if (name === "@opencode/plugin/rpc") return { Rpc: { define: (spec: unknown) => spec } };
      if (name === "effect") return effect;
      if (name === "solid-js") return solid;
      if (name === "solid-js/web") return new Proxy({}, { get: () => () => {} });
      if (name === "electron") return {};
      return require(name);
    },
    console,
    // Deliberately no process, Buffer, window or document.
  }, { timeout: 5_000 });
  assert.equal(typeof exports.default?.main, "function");
  assert.equal(typeof exports.default?.setup, "function");
});

test("the server plugin gives the agent SuperJam's tools and notes the projects each session works on", async () => {
  const { default: plugin } = await import("../src/server.ts") as { default: { id: string; setup(ctx: unknown): Promise<unknown> } };
  const set: Record<string, unknown> = {};
  type Hook = (event: Record<string, unknown>) => Promise<void>;
  const hooks: Record<string, Hook> = {};
  let list: ((input: { sessionID: string }) => Promise<string>) | undefined;
  await plugin.setup({
    options: { sj: process.execPath, session: "" },
    mcp: { transform: async (fn: (editor: { set(name: string, value: unknown): void }) => void) => { fn({ set: (name, value) => { set[name] = value; } }); return { dispose() {} }; } },
    tool: { hook: (name: string, fn: Hook) => { hooks[name] = fn; } },
    session: { get: async ({ sessionID }: { sessionID: string }) => ({ id: sessionID, parentID: sessionID === "sub" ? "main" : undefined, location: { directory: "/work" } }) },
    rpc: { register: async (_spec: unknown, impl: { list: typeof list }) => { list = impl.list; } },
  });
  assert.deepEqual(set.superjam, { type: "local", command: [process.execPath, "mcp"] });

  await hooks["execute.before"]({ sessionID: "main", tool: "bash", input: { command: "SJ_SESSION=Late.sj sj run song.py" } });
  await hooks["execute.before"]({ sessionID: "sub", tool: "read", input: { filePath: "/songs/Rise.sj/song.json" } });
  await hooks["execute.after"]({ sessionID: "sub", tool: "read", input: { filePath: "/songs/Rise.sj/song.json" }, status: "completed", result: { output: "{}" } });
  await hooks["execute.after"]({ sessionID: "main", tool: "bash", input: { command: "ls /x" }, status: "error", result: { output: "/x/Gone.sj" } });
  const found = JSON.parse(await list!({ sessionID: "main" })) as { path: string }[];
  assert.deepEqual(found.map((m) => m.path), ["/work/Late.sj", "/songs/Rise.sj"]);
  assert.deepEqual(JSON.parse(await list!({ sessionID: "other" })), []);
});
