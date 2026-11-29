import { For, Show } from "solid-js";
import type { Hit, Lane, Timeline } from "./model";

const pct = (value: number, total: number) => `${(value / Math.max(total, 1e-9)) * 100}%`;
const SECTION_COLOURS = ["#7a4a2c", "#2f5a63", "#55406e", "#5b5a2c", "#2c5a40", "#6a3346"];

/** Small marks inside a lane's span: drum hits as ticks, notes as a tiny piano roll. */
function Marks(props: { lane: Lane; start: number; bars: number }) {
  const hits = () => props.lane.hits.filter((h) => h.at >= props.start && h.at < props.start + props.bars);
  const range = () => {
    const keys = hits().map((h) => h.key);
    const low = Math.min(...keys), high = Math.max(...keys);
    return { low, span: Math.max(12, high - low + 1) };
  };
  const y = (hit: Hit) => props.lane.kind === "drums"
    ? (hit.key <= 36 ? 80 : hit.key === 38 || hit.key === 40 ? 45 : hit.key >= 49 ? 8 : 20)
    : 90 - ((hit.key - range().low) / range().span) * 80;
  return <Show when={hits().length}>
    <svg viewBox="0 0 1000 100" preserveAspectRatio="none" aria-hidden="true">
      <For each={hits()}>{(hit) => props.lane.kind === "drums"
        ? <rect x={((hit.at - props.start) / props.bars) * 1000} y={y(hit)} width="3" height="14" fill="#ffffffb0" opacity={0.4 + hit.vel / 210} />
        : <rect x={((hit.at - props.start) / props.bars) * 1000} y={y(hit) - 4} width={Math.max(3, (hit.len / props.bars) * 1000 - 1)} height="7" rx="1" fill="#ffffffc0" opacity={0.45 + hit.vel / 230} />}
      </For>
    </svg>
  </Show>;
}

export function TimelineView(props: {
  timeline: Timeline;
  /** Playhead in bars, or undefined when nothing has been played yet. */
  playhead: number | undefined;
  playing: boolean;
  seek: (bar: number) => void;
}) {
  const t = () => props.timeline;
  const barNumbers = () => {
    const total = t().bars;
    const step = total <= 8 ? 1 : total <= 32 ? 4 : 8;
    return Array.from({ length: Math.floor((total - 1) / step) + 1 }, (_, i) => i * step);
  };
  /** Chords that fit: on a long song only those with room to be read; the rest are in each section's tooltip. */
  const shownChords = () => {
    const gap = t().bars * 0.04;
    let last = -Infinity;
    return t().chords.filter((chord) => {
      if (chord.at - last < gap) return false;
      last = chord.at;
      return true;
    });
  };
  const click = (event: MouseEvent) => {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    props.seek(Math.max(0, Math.min(1, (event.clientX - box.left) / box.width)) * t().bars);
  };
  return <div class="sj-tl-grid" data-testid="timeline">
    <div class="sj-tl-head">{t().kind === "song" ? "Sections" : ""}</div>
    <div class="sj-sections"><div class="sj-track">
      <For each={t().sections}>{(section, i) => <div class={`sj-section${section.changed ? " changed" : ""}`}
        style={{ left: pct(section.start, t().bars), width: pct(section.bars, t().bars), background: SECTION_COLOURS[i() % SECTION_COLOURS.length] }}
        title={`${section.label}: ${section.bars} bars, ${Math.round(section.tempo)} beats a minute, ${section.meter[0]}/${section.meter[1]}`}>
        {section.label}<span class="meta">{Math.round(section.tempo)} bpm{section.meter[0] !== 4 || section.meter[1] !== 4 ? ` · ${section.meter[0]}/${section.meter[1]}` : ""}</span>
      </div>}</For>
    </div></div>

    <div class="sj-tl-head">Bar</div>
    <div class="sj-bars"><div class="sj-track">
      <For each={barNumbers()}>{(bar) => <span class="sj-barno" style={{ left: pct(bar, t().bars) }}>{bar + 1}</span>}</For>
    </div></div>

    <Show when={t().chords.length}>
      <div class="sj-tl-head">Chords</div>
      <div class="sj-chords"><div class="sj-track">
        <For each={shownChords()}>{(chord) => <span class="sj-chord" style={{ left: pct(chord.at, t().bars) }}>{chord.name}</span>}</For>
      </div></div>
    </Show>

    <For each={t().lanes}>{(lane) => <>
      <div class="sj-lane-name">
        <span class="n"><i style={{ background: lane.colour }} />{lane.title}</span>
        <Show when={lane.sounds.length}>
          <span class="sj-chips"><For each={lane.sounds}>{(sound) =>
            <span class={`sj-chip${sound.draft ? " draft" : ""}`} title={`${sound.name}${sound.draft ? " (waiting for you to keep or discard)" : ""}`}>{sound.name}</span>}</For></span>
        </Show>
      </div>
      <div class="sj-lane" data-lane={lane.id}><div class="sj-track">
        <For each={lane.spans}>{(span) => <div class="sj-span" style={{ left: pct(span.start, t().bars), width: pct(span.bars, t().bars), background: `${lane.colour}40` }} title={span.text}>
          <Marks lane={lane} start={span.start} bars={span.bars} />
          <span class="words">{span.text}</span>
        </div>}</For>
        <Show when={!lane.spans.length}>
          <div class="sj-span" style={{ left: "0", width: "100%", background: `${lane.colour}22` }}>
            <span class="words">{lane.id === "master" ? "sounds on the whole mix" : "a sound on this instrument"}</span>
          </div>
        </Show>
        <For each={lane.changed}>{(span) => <div class="sj-changed" style={{ left: pct(span.start, t().bars), width: pct(span.bars, t().bars) }} />}</For>
      </div></div>
    </>}</For>

    {/* Playhead and click-to-seek over every row of the right column. */}
    <div class="sj-tl-over">
      <div class="sj-seek" style={{ "pointer-events": "auto" }} onClick={click} title="Click to play from here" />
      <Show when={props.playhead !== undefined}>
        <div class={`sj-playhead${props.playing ? "" : " idle"}`} style={{ left: pct(props.playhead!, t().bars) }} data-testid="playhead" />
      </Show>
    </div>
  </div>;
}
