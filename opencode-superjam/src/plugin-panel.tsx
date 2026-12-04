import type { Context, PanelProps } from "@opencode/plugin/gui";
import { Bridge } from "./contract";
import { ProjectsRPC } from "./rpc";
import { JamUI } from "./panel";
import type { Mention } from "./activity";

export function JamPanel(props: { context: Context; panel: PanelProps }) {
  const bridge = props.context.main(Bridge);
  return <JamUI
    bridge={bridge}
    scope={() => ({
      key: props.panel.session.key, serverID: props.panel.session.server.id,
      sessionID: props.panel.session.id, directory: props.panel.session.directory,
    })}
    local={() => props.panel.session.server.builtin}
    mentions={async (scope, signal) => {
      const client = props.panel.session.server.client.rpc(ProjectsRPC);
      const value = await client.list({ sessionID: scope.sessionID }, { signal, location: { directory: scope.directory } });
      return JSON.parse(String(value)) as Mention[];
    }}
  />;
}
