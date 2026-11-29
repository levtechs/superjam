import type { Context, PanelProps } from "@opencode/plugin/gui";
import { Bridge } from "./contract";
import { JamUI } from "./panel";

export function JamPanel(props: { context: Context; panel: PanelProps }) {
  const bridge = props.context.main(Bridge);
  return <JamUI
    bridge={bridge}
    scope={() => ({
      key: props.panel.session.key, serverID: props.panel.session.server.id,
      sessionID: props.panel.session.id, directory: props.panel.session.directory,
    })}
    local={() => props.panel.session.server.builtin}
    insert={(text) => { props.panel.screen.composer.insert(text); props.panel.screen.composer.focus(); }}
  />;
}
