import { Command, MenuItem, Panel, Plugin } from "@opencode/plugin/gui";
import { setupMain } from "./main";
import { JamPanel } from "./plugin-panel";

export default Plugin.define({
  main: setupMain,
  setup(ctx) {
    const tab = { id: "jam", title: "SuperJam" };
    const open = () => {
      const session = ctx.sessions.current();
      if (session) ctx.layout.open(`${ctx.id}:jam`, session);
    };
    ctx.add(Panel, {
      id: "jam", region: "side", wide: true,
      list: ({ open }) => open.includes("jam") ? [tab] : [],
      render: (props) => <JamPanel context={ctx} panel={props} />,
    });
    ctx.add(Command, {
      id: "open", title: "SuperJam: show the song", description: "The song timeline, what to keep or discard, and what the agent is doing",
      group: "SuperJam", section: "session", run: open,
    });
    ctx.add(MenuItem, { id: "open", menu: "session.panel", title: "SuperJam", run: open });
  },
});
