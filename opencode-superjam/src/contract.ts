import { Schema } from "effect";
import { Ipc } from "@opencode/plugin/gui";

/** One session's panel: `key` is `${serverID}\n${sessionID}`. */
export const ScopeSchema = Schema.Struct({
  key: Schema.String,
  serverID: Schema.String,
  sessionID: Schema.String,
  directory: Schema.String,
});

/** Which project a session's panel follows, kept across restarts. */
export const BindingSchema = Schema.Struct({ project: Schema.String, t: Schema.Number });

const MentionSchema = Schema.Struct({ path: Schema.String, t: Schema.Number });

export const Bridge = Ipc.define({
  id: "superjam.panel",
  methods: {
    /** Starts following the session's project; returns the Status as JSON. */
    watch: { input: ScopeSchema, output: Schema.String },
    release: { input: ScopeSchema },
    status: { input: ScopeSchema, output: Schema.String },
    /** Project folders the session's tools named, newest last: the panel follows the newest that exists. */
    discover: { input: Schema.Struct({ scope: ScopeSchema, mentions: Schema.Array(MentionSchema) }) },
    /** Renders the song as it is now; returns JSON `{ audio: data URI, seconds, version, project }`. */
    listen: { input: ScopeSchema, output: Schema.String },
    /** Opens the project in the SuperJam window. */
    open: { input: ScopeSchema },
  },
  events: { updated: Schema.Struct({ key: Schema.String }) },
});
