import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show, untrack } from "solid-js";
import { ICON, TOOLBAR_LOGO } from "./logo";
import { styles } from "./styles";
import { clock, emptyStatus } from "./song";
import type { Part, Row, SongView, Status } from "./song";
import type { Mention } from "./activity";

export interface Scope { key: string; serverID: string; sessionID: string; directory: string }

type Call<I, O = void> = (input: I, options?: { signal?: AbortSignal }) => Promise<O>;
export interface BridgeLike {
  watch: Call<Scope, string>;
  release: Call<Scope>;
  status: Call<Scope, string>;
  discover: Call<{ scope: Scope; mentions: Mention[] }>;
  listen: Call<Scope, string>;
  open: Call<Scope>;
  on(event: "updated", listener: (event: { key: string }) => void): () => void;
}

export interface JamProps {
  bridge: BridgeLike;
  scope: () => Scope;
  /** The session runs on this Mac, so its project folders are here. */
  local: () => boolean;
  /** Project folders the session's tools named, newest last. */
  mentions: (scope: Scope, signal: AbortSignal) => Promise<Mention[]>;
}

interface Sound { url: string; version: string; project: string }

const ROW_H = 26;
const errorText = (cause: unknown) => (cause instanceof Error ? cause.message : String(cause)).replace(/^Error: /, "");

/** A data URI as a Blob URL, which seeks without holding the whole string in the element. */
function soundUrl(data: string): string {
  try {
    const [head, body] = data.split(",", 2);
    const mime = head.match(/^data:([^;]+)/)?.[1] ?? "audio/mp4";
    const bytes = Uint8Array.from(atob(body), (c) => c.charCodeAt(0));
    return URL.createObjectURL(new Blob([bytes], { type: mime }));
  } catch {
    return data;
  }
}

/** "bar 5" at a time in the song. */
function barAt(parts: Part[], t: number): number {
  for (const part of parts) {
    if (t < part.start_s + part.dur_s || part === parts[parts.length - 1]) {
      const bar_s = (part.beats * 60) / part.tempo;
      return part.start_bar + Math.min(part.bars - 1, Math.max(0, Math.floor((t - part.start_s) / bar_s))) + 1;
    }
  }
  return 1;
}

function Icon(props: { d: string; size?: number }) {
  return <svg width={props.size ?? 12} height={props.size ?? 12} viewBox="0 0 12 12" aria-hidden="true"><path d={props.d} /></svg>;
}
const PLAY = "M3 1.5v9l7.5-4.5z";
const PAUSE = "M2.5 1.5h2.6v9H2.5zM6.9 1.5h2.6v9H6.9z";
const START = "M1.5 1.5h1.8v9H1.5zM10.5 1.5v9L4 6z";

