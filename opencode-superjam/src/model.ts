// Shared, pure data shapes and transforms. Used by the main process (backend) and the panel.
// Everything that turns SuperJam's data into words or pictures lives here so it can be unit tested.

export interface Scope { key: string; serverID: string; sessionID: string; directory: string }

/** What the panel draws in a lane: positions are in bars from the start of the timeline. */
export interface Hit { at: number; len: number; key: number; vel: number; drum?: DrumRow }
export type DrumRow = "kick" | "snare" | "hats" | "toms" | "cymbals";

export interface SoundChip { block: string; name: string; target: string; draft: boolean }

export interface Lane {
  id: string;
  title: string;
  colour: string;
  kind: "drums" | "notes";
  /** Spans (in bars) where this instrument plays, with a short description of what it plays. */
  spans: { start: number; bars: number; text: string }[];
  hits: Hit[];
  sounds: SoundChip[];
  /** Bar ranges changed since the person last listened. */
  changed: { start: number; bars: number }[];
}

export interface SectionSpan {
  id: string; label: string; start: number; bars: number;
  tempo: number; meter: [number, number]; startS: number; seconds: number; changed: boolean;
}

export interface Timeline {
  kind: "song" | "loop";
  title: string;
  bars: number;
  seconds: number;
  sections: SectionSpan[];
  lanes: Lane[];
  chords: { at: number; name: string }[];
}

export interface Draft {
  block: string; name: string; target: string; where: string; words: string;
  version: number; slider: number; bipolar: boolean; less: string; more: string; by: string;
}

export interface FeedItem { t: number; who: string; text: string; failed: boolean; count: number; call?: string }

/** A decision made in this panel, so the feed can name the sound (sj logs no block for accept/reject). */
export interface Decided { t: number; call: string; name: string }

export interface Picture { path: string; caption: string; t: number }

export interface JamState {
  /** Increments when anything the panel shows changes. */
  version: number;
  sj: string;
  session: string;
  problem: string;
  /** What to do about `problem`, in one line. */
  fix: string;
  rev: number;
  songRev: number;
  timeline: Timeline | null;
  drafts: Draft[];
  feed: FeedItem[];
  picture: Picture | null;
  /** True when the newest change is still a draft, so before/after makes sense. */
  newestIsDraft: boolean;
  unheard: number;
  canPlay: boolean;
  /** Why the play button is off, when it is. */
  playNote: string;
  hint: string;
}

export interface Settings { sj: string; session: string }
export const defaultSettings = (): Settings => ({ sj: "", session: "" });

export const errorText = (cause: unknown) => (cause instanceof Error ? cause.message : String(cause)).replace(/^Error: /, "");

// ---------- instruments ----------

export const DRUM_TARGETS = ["kick", "snare", "hats", "toms", "overheads", "room", "drums"];
const COLOURS: Record<string, string> = {
  kick: "#ff7a2f", snare: "#ffaa3c", hats: "#f5d050", toms: "#e88a5c", overheads: "#d6b478", room: "#be9678",
  drums: "#ff9254", bass: "#a87cff", guitar: "#50cca0", keys: "#5ca8ff", lead: "#ff78be", master: "#c8ccd4",
};
const TITLES: Record<string, string> = {
  kick: "kick", snare: "snare", hats: "hi-hat", toms: "toms", overheads: "cymbals", room: "room sound",
  drums: "whole kit", bass: "bass", guitar: "guitar", keys: "keys", lead: "lead", master: "whole mix",
};
export const colour = (target: string) => COLOURS[target] ?? COLOURS.master;
/** A target as a musician would say it ("the hi-hat", "the whole mix"). */
export const where = (target: string) => `the ${TITLES[target] ?? target}`;
/** The lane a block's target belongs to. */
export const laneOf = (target: string) => DRUM_TARGETS.includes(target) ? "drums" : target === "master" ? "master" : target;
const LANES: [string, string, "drums" | "notes"][] = [
  ["drums", "Drums", "drums"], ["bass", "Bass", "notes"], ["guitar", "Guitar", "notes"],
  ["keys", "Keys", "notes"], ["lead", "Lead", "notes"], ["master", "Everything", "notes"],
];

// ---------- the session state, as `sj call --json get_state` returns it ----------

