import { Plugin } from "@opencode/plugin";
import { fewPaths, ProjectLog, projectPaths, resultText, workdirOf, worksOnOpenProject } from "./activity";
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
    const parents = new Map<string, Promise<void>>();
    const directories = new Map<string, string>();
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
    // Following the song must never get in the way of the agent's own work: a failure here only loses a mention.
    const quietly = (what: string, work: () => void) => {
      try {
        work();
      } catch (cause) {
        console.warn(`[superjam] could not read the project from a tool call (${what}):`, cause);
      }
    };
    ctx.tool.hook("execute.before", async (event) => {
      await known(event.sessionID);
      quietly(event.tool, () => {
        const workdir = workdirOf(event.input, directories.get(event.sessionID));
        log.note(event.sessionID, fewPaths(projectPaths(event.input, workdir)), tick());
      });
    });
    ctx.tool.hook("execute.after", async (event) => {
      await known(event.sessionID);
      if (event.status !== "completed") return;
      quietly(event.tool, () => {
        const workdir = workdirOf(event.input, directories.get(event.sessionID));
        const found = fewPaths(projectPaths([resultText(event.result), event.result.output, event.result.metadata], workdir));
        if (worksOnOpenProject(event.tool, event.input)) {
          const open = session || currentProject();
          if (open) found.unshift(open);
        }
        // What a call reports (the folder it wrote) is newer than what it was asked.
        log.note(event.sessionID, found, tick());
      });
    });
    await ctx.rpc.register(ProjectsRPC, {
      list: async (input) => JSON.stringify(log.list((input as { sessionID: string }).sessionID)),
    });
  },
});