export function JamUI(props: JamProps) {
  const [status, setStatus] = createSignal<Status>(emptyStatus());
  const [sound, setSound] = createSignal<Sound | null>(null);
  const [playing, setPlaying] = createSignal(false);
  const [preparing, setPreparing] = createSignal(false);
  const [position, setPosition] = createSignal(0);
  const [problem, setProblem] = createSignal("");
  const [notice, setNotice] = createSignal("");
  const [now, setNow] = createSignal(Date.now());
  const player = new Audio();
  player.preload = "auto";
  let generation = 0;
  let frame = 0;

  const song = () => status().song;
  const hasMusic = () => !!song() && song()!.parts.some((p) => p.bars > 0);
  const span = () => Math.max(song()?.total_s ?? 0, song()?.end_s ?? 0, 1);
  const stale = () => !!sound() && (sound()!.version !== status().version || sound()!.project !== status().project);

  /** Lets go of the sound, and of any sound still being made: it belongs to another song now. */
  const forget = () => {
    generation++;
    setPreparing(false);
    player.pause();
    cancelAnimationFrame(frame);
    setPlaying(false);
    const old = untrack(sound);
    if (old) {
      player.removeAttribute("src");
      player.load();
      if (old.url.startsWith("blob:")) URL.revokeObjectURL(old.url);
    }
    setSound(null);
  };

  let session: AbortController | undefined;

  // One session at a time: follow its project, and ask which projects its tools named.
  createEffect(() => {
    const scope = props.scope();
    const local = props.local();
    forget();
    setStatus(emptyStatus());
    setPosition(0);
    setProblem("");
    setNotice("");
    if (!local) return;
    const controller = new AbortController();
    session = controller;
    let alive = true;
    let watching = false;
    let named = "";
    const poll = async () => {
      try {
        const raw = watching ? await props.bridge.status(scope, { signal: controller.signal }) : await props.bridge.watch(scope, { signal: controller.signal });
        watching = true;
        if (!alive) return;
        const next = JSON.parse(raw) as Status;
        if (next.project !== status().project) { forget(); setPosition(0); }
        setStatus(next);
      } catch (cause) {
        if (alive && !controller.signal.aborted) setProblem(errorText(cause));
      }
    };
    const look = async () => {
      try {
        const mentions = await props.mentions(scope, controller.signal);
        const key = JSON.stringify(mentions);
        if (!alive || key === named) return;
        named = key;
        await props.bridge.discover({ scope, mentions }, { signal: controller.signal });
        void poll();
      } catch {
        // An older OpenCode server without the plugin's server half: the panel still shows what it follows.
      }
    };
    void poll().then(look);
    const unsubscribe = props.bridge.on("updated", (event) => { if (event.key === scope.key) void poll(); });
    const timer = setInterval(() => { void poll(); void look(); }, 1_500);
    onCleanup(() => {
      alive = false;
      controller.abort();
      if (session === controller) session = undefined;
      clearInterval(timer);
      unsubscribe();
      void props.bridge.release(scope).catch(() => {});
    });
  });

  onMount(() => {
    const ticker = setInterval(() => setNow(Date.now()), 5_000);
    const ended = () => { cancelAnimationFrame(frame); setPlaying(false); setPosition(0); };
    player.addEventListener("ended", ended);
    onCleanup(() => { clearInterval(ticker); player.removeEventListener("ended", ended); forget(); });
  });

  createEffect(on(notice, (text) => {
    if (!text) return;
    const timer = setTimeout(() => setNotice(""), 6_000);
    onCleanup(() => clearTimeout(timer));
  }));

  const follow = () => {
    setPosition(player.currentTime);
    frame = requestAnimationFrame(follow);
  };

  const pause = () => {
    player.pause();
    cancelAnimationFrame(frame);
    setPosition(player.currentTime);
    setPlaying(false);
  };

  const play = async () => {
    if (playing()) return pause();
    if (!hasMusic() || preparing()) return;
    setProblem("");
    const mine = generation;
    const signal = session?.signal;
    let current = sound();
    if (!current || stale()) {
      setPreparing(true);
      try {
        const answer = JSON.parse(await props.bridge.listen(props.scope(), { signal })) as { audio: string; version: string; project: string };
        // Another session or another project since: this sound is not the song on screen.
        if (mine !== generation || answer.project !== status().project) return;
        if (current?.url.startsWith("blob:")) URL.revokeObjectURL(current.url);
        current = { url: soundUrl(answer.audio), version: answer.version, project: answer.project };
        setSound(current);
        player.src = current.url;
      } catch (cause) {
        if (mine === generation) setProblem(errorText(cause));
        return;
      } finally {
        if (mine === generation) setPreparing(false);
      }
    }
    try {
      player.currentTime = Math.min(position(), Math.max(0, (player.duration || span()) - 0.05));
      await player.play();
      setPlaying(true);
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(follow);
    } catch (cause) {
      setProblem(`The song could not play here: ${errorText(cause)}`);
    }
  };

  const seek = (t: number) => {
    const at = Math.max(0, Math.min(t, span()));
    setPosition(at);
    if (sound()) player.currentTime = at;
  };

  const open = async () => {
    try {
      await props.bridge.open(props.scope());
      setNotice(`Opened "${status().name}" in SuperJam.`);
    } catch (cause) {
      setProblem(errorText(cause));
    }
  };

  const line = createMemo((): { text: string; bad?: boolean } => {
    const s = status();
    if (!props.local()) return { text: "This panel needs OpenCode running on this Mac, where your songs are." };
    if (problem()) return { text: problem(), bad: true };
    if (!s.found) return { text: "SuperJam isn't installed on this Mac, so songs can be seen here but not played.", bad: true };
    if (preparing()) return { text: "Getting the song ready to play. This takes a few seconds." };
    if (notice()) return { text: notice() };
    if (s.problem) return { text: s.problem, bad: true };
    if (!s.project) return { text: "Waiting for your agent to start a song." };
    if (stale() && playing()) return { text: "Your agent changed the song. Play it again to hear the new version." };
    if (s.changed && now() - s.changed < 60_000) return { text: "Your agent changed the song just now." };
    return { text: `Showing "${s.name}". What your agent changes shows up here.` };
  });

  const keys = (event: KeyboardEvent) => {
    if (event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement) return;
    if (event.key === " ") { event.preventDefault(); void play(); }
    else if (event.key === "Home") { event.preventDefault(); seek(0); }
  };

  return (
    <div class="sj" tabindex="0" onKeyDown={keys}>
      <style>{styles}</style>
      <div class="top">
        <img class="logo" src={TOOLBAR_LOGO} alt="SuperJam" />
        <span class="project" title={status().project}>{status().name}</span>
        <Show when={status().project}><div class="sep" /></Show>
        <button class="bare" title="Back to the start (Home)" disabled={!hasMusic()} onClick={() => seek(0)}><Icon d={START} /></button>
        <button class="bare" title={playing() ? "Stop (space)" : "Play the song (space)"} disabled={!hasMusic() || !status().found || !props.local()} onClick={() => void play()}>
          <Show when={!preparing()} fallback={<span class="busy" />}><Icon d={playing() ? PAUSE : PLAY} /></Show>
        </button>
        <span class="clock mono">
          <span class="bar">bar {song() ? barAt(song()!.parts, position()) : 1}</span>
          <span>{clock(position())}</span>
        </span>
        <span class="grow" />
        <Show when={status().project}>
          <button title="Open this project in the SuperJam window" onClick={() => void open()}>Open<span class="open-label"> in SuperJam</span></button>
        </Show>
      </div>

      <Show when={hasMusic()} fallback={<Nothing status={status()} local={props.local()} />}>
        <div class="song">
          <div class="head">
            <span class="title">{song()!.title || status().name}</span>
            <span>{clock(song()!.end_s)} · {song()!.parts.length} {song()!.parts.length === 1 ? "part" : "parts"}</span>
            <Show when={song()!.bpm}><span class="more">{Math.round(song()!.bpm)} bpm</span></Show>
          </div>
          <div class="scroll">
            <Timeline song={song()!} span={span()} position={position()} onSeek={seek} />
          </div>
        </div>
      </Show>

      <div class={`status${line().bad ? " bad" : ""}`} title={line().text}><span>{line().text}</span></div>
    </div>
  );
}

