// What the panel draws: a SuperJam song laid out in seconds, built from the project's song.json (free tracks) and,
// when the song has band parts, from `get_song_events` (the band's notes as they play). Shared by the main
// process and the panel; no Node or DOM here.

export const TPQ = 960;

export interface Part {
  id: string;
  name: string;
  start_s: number;
  dur_s: number;
  bars: number;
  start_bar: number;
  tempo: number;
  /** Quarter notes in a bar. */
  beats: number;
  /** One chord name per bar ("" when none is written). */
  chords: string[];
}

export interface Row {
  id: string;
  name: string;
  colour: string;
  /** Muted, or another row is soloed. */
  quiet: boolean;
  /** "notes": pitched (y is the pitch); "hits": drums (y is the drum, height is how hard). */
  kind: "notes" | "hits";
  /** Flat [start_s, dur_s, y (0 top to 1 bottom), vel (0 to 1)] per note. */
  notes: number[];
  /** Flat [start_s, end_s] per recording placed on the row. */
  clips: number[];
  /** Drum rows only: how many drums share the row (the height of one). */
  lanes?: number;
}

export interface SongView {
  title: string;
  key: string;
  rev: number;
  bpm: number;
  /** Where the music ends and where the last ring dies away. */
  end_s: number;
  total_s: number;
  parts: Part[];
  rows: Row[];
}

/** The panel's whole picture of one session. */
export interface Status {
  /** The project folder the panel follows, "" when none yet. */
  project: string;
  name: string;
  song: SongView | null;
  /** When the song last changed while the panel watched (ms). */
  changed: number;
  /** Changes whenever the song or its sound does: a render of another version is out of date. */
  version: string;
  /** A plain sentence about something that went wrong, or "". */
  problem: string;
  /** False when SuperJam is not on this Mac. */
  found: boolean;
}

export const emptyStatus = (found = true): Status => ({ project: "", name: "", song: null, changed: 0, version: "", problem: "", found });

// ---------------------------------------------------------------------------------------------------------------
// Names and colours, as the window shows them (app/src/builder.rs part_title, app/src/widgets.rs, ui/tracks.rs).

const INSTRUMENTS = ["drums", "drum", "bass", "keys", "guitar", "guitars", "lead", "voice", "vocals", "vox", "horns", "strings", "synth", "piano", "pad", "beat", "kick", "band"];

export function partTitle(id: string): string {
  if (/^[a-z]$/.test(id)) return `Idea ${id.toUpperCase()}`;
  let words = id.replace(/[-_]/g, " ");
  for (const inst of INSTRUMENTS) for (const end of ["in", "out"]) if (words === `${inst}${end}`) words = `${inst} ${end}`;
  return words.charAt(0).toUpperCase() + words.slice(1);
}

export const LANE_COLOURS: Record<string, string> = {
  drums: "#ff9254", bass: "#a87cff", guitar: "#50cca0", keys: "#5ca8ff", lead: "#ff78be", voice: "#78deec",
};
const PALETTE = ["#6eaaff", "#78d296", "#e696dc", "#f0c85a", "#8cdce6", "#fa8c78", "#b4a0fa", "#c8dc6e"];
const BAND_LANES = ["drums", "bass", "guitar", "keys", "lead", "voice"];

