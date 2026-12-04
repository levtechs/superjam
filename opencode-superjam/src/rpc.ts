import { Rpc } from "@opencode/plugin/rpc";

// The server half tells the panel which projects a session has worked on (JSON: Mention[], newest last).
export const ProjectsRPC = Rpc.define({
  id: "superjam.projects",
  methods: {
    list: {
      input: {
        type: "object",
        properties: { sessionID: { type: "string" } },
        required: ["sessionID"], additionalProperties: false,
      },
      output: { type: "string" },
    },
  },
  events: {},
});