function Nothing(props: { status: Status; local: boolean }) {
  return (
    <div class="nothing">
      <img class="icon" src={ICON} alt="" />
      <h2>No song yet</h2>
      <p>
        <Show when={props.status.project} fallback="Ask your agent for a song. It shows up here as soon as your agent starts it, and you can play it from here.">
          Your agent hasn't put any music in "{props.status.name}" yet. It shows up here as soon as it does.
        </Show>
      </p>
    </div>
  );
}

const FAMILY = `"Ubuntu","Ubuntu Light",-apple-system,BlinkMacSystemFont,"Segoe UI",system-ui,sans-serif`;
const NAME_FONT = `13px ${FAMILY}`;
const SMALL_FONT = `10.5px ${FAMILY}`;
let measurer: CanvasRenderingContext2D | null | undefined;
function textWidth(text: string, font: string): number {
  if (measurer === undefined) measurer = document.createElement("canvas").getContext("2d");
  if (!measurer) return text.length * 7;
  measurer.font = font;
  return measurer.measureText(text).width;
}

function Timeline(props: { song: SongView; span: number; position: number; onSeek: (t: number) => void }) {
  let box!: HTMLDivElement;
  let canvas!: HTMLCanvasElement;
  const [width, setWidth] = createSignal(0);
  onMount(() => {
    const observer = new ResizeObserver(() => setWidth(canvas.clientWidth));
    observer.observe(canvas);
    setWidth(canvas.clientWidth);
    onCleanup(() => observer.disconnect());
  });

  const x = (t: number) => (t / props.span) * width();

  // Part names: with the bar count when there is room, the name alone when not, and clipped
  // (not "In...") when even that does not fit.
  const labels = createMemo(() => props.song.parts.map((part) => {
    const room = x(part.dur_s) - 12;
    const count = `${part.bars} ${part.bars === 1 ? "bar" : "bars"}`;
    const name = textWidth(part.name, NAME_FONT);
    return { part, count: name + 6 + textWidth(count, SMALL_FONT) <= room ? count : "" };
  }));

  // Bar numbers and chords, each only where it fits before the next one.
  const ticks = createMemo(() => {
    const w = width();
    const bars: { left: number; num: number; chord: string; showNum: boolean }[] = [];
    if (!w) return bars;
    const total = props.song.parts.reduce((n, p) => n + p.bars, 0) || 1;
    const perBar = w / total;
    const widest = textWidth(String(total), SMALL_FONT) + 10;
    let every = 1;
    while (every * perBar < widest) every *= 2;
    const all: { left: number; num: number; chord: string }[] = [];
    for (const part of props.song.parts) {
      const bar_s = (part.beats * 60) / part.tempo;
      for (let i = 0; i < part.bars; i++) {
        all.push({ left: x(part.start_s + i * bar_s), num: part.start_bar + i + 1, chord: part.chords[i] ?? "" });
      }
    }
    // A part shows its chords only when every change in it fits: a row with some chords
    // missing would read as bars with no chord.
    let i = 0;
    let last = "";
    for (const part of props.song.parts) {
      const mine = all.slice(i, i + part.bars);
      const shown: string[] = [];
      let fits = true;
      mine.forEach((bar, j) => {
        const fresh = bar.chord !== "" && (bar.chord !== last || j === 0);
        last = bar.chord;
        shown.push(fresh ? bar.chord : "");
        if (!fresh) return;
        let next = j + 1;
        while (next < mine.length && mine[next].chord === bar.chord) next++;
        const end = next < mine.length ? mine[next].left : x(part.start_s + part.dur_s);
        if (bar.left + textWidth(bar.chord, SMALL_FONT) + 6 > end) fits = false;
      });
      mine.forEach((bar, j) => bars.push({ ...bar, chord: fits ? shown[j] : "", showNum: (bar.num - 1) % every === 0 }));
      i += part.bars;
    }
    return bars;
  });
  const chordRow = () => ticks().some((tick) => tick.chord);

  createEffect(() => {
    const w = width();
    const rows = props.song.rows;
    const h = rows.length * ROW_H;
    const ratio = window.devicePixelRatio || 1;
    canvas.width = Math.max(1, Math.round(w * ratio));
    canvas.height = Math.max(1, Math.round(h * ratio));
    canvas.style.height = `${h}px`;
    const g = canvas.getContext("2d");
    if (!g || !w) return;
    g.setTransform(ratio, 0, 0, ratio, 0, 0);
    draw(g, w, props.song, props.span, rows);
  });

  const seekAt = (event: MouseEvent) => {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    props.onSeek(((event.clientX - rect.left) / Math.max(1, rect.width)) * props.span);
  };
  const drag = (event: PointerEvent) => {
    if (event.button !== 0) return;
    const target = event.currentTarget as HTMLElement;
    target.setPointerCapture(event.pointerId);
    seekAt(event);
    const move = (e: PointerEvent) => seekAt(e);
    const up = () => { target.removeEventListener("pointermove", move); target.removeEventListener("pointerup", up); };
    target.addEventListener("pointermove", move);
    target.addEventListener("pointerup", up);
  };

  return (
    <div class="timeline" classList={{ chords: chordRow() }} ref={box}>
      <div class="strip">
        <span class="bars-label">bars</span>
        <div class="ruler">
          <For each={labels()}>{({ part, count }) => (
            <div class="part" style={{ left: `${x(part.start_s)}px`, width: `${x(part.dur_s)}px` }} title={`${part.name}: ${part.bars} ${part.bars === 1 ? "bar" : "bars"}`}>
              <div class="name">{part.name}<Show when={count}><i>{count}</i></Show></div>
            </div>
          )}</For>
          <For each={ticks()}>{(tick) => <>
            <Show when={tick.chord}><span class="tick chord" style={{ left: `${tick.left}px` }}>{tick.chord}</span></Show>
            <Show when={tick.showNum}><span class="tick num" style={{ left: `${tick.left}px` }}>{tick.num}</span></Show>
          </>}</For>
        </div>
      </div>
      <div class="rows">
        <div class="names">
          <For each={props.song.rows}>{(row) => (
            <div class={`row-name${row.quiet ? " quiet" : ""}`} title={row.quiet ? `${row.name} (left out)` : row.name}>
              <span class="swatch" style={{ background: row.colour }} />
              <span style={{ color: row.colour }}>{row.name}</span>
            </div>
          )}</For>
        </div>
        <canvas class="lanes" ref={canvas} />
      </div>
      <div class="hit" onPointerDown={drag} title="Click to play from here" />
      <div class="playhead" style={{ left: `calc(var(--names) + ${x(props.position)}px)` }} />
    </div>
  );
}

