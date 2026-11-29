import { createServer as httpServer } from "node:http";
import { createServer as viteServer } from "vite";
import solid from "vite-plugin-solid";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Jam, locateSj } from "../src/backend/jam";
import { run } from "../src/backend/process";
import type { Settings } from "../src/model";

// Local, development-only UI harness. Uses the real backend against a session folder:
// $SUPERJAM_DEMO_SESSION when set (used for screenshots), otherwise a temporary one with one draft sound.
// The page keeps its audio muted.
const given = process.env.SUPERJAM_DEMO_SESSION?.trim();
const session = given || await mkdtemp(join(tmpdir(), "superjam-ui-demo-"));
const sj = locateSj(process.env.SUPERJAM_PLUGIN_SJ ?? "");
if (!given && sj) {
  await run(sj, ["call", "--json", "create_block", JSON.stringify({ recipe: "transient-shaper" })], { env: { ...process.env, SJ_SESSION: session }, timeout: 60_000 });
}
const settings: Settings = { sj: process.env.SUPERJAM_PLUGIN_SJ ?? "", session };
const jam = new Jam(() => settings);
const root = join(import.meta.dirname);
const port = Number(process.env.PORT || 4319);
const vite = await viteServer({ configFile: false, root, plugins: [solid()], server: { middlewareMode: true, hmr: { port: port + 1000 } } });
const server = httpServer((request, response) => {
  if (request.url?.startsWith("/api/")) {
    // Block cross-origin requests to even the development loopback endpoint.
    const origin = request.headers.origin;
    if (origin && origin !== `http://${request.headers.host}`) { response.writeHead(403).end(); return; }
    let bytes = 0;
    const chunks: Buffer[] = [];
    request.on("data", (chunk: Buffer) => {
      bytes += chunk.length;
      if (bytes > 100_000) request.destroy();
      else chunks.push(chunk);
    });
    request.on("end", () => void (async () => {
      try {
        const data = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}");
        let value: unknown;
        switch (request.url) {
          case "/api/state": value = JSON.stringify(await jam.state()); break;
          case "/api/settings": value = JSON.stringify(settings); break;
          case "/api/configure": Object.assign(settings, data.settings); value = JSON.stringify(await jam.state()); break;
          case "/api/decide": value = await jam.act(data.action, { block: data.block }); break;
          case "/api/strength": value = await jam.act("set_slider", { block: data.block, value: data.value }); break;
          case "/api/listen": value = JSON.stringify(await jam.listen(data.before || undefined)); break;
          case "/api/heard": jam.markHeard(); break;
          case "/api/image": value = await jam.picture(data.path); break;
          default: throw new Error("Not supported in development preview");
        }
        response.writeHead(200, { "Content-Type": "application/json", "Cache-Control": "no-store" });
        response.end(JSON.stringify({ value }));
      } catch (error) {
        response.writeHead(400, { "Content-Type": "application/json" });
        response.end(JSON.stringify({ error: error instanceof Error ? error.message : String(error) }));
      }
    })());
  } else vite.middlewares(request, response);
});
server.listen(port, "127.0.0.1", () => console.log(`SuperJam UI demo: http://127.0.0.1:${port} (session ${session})`));
async function close() {
  server.close();
  await vite.close();
  if (!given) await rm(session, { recursive: true, force: true });
  process.exit(0);
}
process.once("SIGINT", () => void close());
process.once("SIGTERM", () => void close());