export interface ChainEntry {
  block: string; name?: string; version?: number; draft?: boolean; slider?: number; by?: string;
  manifest?: { name?: string; description?: string; slider?: { bipolar?: boolean; neg_label?: string; pos_label?: string } };
}
export interface StateData { bpm?: number; beats?: number; seconds?: number; rev?: number; chains?: Record<string, ChainEntry[]> }

export function soundsOf(data: StateData): SoundChip[] {
  return Object.entries(data.chains ?? {}).flatMap(([target, chain]) => chain.map((entry) => ({
    block: entry.block, name: entry.name || entry.manifest?.name || entry.block, target, draft: !!entry.draft,
  })));
}

export function draftsOf(data: StateData): Draft[] {
  return Object.entries(data.chains ?? {}).flatMap(([target, chain]) => chain.filter((entry) => entry.draft).map((entry) => {
    const name = entry.name || entry.manifest?.name || entry.block;
    const description = (entry.manifest?.description || "").trim().replace(/\.$/, "");
    const version = entry.version ?? 1;
    const lead = version > 1 ? `A new version of ${name} on ${where(target)}` : `${name} on ${where(target)}`;
    return {
      block: entry.block, name, target, where: where(target), version,
      words: description ? `${lead}: ${lowerFirst(description)}.` : `${lead}.`,
      slider: entry.slider ?? 0, bipolar: entry.manifest?.slider?.bipolar ?? true,
      less: entry.manifest?.slider?.neg_label || "less", more: entry.manifest?.slider?.pos_label || "more",
      by: entry.by || "agent",
    };
  }));
}
const lowerFirst = (text: string) => /^[A-Z][a-z]/.test(text) ? text[0].toLowerCase() + text.slice(1) : text;

/** Slider value (-1..1) as the panel shows it. */
export const percent = (value: number) => `${value > 0 ? "+" : value < 0 ? "−" : ""}${Math.round(Math.abs(value) * 100)}%`;

// ---------- the loop (no song yet) ----------