function alpha(hex: string, a: number): string {
  const n = Number.parseInt(hex.slice(1), 16);
  return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${a})`;
}

/** The rows as the window draws them: dark stripes, a lighter wash on every other part, notes in the row's colour. */
function draw(g: CanvasRenderingContext2D, w: number, song: SongView, span: number, rows: Row[]): void {
  const x = (t: number) => (t / span) * w;
  const h = rows.length * ROW_H;
  g.clearRect(0, 0, w, h);
  rows.forEach((_, i) => {
    g.fillStyle = i % 2 ? "#0d0d0d" : "#111111";
    g.fillRect(0, i * ROW_H, w, ROW_H);
  });
  song.parts.forEach((part, i) => {
    if (i % 2) {
      g.fillStyle = "rgba(255,255,255,0.025)";
      g.fillRect(x(part.start_s), 0, x(part.dur_s), h);
    }
    const bar_s = (part.beats * 60) / part.tempo;
    if (x(bar_s) >= 6) {
      g.fillStyle = "rgba(255,255,255,0.035)";
      for (let b = 1; b < part.bars; b++) g.fillRect(Math.round(x(part.start_s + b * bar_s)), 0, 1, h);
    }
    g.fillStyle = "#3c3c3c";
    g.fillRect(Math.round(x(part.start_s)), 0, 1, h);
  });
  rows.forEach((row, i) => {
    const top = i * ROW_H;
    g.globalAlpha = row.quiet ? 0.3 : 1;
    // Recordings: a tinted block, as the window shows a take.
    for (let k = 0; k + 1 < row.clips.length; k += 2) {
      const x0 = x(row.clips[k]);
      const x1 = Math.max(x0 + 2, x(row.clips[k + 1]));
      g.fillStyle = alpha(row.colour, 0.28);
      g.fillRect(x0, top + 3, x1 - x0, ROW_H - 6);
      g.fillStyle = alpha(row.colour, 0.8);
      g.fillRect(x0, top + 3, x1 - x0, 1);
      g.fillRect(x0, top + 3, 1, ROW_H - 6);
    }
    const n = row.notes;
    if (row.kind === "hits") {
      const lanes = Math.max(1, row.lanes ?? 1);
      const slot = (ROW_H - 4) / lanes;
      for (let k = 0; k + 3 < n.length; k += 4) {
        const len = Math.max(1.5, slot * (0.45 + 0.55 * n[k + 3]));
        g.fillStyle = alpha(row.colour, 0.55 + 0.45 * n[k + 3]);
        g.fillRect(x(n[k]), top + 2 + n[k + 2] * (ROW_H - 4) + (slot - len), 1.5, len);
      }
    } else {
      for (let k = 0; k + 3 < n.length; k += 4) {
        const y = top + 3 + n[k + 2] * (ROW_H - 8);
        g.fillStyle = alpha(row.colour, 0.6 + 0.4 * n[k + 3]);
        g.fillRect(x(n[k]), y, Math.max(1.5, x(n[k + 1]) - 0.5), 2);
      }
    }
    g.globalAlpha = 1;
  });
}
