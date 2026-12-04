import { Plugin } from "@opencode/plugin";
import { isAbsolute, join } from "node:path";
import { ProjectLog, projectPaths, resultText, worksOnOpenProject } from "./activity";
import { ProjectsRPC } from "./rpc";
import { currentProject, locateSj } from "./backend/sj";

/**
 * The server half. Gives the agent SuperJam's tools by registering `sj mcp` as an MCP server, so installing the
 * plugin is the only step, and notes which project each session works on so the panel can follow it.
 * Options (in the `plugins` entry): `sj` (path to the sj program), `session` (a project folder), `mcp: false`.
 */
export default Plugin.define({
  id: "superjam",
  async setup(ctx) {
    const options = (ctx.options ?? {}) as { sj?: string; session?: string; mcp?: boolean };
    const session = options.session || process.env.SJ_SESSION || "";
    const sj = locateSj(options.sj ?? "");
    if (options.mcp !== false) {
      if (sj) {
        await ctx.mcp.transform((editor) => editor.set("superjam", {
          type: "local",
          command: [sj, "mcp"],
          ...(session ? { environment: { SJ_SESSION: session } } : {}),
        }));
      } else {
        console.warn("[superjam] sj was not found (set the plugin's `sj` option or $SJ_BIN); the agent will not get SuperJam's tools.");
      }
    }

    const log = new ProjectLog();
    // A call naming many projects lists them (`ls`, a search); one that works on a project names one or two.
    const one = (paths: string[]) => (paths.length > 3 ? [] : paths);
    const parents = new Map<string, Promise<void>>();
    const directories = new Map<string, string>();
    const workdirOf = (sessionID: string, input: unknown): string | undefined => {
      const given = input && typeof input === "object" ? (input as Record<string, unknown>).workdir : undefined;
      const base = directories.get(sessionID);
      if (typeof given === "string" && given) return isAbsolute(given) || !base ? given : join(base, given);
      return base;
    };
    const known = (sessionID: string) => {
      if (!parents.has(sessionID)) {
        if (parents.size > 400) parents.delete(parents.keys().next().value!);
        parents.set(sessionID, ctx.session.get({ sessionID }).then((info) => {
          if (info.parentID) log.parent(info.id, info.parentID);
          const dir = info.location?.directory;
          if (dir) directories.set(info.id, dir);
        }).catch(() => {}));
      }
      return parents.get(sessionID)!;
    };
    // Each mention is later than the one before, even within one millisecond: the panel follows the newest.
    let last = 0;
    const tick = () => (last = Math.max(Date.now(), last + 1));
    ctx.tool.hook("execute.before", async (event) => {
      await known(event.sessionID);
      log.note(event.sessionID, one(projectPaths(event.input, workdirOf(event.sessionID, event.input))), tick());
    });
    ctx.tool.hook("execute.after", async (event) => {
      await known(event.sessionID);
      if (event.status !== "completed") return;
      const found = one(projectPaths([resultText(event.result), event.result.output, event.result.metadata], workdirOf(event.sessionID, event.input)));
      if (worksOnOpenProject(event.tool, event.input)) {
        const open = session || currentProject();
        if (open) found.unshift(open);
      }
      // What a call reports (the folder it wrote) is newer than what it was asked.
      log.note(event.sessionID, found, tick());
    });
    await ctx.rpc.register(ProjectsRPC, {
      list: async (input) => JSON.stringify(log.list((input as { sessionID: string }).sessionID)),
    });
  },
});
