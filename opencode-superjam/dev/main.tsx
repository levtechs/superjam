import { render } from "solid-js/web";
import { JamUI, type BridgeLike, type Scope } from "../src/panel";
import type { Mention } from "../src/activity";

async function call<T = string>(method: string, data: unknown = {}, signal?: AbortSignal): Promise<T> {
  const down = "The preview server isn't running. Start it with `npm run preview`.";
  const response = await fetch(`/api/${method}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(data), signal })
    .catch((error) => { if (signal?.aborted) throw error; throw new Error(down); });
  let result: { value?: T; error?: string };
  try { result = JSON.parse(await response.text()); } catch { throw new Error(down); }
  if (!response.ok) throw new Error(result.error || `Preview server error ${response.status}`);
  return result.value as T;
}

const bridge: BridgeLike = {
  watch: (_scope, options) => call("watch", {}, options?.signal),
  release: async () => {},
  status: (_scope, options) => call("status", {}, options?.signal),
  discover: (input, options) => call<void>("discover", { mentions: input.mentions }, options?.signal),
  listen: (_scope, options) => call("listen", {}, options?.signal),
  open: (_scope, options) => call<void>("open", {}, options?.signal),
  on: () => () => {},
};
const scope: Scope = { key: "demo\ndemo", sessionID: "demo", serverID: "demo", directory: "/" };

render(() => <JamUI
  bridge={bridge}
  scope={() => scope}
  local={() => true}
  mentions={(_scope, signal) => call<Mention[]>("mentions", {}, signal)}
/>, document.getElementById("app")!);