/** The 4-bar loop the session plays, from get_state's text and data. */
export function loopTimeline(text: string, data: StateData, bars = 4): Timeline {
  const bpm = data.bpm ?? 120;
  const beats = data.beats ?? bars * 4;
  const seconds = data.seconds ?? beats * 60 / bpm;
  const barCount = Math.max(1, Math.round(beats / 4)) || bars;
  const plays: Record<string, string> = {};
  for (const [id, title] of [["drums", "Drums"], ["bass", "Bass"], ["guitar", "Guitar"], ["keys", "Keys"], ["lead", "Lead"]]) {
    const match = text.match(new RegExp(`(?:^|\\s)${title}: ([^\\n]*?)(?:\\.(?= [A-Z][a-z]+:)|\\.\\s*$|\\n|$)`, "m"));
    if (match) plays[id] = plainLoopWords(id, match[1]);
  }
  const chords: Timeline["chords"] = [];
  const chordText = text.match(/chords?,? ((?:[A-G][#b]?[a-z0-9]*(?: |\.|$))+)/);
  if (chordText) {
    const names = chordText[1].trim().replace(/\.$/, "").split(/\s+/).filter(Boolean);
    names.forEach((name, i) => chords.push({ at: i * barCount / names.length, name }));
  }
  return {
    kind: "loop", title: `The loop · ${barCount} bars at ${Math.round(bpm)} beats a minute`, bars: barCount, seconds,
    sections: [{ id: "loop", label: "Loop", start: 0, bars: barCount, tempo: bpm, meter: [4, 4], startS: 0, seconds, changed: false }],
    lanes: buildLanes(soundsOf(data), Object.fromEntries(Object.entries(plays).map(([id, words]) => [id, [{ start: 0, bars: barCount, text: words }]])), {}),
    chords,
  };
}

/** Drop the sound-engineering words from get_state's description of what plays. */
function plainLoopWords(id: string, words: string): string {
  let text = words.split(/\. /)[0];
  if (id === "drums") text = text.replace(/ \(\d+ hits\)/, "").replace(/ played on .*$/, "").replace(/, one bus .*$/, "");
  if (id === "guitar") text = text.replace(/a dry direct-input/i, "a plain").replace(/,? not yet through any amp/, "");
  return text.replace(/ \([^)]*\)/g, "");
}

function buildLanes(sounds: SoundChip[], spans: Record<string, Lane["spans"]>, hits: Record<string, Hit[]>): Lane[] {
  return LANES.filter(([id]) => spans[id]?.length || sounds.some((s) => laneOf(s.target) === id)).map(([id, title, kind]) => ({
    id, title, kind, colour: colour(id), spans: spans[id] ?? [], hits: hits[id] ?? [],
    sounds: sounds.filter((s) => laneOf(s.target) === id), changed: [],
  }));
}

// ---------- the song (song.json in the session folder) ----------

export const TPQ = 960;
export interface WNote { at: number; len: number; key: number; vel: number }
export interface SongSection {
  id: string; bars: number; tempo: number; meter: [number, number]; chords?: string;
  drums?: { groove?: string | null; words?: string; tab?: string | null; fill?: string; intensity?: number; edits?: string[] } | null;
  bass?: { style?: string | null; notes?: WNote[] } | null;
  parts?: Record<string, { instrument?: string; comp?: string | null; notes?: WNote[] }>;
}
export interface Song { title: string; key: string; style: string; sections: SongSection[]; order: string[]; rev?: number }

/** Events for one lane in one placed section, when sj can give them (song tool) or the song wrote them. */
export interface PlacedEvents { section: number; lane: string; hits: Hit[] }

/** sj's bass style names, in words a player knows. */
export const BASS_WORDS: Record<string, string> = {
  root8: "steady root notes", root5: "root and fifth", walking: "walking bass", bossa: "bossa nova bass",
  funk16: "funky bass", onedrop: "reggae bass", halftime: "half-time bass", waltz: "waltz bass",
};

const barQuarters = (meter: [number, number]) => 4 * meter[0] / meter[1];

export function songTimeline(song: Song, sounds: SoundChip[], events: PlacedEvents[] = []): Timeline {
  const sections: SectionSpan[] = [];
  const spans: Record<string, Lane["spans"]> = {};
  const hits: Record<string, Hit[]> = {};
  const counts: Record<string, number> = {};
  const chords: Timeline["chords"] = [];
  let bar = 0;
  let seconds = 0;
  let index = -1;
  song.order.forEach((id) => {
    const sec = song.sections.find((s) => s.id === id);
    if (!sec) return;
    index++;
    counts[id] = (counts[id] ?? 0) + 1;
    const repeats = song.order.filter((x) => x === id).length > 1;
    const length = sec.bars * barQuarters(sec.meter) * 60 / sec.tempo;
    sections.push({
      id, label: `${titleCase(id)}${repeats ? ` ${counts[id]}` : ""}`, start: bar, bars: sec.bars,
      tempo: sec.tempo, meter: sec.meter, startS: seconds, seconds: length, changed: false,
    });
    const add = (lane: string, text: string) => (spans[lane] ??= []).push({ start: bar, bars: sec.bars, text });
    if (sec.drums) add("drums", sec.drums.tab ? "written beat" : sec.drums.words || "a drummer's groove");
    if (sec.bass) add("bass", sec.bass.notes?.length ? "written bass line" : BASS_WORDS[sec.bass.style ?? ""] ?? `${sec.bass.style || "bass"} bass`);
    for (const [lane, part] of Object.entries(sec.parts ?? {})) add(lane, part.notes?.length ? (part.comp ? `${part.comp} + written` : "written part") : part.comp ? `${part.comp} pattern` : "part");
    const barTicks = TPQ * barQuarters(sec.meter);
    const placed = (notes: WNote[] | undefined) => (notes ?? []).map((n) => ({ at: bar + n.at / barTicks, len: n.len / barTicks, key: n.key, vel: n.vel }));
    const given = events.filter((e) => e.section === index);
    for (const lane of ["drums", "bass", "guitar", "keys", "lead"]) {
      const fromTool = given.filter((e) => e.lane === lane).flatMap((e) => e.hits);
      const written = lane === "bass" ? placed(sec.bass?.notes) : lane === "drums" ? [] : placed(sec.parts?.[lane]?.notes);
      const list = fromTool.length ? fromTool : written;
      if (list.length) (hits[lane] ??= []).push(...list);
    }
    if (sec.chords) {
      const bars = sec.chords.split("|").map((b) => b.trim());
      let previous = "";
      for (let b = 0; b < sec.bars; b++) {
        let text = bars[b % bars.length] || "";
        if (text === "%") text = previous;
        previous = text;
        const names = text.split(/\s+/).filter(Boolean);
        names.forEach((name, i) => {
          if (name !== "." && name !== "%") chords.push({ at: bar + b + i / names.length, name });
        });
      }
    }
    bar += sec.bars;
    seconds += length;
  });
  return {
    kind: "song", title: `${song.title || "Untitled song"}${song.key ? ` · in ${song.key}` : ""}`, bars: bar, seconds,
    sections, lanes: buildLanes(sounds, spans, hits), chords: thinChords(chords),
  };
}

/** What `sj call get_song_events` returns as data. */
export interface SongEventsData {
  rev?: number;
  sections?: { start_s: number; dur_s: number; start_bar: number; bars: number }[];
  lanes?: Record<string, { t_s: number; dur_s: number; key: number; vel: number }[]>;
}
const DRUM_LANES = new Set(["kick", "snare", "hats", "cymbals", "toms"]);

/** The performed notes and hits (from get_song_events), placed in bars per section. */
export function songEvents(data: SongEventsData): PlacedEvents[] {
  const sections = data.sections ?? [];
  const out = new Map<string, PlacedEvents>();
  for (const [name, list] of Object.entries(data.lanes ?? {})) {
    const lane = DRUM_LANES.has(name) ? "drums" : name;
    for (const e of list) {
      const index = sections.findIndex((s, i) => e.t_s < s.start_s + s.dur_s || i === sections.length - 1);
      const s = sections[index];
      if (!s || s.dur_s <= 0 || e.t_s < s.start_s - 0.05) continue;
      const scale = s.bars / s.dur_s;
      const at = s.start_bar + Math.max(0, e.t_s - s.start_s) * scale;
      if (at >= s.start_bar + s.bars) continue;
      const key = `${index}/${lane}`;
      let group = out.get(key);
      if (!group) out.set(key, group = { section: index, lane, hits: [] });
      group.hits.push({ at, len: e.dur_s * scale, key: e.key, vel: e.vel, ...(lane === "drums" ? { drum: name as DrumRow } : {}) });
    }
  }
  return [...out.values()];
}

/** Repeated chords say nothing new: keep a chord only where it changes. */
function thinChords(chords: Timeline["chords"]): Timeline["chords"] {
  return chords.filter((c, i) => i === 0 || chords[i - 1].name !== c.name);
}

const titleCase = (id: string) => id.replace(/[-_]+/g, " ").replace(/\d+$/, (n) => ` ${n}`).replace(/\s+/g, " ").trim().replace(/^./, (c) => c.toUpperCase());

/** Seconds → bars on this timeline (sections may differ in tempo and metre). */
export function barAt(timeline: Timeline, seconds: number): number {
  for (const s of timeline.sections) {
    if (seconds < s.startS + s.seconds) return s.start + Math.max(0, seconds - s.startS) / s.seconds * s.bars;
  }
  return timeline.bars;
}
/** Bars → seconds. */
export function secondsAt(timeline: Timeline, bars: number): number {
  for (const s of timeline.sections) {
    if (bars < s.start + s.bars) return s.startS + Math.max(0, bars - s.start) / s.bars * s.seconds;
  }
  return timeline.seconds;
}

// ---------- what changed since the person last listened ----------

/** A fingerprint per (section, lane) and per sound; compared against what the person last heard. */
export interface Heard { song: Record<string, string>; sounds: Record<string, string> }

export function fingerprint(song: Song | null, data: StateData): Heard {
  const result: Heard = { song: {}, sounds: {} };
  for (const sec of song?.sections ?? []) {
    const base = { bars: sec.bars, tempo: sec.tempo, meter: sec.meter, chords: sec.chords ?? "" };
    result.song[`${sec.id}/form`] = JSON.stringify(base);
    result.song[`${sec.id}/drums`] = JSON.stringify(sec.drums ?? null);
    result.song[`${sec.id}/bass`] = JSON.stringify(sec.bass ?? null);
    for (const lane of ["guitar", "keys", "lead"]) result.song[`${sec.id}/${lane}`] = JSON.stringify(sec.parts?.[lane] ?? null);
  }
  for (const [target, chain] of Object.entries(data.chains ?? {})) {
    for (const entry of chain) result.sounds[`${target}/${entry.block}`] = `${entry.version ?? 1}:${entry.slider ?? 0}:${entry.draft ? "d" : "k"}`;
  }
  return result;
}

/** Marks what differs from `heard` on the timeline. Returns how many things changed. */
export function markChanges(timeline: Timeline, now: Heard, heard: Heard | null): number {
  if (!heard) return 0;
  let count = 0;
  const songChanged = new Set(Object.keys(now.song).filter((k) => now.song[k] !== heard.song[k]));
  // A sound change on a lane is heard everywhere the lane plays.
  const soundLanes = new Set(Object.keys(now.sounds).filter((k) => now.sounds[k] !== heard.sounds[k])
    .concat(Object.keys(heard.sounds).filter((k) => !(k in now.sounds))).map((k) => laneOf(k.split("/")[0])));
  count += soundLanes.size;
  for (const section of timeline.sections) {
    if (timeline.kind === "song" && songChanged.has(`${section.id}/form`)) { section.changed = true; count++; }
  }
  for (const lane of timeline.lanes) {
    if (soundLanes.has(lane.id) || (lane.id === "master" && soundLanes.has("master"))) {
      lane.changed.push({ start: 0, bars: timeline.bars });
      continue;
    }
    if (timeline.kind !== "song") continue;
    for (const section of timeline.sections) {
      if (songChanged.has(`${section.id}/${lane.id}`)) { lane.changed.push({ start: section.start, bars: section.bars }); count++; }
    }
  }
  return count;
}

// ---------- the activity feed, from log.jsonl ----------

export interface LogLine {
  t: number; by?: string; call?: string; error?: boolean; query?: string | null;
  // Build attempts (create_block / revise_block):
  tool?: string; block?: string; target?: string; version?: number; ok?: boolean; stage?: string;
  extra?: { fails?: string[]; warns?: string[] };
  recipe?: string;
}

const QUIET = new Set(["get_state"]);

/** One plain line per thing the agent did, newest last. `names` maps block ids to names. */
export function feedOf(lines: LogLine[], names: Record<string, { name: string; target: string }>, decided: Decided[] = []): FeedItem[] {
  const items: FeedItem[] = [];
  let attempts: LogLine[] = [];
  for (const line of lines) {
    if (line.stage !== undefined) { attempts.push(line); continue; }
    if (!line.call) continue;
    const who = !line.by || line.by === "agent" ? "agent" : line.by;
    // The panel itself reads state and plays the mix as the human: that is not news.
    if (who === "human" && (QUIET.has(line.call) || line.call === "export_wav" || line.call === "export_song_wav" || line.call.startsWith("get_") || line.call === "render_song")) continue;
    const tries = attempts.filter((a) => a.tool === line.call);
    attempts = [];
    // Reading the session, the guide or the song is what the agent does between every step: not news either.
    if ((QUIET.has(line.call) || line.call.startsWith("get_")) && !line.error) continue;
    let text = describe(line, tries, names);
    if (!text) continue;
    if (who === "human" && !line.error && (line.call === "accept" || line.call === "reject")) {
      const mine = decided.find((d) => d.call === line.call && Math.abs(d.t - line.t) < 5_000);
      if (mine) text = `you ${line.call === "accept" ? "kept" : "discarded"} ${mine.name}`;
    }
    const build = line.call === "create_block" || line.call === "revise_block";
    if (line.error && !build) text = triedTo(text);
    // A failed step the agent then got right is part of the story, not an alarm: fold it in.
    if (!line.error && !build) {
      let failures = 0;
      for (let i = items.length - 1; i >= Math.max(0, items.length - 6); i--) {
        const item = items[i];
        if (item.failed && item.call === line.call && item.who === who) { failures += item.count; items.splice(i, 1); }
      }
      if (failures) text += ` (took ${failures + 1} tries)`;
    }
    const last = items.at(-1);
    if (last && last.text === text && last.who === who && last.failed === !!line.error) { last.count++; last.t = line.t; continue; }
    items.push({ t: line.t, who, text, failed: !!line.error || (tries.length > 0 && !tries.some((a) => a.ok)), count: 1, call: line.call });
  }
  return items.slice(-60);
}

const BASE: Record<string, string> = {
  changed: "change", wrote: "write", looked: "look", made: "make", moved: "move", took: "take", recorded: "record",
  read: "read", placed: "place", picked: "pick", went: "go", played: "play", kept: "keep", discarded: "discard",
  measured: "measure", tested: "test",
};

/** "changed the drums in a section" → "tried to change the drums in a section, but it did not work". */
export function triedTo(text: string): string {
  const you = text.startsWith("you ");
  const rest = you ? text.slice(4) : text;
  const [verb, ...words] = rest.split(" ");
  const base = BASE[verb];
  const body = base ? `tried to ${[base, ...words].join(" ")}` : `tried: ${rest}`;
  return `${you ? "you " : ""}${body}, but it did not work`;
}

function describe(line: LogLine, tries: LogLine[], names: Record<string, { name: string; target: string }>): string {
  const call = line.call!;
  const final = tries.at(-1);
  const block = final?.block;
  const known = block ? names[block] : undefined;
  const sound = known ? `${known.name}` : "a new sound";
  const on = known ? ` for ${where(known.target)}` : final?.target ? ` for ${where(final.target)}` : "";
  const human = line.by === "human";
  const failedTries = tries.filter((a) => !a.ok).length;
  const effort = tries.length > 1 ? ` (took ${tries.length} tries)` : "";
  switch (call) {
    case "get_state": return "looked at the session";
    case "get_guide": return "read the guide";
    case "get_faust_doc": return "read up on how to build a sound";
    case "search_library": return line.query ? `looked for ideas: “${line.query}”` : "looked for ideas";
    case "create_block":
      if (line.error || (tries.length && !tries.some((a) => a.ok))) return `tried to make a sound${on}, but it did not pass its checks${failedTries > 1 ? ` (${failedTries} tries)` : ""}`;
      return `made ${sound}${on}${effort}`;
    case "revise_block":
      if (line.error || (tries.length && !tries.some((a) => a.ok))) return `tried to change ${known ? known.name : "a sound"}, but the new version did not pass its checks`;
      return `changed ${known ? known.name : "a sound"}${on}${effort}`;
    case "render_and_measure": return "measured how a change sounds";
    case "probe_block": return "tested a sound";
    case "set_slider": return human ? "you moved a strength slider" : "moved a strength slider";
    case "set_option": return "changed a sound's option";
    case "move_block": return "moved a sound earlier or later in its chain";
    case "remove_block": return "took a sound out";
    case "set_mix": return "changed how loud the instruments are";
    case "set_loop": return "changed the loop";
    case "accept": return human ? "you kept a sound" : "kept a sound";
    case "reject": return human ? "you discarded a sound" : "discarded a sound";
    case "export_wav": return "recorded the mix to a file";
    case "get_song": return "read the song";
    case "get_song_events": return "looked at every note in the song";
    case "get_song_options": return "looked at which instruments and styles a song can use";
    case "set_song": return "changed the song's order or title";
    case "set_section": return "wrote or changed a section";
    case "set_tempo": return "changed the tempo";
    case "find_grooves": return line.query ? `looked for a drum groove: “${line.query}”` : "looked for a drum groove";
    case "set_drums": return "changed the drums in a section";
    case "set_bass": return "changed the bass in a section";
    case "set_part": return "wrote or changed a part";
    case "set_take": return "placed a recording in the song";
    case "remove_from_song": return "took something out of the song";
    case "undo_song": return "went back to an earlier version of the song";
    case "render_song": return "played the song through to check it";
    case "set_song_loop": return "picked a section to work on as the loop";
    case "export_song_wav": return "recorded the song to a file";
    default: {
      const words = call.replace(/_/g, " ").replace(/^get /, "read the ").replace(/^set /, "set the ");
      return human ? `you: ${words}` : words;
    }
  }
}

/** "made Punch" → "Made Punch", with the agent name when there are several. */
export function feedText(item: FeedItem): string {
  const text = item.text.replace(/^you(:)? /, (_m, colon) => colon ? "You: " : "You ");
  const lead = item.who === "agent" || item.who === "human" ? text : `${item.who}: ${text}`;
  return `${lead[0].toUpperCase()}${lead.slice(1)}${item.count > 1 ? ` ×${item.count}` : ""}`;
}
