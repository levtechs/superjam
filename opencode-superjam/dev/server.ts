import { createServer as httpServer } from "node:http";
import { createServer as viteServer } from "vite";
import solid from "vite-plugin-solid";
import { join } from "node:path";
import { readFile } from "node:fs/promises";
import { Follow, type Mention } from "../src/backend/follow";
import { locateSj } from "../src/backend/sj";

// Development-only harness: the real panel in a browser, backed by the real main-process code.
//   npx tsx dev/server.ts                      starts empty, as a new session does
//   SUPERJAM_DEMO_PROJECT=/path/Song.sj ...    starts as if the session had already named that project
//   SUPERJAM_DEMO_SOUND=/path/sound.wav ...    Play sends this file instead of making the song into sound (tests)
// POST /api/mention {"path": "..."} plays the part of the agent naming a project in a tool call.
// POST /api/watches says how many times the panel started following (once per session, if all is well).
const sj = locateSj(process.env.SUPERJAM_PLUGIN_SJ ?? "");
const stand_in = process.env.SUPERJAM_DEMO_SOUND;
let watches = 0;
const scope = { key: "demo\ndemo", serverID: "demo", sessionID: "demo", directory: process.cwd() };
const mentions: Mention[] = [];
if (process.env.SUPERJAM_DEMO_PROJECT) mentions.push({ path: process.env.SUPERJAM_DEMO_PROJECT, t: Date.now() });
const follow = new Follow(scope, { project: "", t: 0 }, { sj, cache: process.env.SUPERJAM_DEMO_CACHE });
follow.start();

const root = join(import.meta.dirname);
const port = Number(process.env.PORT || 4319);
const vite = await viteServer({ configFile: false, root, plugins: [solid()], server: { middlewareMode: true, hmr: { port: port + 1000 } } });
const server = httpServer((request, response) => {
  if (!request.url?.startsWith("/api/")) return void vite.middlewares(request, response);
  // Block cross-origin requests to even the development loopback endpoint.
  const origin = request.headers.origin;
  if (origin && origin !== `http://${request.headers.host}`) return void response.writeHead(403).end();
  const chunks: Buffer[] = [];
  request.on("data", (chunk: Buffer) => chunks.push(chunk));
  request.on("end", () => void (async () => {
    try {
      const data = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}");
      let value: unknown;
      switch (request.url) {
        case "/api/watch": watches++; // falls through
        case "/api/status": await follow.refresh(); value = JSON.stringify(follow.status); break;
        case "/api/watches": value = watches; break;
        case "/api/release": break;
        case "/api/mentions": value = mentions; break;
        case "/api/discover": follow.discover(data.mentions ?? []); break;
        case "/api/mention": mentions.push({ path: String(data.path), t: Date.now() }); break;
        case "/api/listen":
          if (stand_in) {
            await follow.refresh();
            const { project, version } = follow.status;
            value = JSON.stringify({ audio: `data:audio/wav;base64,${(await readFile(stand_in)).toString("base64")}`, seconds: 0, version, project });
          } else value = await follow.listen();
          break;
        case "/api/open": throw new Error("Opening the window is left out of the preview.");
        default: throw new Error("Not supported in the preview");
      }
      response.writeHead(200, { "Content-Type": "application/json", "Cache-Control": "no-store" });
      response.end(JSON.stringify({ value }));
    } catch (error) {
      response.writeHead(400, { "Content-Type": "application/json" });
      response.end(JSON.stringify({ error: error instanceof Error ? error.message : String(error) }));
    }
  })());
});
server.listen(port, "127.0.0.1", () => console.log(`SuperJam panel preview: http://127.0.0.1:${port}`));
async function close() {
  server.close();
  await follow.close();
  await vite.close();
  process.exit(0);
}
process.once("SIGINT", () => void close());
process.once("SIGTERM", () => void close());