export function trackColour(track: { name?: string; role?: string; color?: string; parts?: Record<string, { id?: string; kind?: string }[]> }): string {
  if (/^#[0-9a-f]{6}$/i.test(track.color ?? "")) return track.color!.toLowerCase();
  const role = track.role ?? "";
  if (BAND_LANES.includes(role)) {
    const made = Object.values(track.parts ?? {}).flat().some((clip) => (clip.kind === "notes" && clip.id?.startsWith(`${role}-`)) || (role === "voice" && clip.kind === "audio" && clip.id?.startsWith("take-")));
    if (made) return LANE_COLOURS[role];
  }
  let h = 7;
  for (const byte of new TextEncoder().encode(track.name ?? "")) h = (Math.imul(h, 31) + byte) >>> 0;
  return PALETTE[h % PALETTE.length];
}

// ---------------------------------------------------------------------------------------------------------------
// song.json, as far as the panel reads it (crates/song/src/model.rs and tracks.rs).

interface RawTake { lane?: string; at_bar?: number; len_bars?: number | null }
interface RawSection { id: string; name?: string; bars?: number; tempo?: number; meter?: [number, number]; chords?: string; drums?: unknown; bass?: unknown; parts?: unknown; takes?: RawTake[] }
type RawNote = [number, number, number | string, number, ...unknown[]];
type RawClip = { kind: "notes"; id: string; notes: RawNote[] } | { kind: "audio"; id: string; at?: number; len_s?: number; loop_bars?: number; played_bpm?: number };
interface RawTrack { id: string; name: string; role?: string; color?: string; mute?: boolean; solo?: boolean; parts?: Record<string, RawClip[]> }
export interface RawSong { title?: string; key?: string; rev?: number; ending?: string; sections?: RawSection[]; order?: string[]; tracks?: RawTrack[]; lane_names?: Record<string, string> }

/** What `get_song_events` returns, in part. */
export interface Events {
  rev?: number;
  end_s?: number;
  total_s?: number;
  sections?: { id: string; name?: string; nth?: number; start_s: number; dur_s: number; start_bar: number; bars: number; tempo: number; meter: string }[];
  lanes?: Record<string, { t_s: number; dur_s: number; key: number; vel: number }[]>;
}

/**
 * Where the person's recorded takes play, as `[start, end]` seconds per lane. Read from song.json rather than
 * asked of SuperJam, so the panel never needs the recordings themselves. A take with no length set plays to the
 * end of its recording; the panel can't know that without opening the file, so it draws to the end of the part.
 */
export function takeClips(song: RawSong, parts: Part[]): Map<string, number[]> {
  const byId = new Map((song.sections ?? []).map((s) => [s.id, s]));
  const out = new Map<string, number[]>();
  for (const part of parts) {
    const takes = byId.get(part.id)?.takes;
    if (!Array.isArray(takes)) continue;
    const bar_s = (part.beats * 60) / part.tempo;
    const end = part.start_s + part.dur_s;
    for (const take of takes) {
      if (!take?.lane) continue;
      const start = part.start_s + Math.max(0, take.at_bar ?? 0) * bar_s;
      const stop = take.len_bars && take.len_bars > 0 ? start + take.len_bars * bar_s : end;
      if (!(stop > start)) continue;
      const clips = out.get(take.lane) ?? [];
      clips.push(start, stop);
      out.set(take.lane, clips);
    }
  }
  return out;
}

function laneName(song: RawSong, lane: string): string {
  const name = song.lane_names?.[lane]?.trim() || lane;
  return name.charAt(0).toUpperCase() + name.slice(1);
}

/** Whether the band plays anything in the song: then its notes come from SuperJam, not from song.json. */
export function hasBand(song: RawSong): boolean {
  return (song.sections ?? []).some((s) => s.drums || s.bass || (s.parts && Object.keys(s.parts as object).length) || (Array.isArray(s.takes) ? s.takes.length : s.takes));
}

/** One chord name per bar. "%" repeats the bar before and "." holds a chord for a beat, so
 * "Em | % | C . . D" reads as Em, Em, "C D". The list repeats when shorter than the part. */
export function chordsOf(text: string | undefined, bars: number): string[] {
  const cells = (text ?? "").split("|").map((c) => c.trim()).filter((c, i, all) => c || i < all.length - 1);
  if (!cells.length) return Array(bars).fill("");
  const out: string[] = [];
  for (let i = 0; i < bars; i++) {
    const cell = cells[i % cells.length];
    if (cell === "%") { out.push(out[i - 1] ?? ""); continue; }
    const words = cell.split(/\s+/).filter((w) => w && !["%", ".", "-", "/"].includes(w));
    out.push(words.filter((w, j) => w !== words[j - 1]).join(" "));
  }
  return out;
}

function beatsOf(meter: [number, number] | string | undefined): number {
  const [n, d] = typeof meter === "string" ? meter.split("/").map(Number) : meter ?? [4, 4];
  return n > 0 && d > 0 ? (n * 4) / d : 4;
}

/** The parts in playing order, placed in seconds. */
export function placeParts(song: RawSong, events?: Events): Part[] {
  const byId = new Map((song.sections ?? []).map((s) => [s.id, s]));
  if (events?.sections?.length) {
    return events.sections.map((p) => ({
      id: p.id, name: partTitle(p.name || p.id), start_s: p.start_s, dur_s: p.dur_s, bars: p.bars,
      start_bar: p.start_bar, tempo: p.tempo, beats: beatsOf(p.meter), chords: chordsOf(byId.get(p.id)?.chords, p.bars),
    }));
  }
  const parts: Part[] = [];
  let t = 0;
  let bar = 0;
  for (const id of song.order ?? []) {
    const s = byId.get(id);
    if (!s) continue;
    const bars = Math.max(0, s.bars ?? 0);
    const tempo = s.tempo && s.tempo > 0 ? s.tempo : 120;
    const beats = beatsOf(s.meter);
    const dur = (bars * beats * 60) / tempo;
    parts.push({ id, name: partTitle(s.name || id), start_s: t, dur_s: dur, bars, start_bar: bar, tempo, beats, chords: chordsOf(s.chords, bars) });
    t += dur;
    bar += bars;
  }
  return parts;
}

const DRUMS = ["kick", "snare", "hats", "toms", "cymbals"];
// The usual order of a kit's rows, top to bottom as the window draws them; other rows follow in the order they come.
const KIT_ORDER = ["crash", "ride", "cymbals", "hat", "hats", "hihat", "open", "tom", "toms", "snare", "rim", "clap", "kick"];

function pitched(notes: number[], rawPitches: number[]): void {
  if (!rawPitches.length) return;
  let lo = 127, hi = 0;
  for (const p of rawPitches) { lo = Math.min(lo, p); hi = Math.max(hi, p); }
  const range = Math.max(hi - lo, 5);
  for (let i = 0; i < rawPitches.length; i++) notes[i * 4 + 2] = 1 - (rawPitches[i] - lo) / range;
}

function kitRank(name: string): number {
  const lower = name.toLowerCase();
  const i = KIT_ORDER.findIndex((k) => lower.startsWith(k));
  return i < 0 ? KIT_ORDER.length : i;
}

/** The song as the panel draws it. */
export function songView(song: RawSong, events?: Events): SongView {
  const parts = placeParts(song, events);
  const end = parts.length ? parts[parts.length - 1].start_s + parts[parts.length - 1].dur_s : 0;
  const rows: Row[] = [];
  const soloed = (song.tracks ?? []).some((t) => t.solo);

  // The band, from SuperJam's own reading of the song.
  if (events?.lanes) {
    const lanes = events.lanes;
    const takes = takeClips(song, parts);
    const clipsOf = (lane: string) => takes.get(lane) ?? [];
    const kit = DRUMS.filter((d) => lanes[d]?.length);
    if (kit.length) {
      const notes: number[] = [];
      kit.forEach((d, i) => { for (const e of lanes[d]) notes.push(e.t_s, 0, i / kit.length, e.vel / 127); });
      rows.push({ id: "band:drums", name: laneName(song, "drums"), colour: LANE_COLOURS.drums, quiet: false, kind: "hits", notes, clips: clipsOf("drums"), lanes: kit.length });
    }
    for (const lane of ["bass", "guitar", "keys", "lead", "voice"]) {
      const events_ = lanes[lane] ?? [];
      const clips = clipsOf(lane);
      if (!events_.length && !clips.length) continue;
      const notes: number[] = [];
      for (const e of events_) notes.push(e.t_s, e.dur_s, 0, e.vel / 127);
      pitched(notes, events_.map((e) => e.key));
      rows.push({ id: `band:${lane}`, name: laneName(song, lane), colour: LANE_COLOURS[lane], quiet: false, kind: "notes", notes, clips });
    }
  }

  // Free tracks, straight from song.json.
  for (const track of song.tracks ?? []) {
    const notes: number[] = [];
    const pitches: number[] = [];
    const hits: { t: number; row: string; vel: number }[] = [];
    const clips: number[] = [];
    for (const part of parts) {
      const tick = 60 / (part.tempo * TPQ);
      for (const clip of track.parts?.[part.id] ?? []) {
        if (clip.kind === "notes") {
          for (const [at, len, key, vel] of clip.notes ?? []) {
            const t = part.start_s + at * tick;
            if (typeof key === "string") hits.push({ t, row: key, vel: (vel ?? 100) / 127 });
            else { notes.push(t, Math.max(0, len) * tick, 0, (vel ?? 100) / 127); pitches.push(key); }
          }
        } else if (clip.kind === "audio") {
          const t = part.start_s + (clip.at ?? 0) * tick;
          const bar_s = (part.beats * 60) / part.tempo;
          let len = clip.loop_bars ? clip.loop_bars * bar_s : clip.len_s != null ? clip.len_s * (clip.played_bpm ? clip.played_bpm / part.tempo : 1) : part.start_s + part.dur_s - t;
          if (!(len > 0)) len = part.start_s + part.dur_s - t;
          clips.push(t, t + len);
        }
      }
    }
    pitched(notes, pitches);
    const quiet = !!track.mute || (soloed && !track.solo);
    const colour = trackColour(track);
    if (hits.length && !notes.length) {
      const names = [...new Set(hits.map((h) => h.row))].sort((a, b) => kitRank(a) - kitRank(b));
      const flat: number[] = [];
      for (const h of hits) flat.push(h.t, 0, names.indexOf(h.row) / names.length, h.vel);
      rows.push({ id: track.id, name: track.name, colour, quiet, kind: "hits", notes: flat, clips, lanes: names.length });
    } else {
      // A pitched track that also has a few named hits shows its pitched notes.
      rows.push({ id: track.id, name: track.name, colour, quiet, kind: "notes", notes, clips });
    }
  }

  return {
    title: song.title?.trim() && song.title.trim() !== "untitled" ? song.title.trim() : "",
    key: song.key ?? "",
    rev: song.rev ?? 0,
    bpm: parts[0]?.tempo ?? 0,
    end_s: events?.end_s ?? end,
    total_s: Math.max(events?.total_s ?? 0, end + (song.ending === "ring" || !song.ending ? 2 : 0)),
    parts,
    rows,
  };
}

/** "2:05" */
export function clock(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
