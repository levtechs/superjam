import { render } from "solid-js/web";
import { JamUI } from "../src/panel";

type Client = Parameters<typeof JamUI>[0]["bridge"];
async function call<T = string>(method: string, data: unknown = {}, signal?: AbortSignal): Promise<T> {
  const down = "The preview server isn't running. Start it with `npm run preview`.";
  const response = await fetch(`/api/${method}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(data), signal })
    .catch((error) => { if (signal?.aborted) throw error; throw new Error(down); });
  let result: { value?: T; error?: string };
  try { result = JSON.parse(await response.text()); } catch { throw new Error(down); }
  if (!response.ok) throw new Error(result.error || `Preview server error ${response.status}`);
  return result.value as T;
}
const bridge: Client = {
  watch: (_scope, options) => call("state", {}, options?.signal),
  release: async () => {},
  status: (_scope, options) => call("state", {}, options?.signal),
  settings: (_scope, options) => call("settings", {}, options?.signal),
  configure: (input, options) => call("configure", input, options?.signal),
  decide: (input, options) => call("decide", input, options?.signal),
  strength: (input, options) => call("strength", input, options?.signal),
  listen: (input, options) => call("listen", input, options?.signal),
  heard: (_scope, options) => call<void>("heard", {}, options?.signal),
  image: (input, options) => call("image", input, options?.signal),
  on: () => () => {},
};
// Always muted: this harness is for looking, and the machine it runs on may need to stay silent.
render(() => <JamUI
  bridge={bridge}
  scope={() => ({ key: "demo\ndemo", sessionID: "demo", serverID: "demo", directory: "/" })}
  local={() => true}
  insert={(text) => console.info("Composer text (demo only):", text)}
  muted
/>, document.getElementById("app")!);
