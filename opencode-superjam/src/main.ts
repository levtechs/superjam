import type { MainContext } from "@opencode/plugin/gui/main";
import { BindingSchema, Bridge } from "./contract";
import { digest, Follow } from "./backend/follow";
import type { Scope } from "./backend/follow";
import { locateSj } from "./backend/sj";

export async function setupMain(ctx: MainContext): Promise<void> {
  const sj = locateSj(process.env.SUPERJAM_PLUGIN_SJ ?? "");
  const follows = new Map<string, { follow: Follow; windows: Set<number>; idle?: ReturnType<typeof setTimeout> }>();

  const check = (scope: Scope): void => {
    if (scope.key !== `${scope.serverID}\n${scope.sessionID}`) throw new Error("Invalid session scope");
    if (!ctx.serverEndpoints.get(scope.serverID)?.sameMachine) {
      throw new Error("The SuperJam panel needs OpenCode running on this Mac: the songs are folders on it.");
    }
  };
  const store = (scope: Scope) => ctx.storage.store(`binding:${digest(scope.key)}`, {
    schema: BindingSchema, initial: { project: "", t: 0 },
  });
  const get = (scope: Scope): Follow => {
    check(scope);
    let item = follows.get(scope.key);
    if (!item) {
      const windows = new Set<number>();
      const follow = new Follow(scope, { ...store(scope).value }, { sj, signal: ctx.signal, onBind: (binding) => store(scope).set(binding) }, () => {
        for (const window of windows) provider.emit("updated", { key: scope.key }, window);
      });
      item = { follow, windows };
      follows.set(scope.key, item);
    }
    return item.follow;
  };
  const release = (key: string, window: number): void => {
    const item = follows.get(key);
    if (!item) return;
    item.windows.delete(window);
    if (item.windows.size || item.idle) return;
    // A quick switch to another tab should not throw away a song being made into sound.
    item.idle = setTimeout(() => {
      follows.delete(key);
      void item.follow.close();
    }, 60_000);
    item.idle.unref?.();
  };
  const provider = ctx.provide(Bridge, {
    watch(scope, caller) {
      const follow = get(scope);
      const item = follows.get(scope.key)!;
      clearTimeout(item.idle);
      item.idle = undefined;
      item.windows.add(caller.window);
      follow.start();
      return JSON.stringify(follow.status);
    },
    release(scope, caller) { release(scope.key, caller.window); },
    status: (scope) => JSON.stringify(get(scope).status),
    discover({ scope, mentions }) { get(scope).discover(mentions); },
    listen: (scope) => get(scope).listen(),
    open: (scope) => get(scope).open(),
  });
  ctx.windows.on("close", (window) => {
    for (const key of follows.keys()) release(key, window.id);
  });
  ctx.onCleanup(async () => {
    provider.dispose();
    for (const item of follows.values()) clearTimeout(item.idle);
    await Promise.allSettled([...follows.values()].map((item) => item.follow.close()));
  });
}
