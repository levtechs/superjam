import type { Context, PanelProps } from "@opencode/plugin/gui";
import { Bridge } from "./contract";
import { ProjectsRPC } from "./rpc";
import { JamUI } from "./panel";
import { earlierMentions, mergeMentions } from "./history";
import type { Mention } from "./activity";

export function JamPanel(props: { context: Context; panel: PanelProps }) {
  const bridge = props.context.main(Bridge);
  // What each chat named before the panel opened, read once per chat while the panel is open; the server half
  // reports everything after that as it happens.
  const earlier = new Map<string, Promise<Mention[]>>();
  const before = (key: string, read: () => Promise<Mention[]>) => {
    let pending = earlier.get(key);
    if (!pending) {
      pending = read();
      earlier.set(key, pending);
      pending.catch(() => { if (earlier.get(key) === pending) earlier.delete(key); });
    }
    return pending;
  };
  return <JamUI
    bridge={bridge}
    scope={() => ({
      key: props.panel.session.key, serverID: props.panel.session.server.id,
      sessionID: props.panel.session.id, directory: props.panel.session.directory,
    })}
    local={() => props.panel.session.server.builtin}
    mentions={async (scope, signal) => {
      const client = props.panel.session.server.client;
      const [past, live] = await Promise.allSettled([
        before(scope.key, () => earlierMentions(client, scope.sessionID, scope.directory, { signal })),
        client.rpc(ProjectsRPC).list({ sessionID: scope.sessionID }, { signal, location: { directory: scope.directory } }).then((value) => JSON.parse(String(value)) as Mention[]),
      ]);
      if (past.status === "rejected" && live.status === "rejected") throw live.reason;
      return mergeMentions(past.status === "fulfilled" ? past.value : [], live.status === "fulfilled" ? live.value : []);
    }}
  />;
}
