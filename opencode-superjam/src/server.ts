import { Plugin } from "@opencode/plugin";
import { locateSj } from "./backend/jam";

/**
 * The server half: gives the agent SuperJam's tools by registering `sj mcp` as an MCP server, so installing the
 * plugin is the only step. Options (in the `plugins` entry): `sj` (path to the sj program), `session` (folder).
 */
export default Plugin.define({
  id: "superjam",
  async setup(ctx) {
    const options = (ctx.options ?? {}) as { sj?: string; session?: string; mcp?: boolean };
    if (options.mcp === false) return;
    const sj = locateSj(options.sj ?? "");
    if (!sj) {
      console.warn("[superjam] sj was not found (set the plugin's `sj` option or $SJ_BIN); the agent will not get SuperJam's tools.");
      return;
    }
    const session = options.session || process.env.SJ_SESSION;
    await ctx.mcp.transform((editor) => editor.set("superjam", {
      type: "local",
      command: [sj, "mcp"],
      ...(session ? { environment: { SJ_SESSION: session } } : {}),
    }));
  },
});
