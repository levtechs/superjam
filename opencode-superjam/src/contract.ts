import { Schema } from "effect";
import { Ipc } from "@opencode/plugin/gui";

export const ScopeSchema = Schema.Struct({
  key: Schema.String,
  serverID: Schema.String,
  sessionID: Schema.String,
  directory: Schema.String,
});

export const SettingsSchema = Schema.Struct({
  sj: Schema.String,
  session: Schema.String,
});

export const Bridge = Ipc.define({
  id: "superjam.panel",
  methods: {
    watch: { input: ScopeSchema, output: Schema.String },
    release: { input: ScopeSchema },
    status: { input: ScopeSchema, output: Schema.String },
    settings: { input: ScopeSchema, output: Schema.String },
    configure: { input: Schema.Struct({ scope: ScopeSchema, settings: SettingsSchema }), output: Schema.String },
    decide: {
      input: Schema.Struct({
        scope: ScopeSchema,
        action: Schema.Literals(["accept", "reject"]),
        block: Schema.String,
      }),
      output: Schema.String,
    },
    strength: {
      input: Schema.Struct({ scope: ScopeSchema, block: Schema.String, value: Schema.Number }),
      output: Schema.String,
    },
    listen: {
      input: Schema.Struct({ scope: ScopeSchema, before: Schema.String }),
      output: Schema.String,
    },
    heard: { input: ScopeSchema },
    image: {
      input: Schema.Struct({ scope: ScopeSchema, path: Schema.String }),
      output: Schema.String,
    },
  },
  events: { updated: Schema.Struct({ key: Schema.String }) },
});
