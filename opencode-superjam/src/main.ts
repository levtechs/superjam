import type { MainContext } from "@opencode/plugin/gui/main";
import { Bridge, SettingsSchema } from "./contract";
import { Jam, tidySettings } from "./backend/jam";
import { defaultSettings } from "./model";
import type { Scope, Settings } from "./model";

/**
 * One SuperJam session per machine, so one Jam for every opencode session; windows that show the panel are
 * told when it changes. Polling is a few `stat` calls; `get_state` runs only when a file actually changed.
 */
export async function setupMain(ctx: MainContext): Promise<void> {
  const store = ctx.storage.store("settings", { schema: SettingsSchema, initial: defaultSettings() });
  let settings: Settings = { ...defaultSettings(), ...store.value };
  const jam = new Jam(() => ({
    sj: settings.sj || process.env.SUPERJAM_PLUGIN_SJ || "",
    session: settings.session || process.env.SUPERJAM_PLUGIN_SESSION || "",
  }));
  const watchers = new Map<string, { windows: Set<number>; idle?: ReturnType<typeof setTimeout> }>();
  let shown = -1;
  let timer: ReturnType<typeof setInterval> | undefined;
  let polling = false;

  const check = (scope: Scope): void => {
    if (scope.key !== `${scope.serverID}\n${scope.sessionID}`) throw new Error("Invalid session scope");
    if (!ctx.serverEndpoints.get(scope.serverID)?.sameMachine) {
      throw new Error("The SuperJam panel needs this desktop's own opencode server: SuperJam runs on this computer.");
    }
  };
  const tell = () => {
    for (const [key, item] of watchers) for (const window of item.windows) provider.emit("updated", { key }, window);
  };
  const poll = async () => {
    if (polling) return;
    polling = true;
    try {
      const state = await jam.state();
      if (state.version !== shown) {
        shown = state.version;
        tell();
      }
    } finally {
      polling = false;
    }
  };
  const start = () => {
    if (timer) return;
    timer = setInterval(() => { void poll(); }, 700);
    timer.unref?.();
  };
  const stopIfIdle = () => {
    if ([...watchers.values()].some((item) => item.windows.size) || !timer) return;
    clearInterval(timer);
    timer = undefined;
  };
  const release = (key: string, window: number): void => {
    const item = watchers.get(key);
    if (!item) return;
    item.windows.delete(window);
    if (item.windows.size || item.idle) return;
    item.idle = setTimeout(() => {
      watchers.delete(key);
      stopIfIdle();
    }, 60_000);
    item.idle.unref?.();
  };
  const status = async (scope: Scope) => {
    check(scope);
    return JSON.stringify(await jam.state());
  };
  const provider = ctx.provide(Bridge, {
    async watch(scope, caller) {
      check(scope);
      let item = watchers.get(scope.key);
      if (!item) watchers.set(scope.key, item = { windows: new Set() });
      clearTimeout(item.idle);
      item.idle = undefined;
      item.windows.add(caller.window);
      start();
      return status(scope);
    },
    release(scope, caller) { release(scope.key, caller.window); },
    status,
    settings(scope) {
      check(scope);
      return JSON.stringify(settings);
    },
    async configure({ scope, settings: next }) {
      check(scope);
      settings = tidySettings(next);
      store.set(settings);
      return status(scope);
    },
    async decide({ scope, action, block }) {
      check(scope);
      return jam.act(action, { block });
    },
    async strength({ scope, block, value }) {
      check(scope);
      return jam.act("set_slider", { block, value: Math.max(-1, Math.min(1, value)) });
    },
    async listen({ scope, before }) {
      check(scope);
      return JSON.stringify(await jam.listen(before || undefined));
    },
    heard(scope) {
      check(scope);
      jam.markHeard();
    },
    async image({ scope, path }) {
      check(scope);
      return jam.picture(path);
    },
  });
  ctx.windows.on("close", (window) => {
    for (const key of watchers.keys()) release(key, window.id);
  });
  ctx.onCleanup(() => {
    provider.dispose();
    if (timer) clearInterval(timer);
    for (const item of watchers.values()) clearTimeout(item.idle);
  });
}
