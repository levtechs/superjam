import { createEffect, createMemo, createSignal, For, onCleanup, Show } from "solid-js";
import type { IpcClient } from "@opencode/plugin/gui";
import type { Bridge } from "./contract";
import { icon } from "./logo";
import { barAt, colour, errorText, feedText, percent, secondsAt } from "./model";
import type { Draft, JamState, Scope, Settings } from "./model";
import { styles } from "./styles";
import { TimelineView } from "./timeline";

type Client = Pick<IpcClient<typeof Bridge.spec>, "watch" | "release" | "status" | "settings" | "configure" | "decide" | "strength" | "listen" | "heard" | "image" | "on">;

const Play = () => <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M3 1.5v9l7.5-4.5Z" fill="currentColor" /></svg>;
const Pause = () => <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 1.5h2.5v9H2.5ZM7 1.5h2.5v9H7Z" fill="currentColor" /></svg>;
const Gear = () => <svg viewBox="0 0 16 16" aria-hidden="true"><path fill="currentColor" d="M8 5.2A2.8 2.8 0 1 0 8 10.8 2.8 2.8 0 0 0 8 5.2Zm6.3 3.7.1-.9-.1-.9 1.5-1.2-1.5-2.6-1.8.7a5.7 5.7 0 0 0-1.6-.9L10.6 1H7.6l-.3 2.1c-.6.2-1.1.5-1.6.9l-1.8-.7-1.5 2.6L3.9 7l-.1 1 .1.9-1.5 1.2 1.5 2.6 1.8-.7c.5.4 1 .7 1.6.9l.3 2.1h3l.3-2.1c.6-.2 1.1-.5 1.6-.9l1.8.7 1.5-2.6Z" /></svg>;

const clock = (seconds: number) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;
const ago = (t: number, now: number) => {
  const s = Math.max(0, Math.round((now - t) / 1000));
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 86_400) return `${Math.round(s / 3600)} h ago`;
  return new Date(t).toLocaleDateString();
};
/** The tools' picture captions mention loudness matching; a musician needs only what and where. */
const plainCaption = (text: string) => text.replace(/,? at matched loudness/i, "").replace(/^./, (c) => c.toUpperCase());

export function JamUI(props: {
  bridge: Client;
  scope: () => Scope;
  local: () => boolean;
  insert: (text: string) => void;
  /** Tests and screenshots keep the audio element muted. */
  muted?: boolean;
}) {
  const [state, setState] = createSignal<JamState>();
  const [error, setError] = createSignal("");
  const [notice, setNotice] = createSignal("");
  const [working, setWorking] = createSignal("");
  const [loading, setLoading] = createSignal(false);
  const [playing, setPlaying] = createSignal(false);
  const [position, setPosition] = createSignal<number>();
  const [which, setWhich] = createSignal<"after" | "before">("after");
  const [strengths, setStrengths] = createSignal<Record<string, number>>({});
  const [picture, setPicture] = createSignal("");
  const [lightbox, setLightbox] = createSignal(false);
  const [showSettings, setShowSettings] = createSignal(false);
  const [form, setForm] = createSignal<Settings>({ sj: "", session: "" });
  const [now, setNow] = createSignal(Date.now());
  const audio = new Audio();
  audio.preload = "auto";
  audio.muted = !!props.muted;
  if (props.muted) audio.volume = 0;
  /** What the loaded audio is: the state version it was made from, and before/after. */
  let loaded = "";
  let reload: (() => Promise<void>) | undefined;

  const session = createMemo(() => props.scope());
  const current = (key: string) => session().key === key;
  const timeline = () => state()?.timeline ?? null;
  const drafts = () => state()?.drafts ?? [];
  const newestDraft = () => state()?.newestIsDraft ? drafts().at(-1) : undefined;
  const feed = createMemo(() => [...(state()?.feed ?? [])].reverse().slice(0, 14));
  const audioKey = () => `${state()?.rev}:${state()?.songRev}:${which()}`;

  createEffect(() => {
    const scope = session();
    const local = props.local();
    const controller = new AbortController();
    let polling = false;
    let first = true;
    setState(undefined); setError(""); setNotice(""); setWorking(""); setPicture("");
    const poll = async () => {
      if (polling || controller.signal.aborted || !local) return;
      polling = true;
      try {
        const json = first
          ? await props.bridge.watch(scope, { signal: controller.signal })
          : await props.bridge.status(scope, { signal: controller.signal });
        if (controller.signal.aborted || !current(scope.key)) return;
        const next = JSON.parse(json) as JamState;
        if (first) setForm(JSON.parse(await props.bridge.settings(scope, { signal: controller.signal })) as Settings);
        first = false;
        if (next.version !== state()?.version) setState(next);
      } catch (cause) {
        if (!controller.signal.aborted && current(scope.key)) setError(errorText(cause));
      } finally { polling = false; }
    };
    reload = poll;
    const unsubscribe = props.bridge.on("updated", (event) => { if (event.key === scope.key) void poll(); });
    void poll();
    const timer = setInterval(() => void poll(), 1_000);
    const tick = setInterval(() => setNow(Date.now()), 15_000);
    onCleanup(() => {
      controller.abort();
      clearInterval(timer); clearInterval(tick);
      unsubscribe();
      audio.pause();
      void props.bridge.release(scope).catch(() => {});
      if (reload === poll) reload = undefined;
    });
  });

  // The newest picture a tool made, fetched once per path.
  createEffect(() => {
    const path = state()?.picture?.path;
    const scope = session();
    if (!path) { setPicture(""); return; }
    let alive = true;
    void props.bridge.image({ scope, path }).then((data) => { if (alive) setPicture(data); }).catch(() => { if (alive) setPicture(""); });
    onCleanup(() => { alive = false; });
  });

  // Back to "after" when the draft it compared against is gone.
  createEffect(() => { if (!newestDraft() && which() === "before") setWhich("after"); });

  createEffect(() => {
    if (!notice()) return;
    const timer = setTimeout(() => setNotice(""), 6_000);
    onCleanup(() => clearTimeout(timer));
  });

  // Playhead follows the audio.
  let frame = 0;
  const follow = () => {
    const t = timeline();
    if (t && audio.duration) setPosition(barAt(t, audio.currentTime % t.seconds));
    if (!audio.paused) frame = requestAnimationFrame(follow);
  };
  audio.addEventListener("play", () => { setPlaying(true); cancelAnimationFrame(frame); frame = requestAnimationFrame(follow); });
  audio.addEventListener("pause", () => { setPlaying(false); follow(); });
  audio.addEventListener("ended", () => { setPlaying(false); setPosition(0); });
  onCleanup(() => { cancelAnimationFrame(frame); audio.pause(); audio.removeAttribute("src"); });

  const act = async (label: string, action: () => Promise<void>) => {
    if (working()) return;
    const key = session().key;
    setWorking(label); setError(""); setNotice("");
    try { await action(); }
    catch (cause) { if (current(key)) setError(errorText(cause)); }
    finally { if (current(key)) { setWorking(""); await reload?.(); } }
  };

  /** Make sure the audio element holds what the timeline shows (or the before version), then play. */
  const play = async (from?: number) => {
    const t = timeline();
    if (!t) return;
    if (!audio.paused && from === undefined) { audio.pause(); return; }
    const key = audioKey();
    const scope = session();
    if (loaded !== key) {
      setLoading(true); setError("");
      try {
        const before = which() === "before" ? newestDraft()?.block ?? "" : "";
        const result = JSON.parse(await props.bridge.listen({ scope, before })) as { audio: string; seconds: number };
        if (!current(scope.key)) return;
        const at = audio.currentTime;
        audio.src = result.audio;
        audio.loop = t.kind === "loop";
        loaded = key;
        await new Promise<void>((done) => {
          if (audio.readyState >= 1) return done();
          audio.addEventListener("loadedmetadata", () => done(), { once: true });
          audio.addEventListener("error", () => done(), { once: true });
        });
        if (from === undefined) audio.currentTime = Math.min(at, Math.max(0, (audio.duration || 0) - 0.05));
      } catch (cause) {
        setError(`Could not get the sound: ${errorText(cause)}`);
        return;
      } finally { setLoading(false); }
    }
    if (from !== undefined) audio.currentTime = Math.max(0, secondsAt(t, from));
    try {
      await audio.play();
      await props.bridge.heard(scope);
      void reload?.();
    } catch (cause) {
      setError(`Could not play: ${errorText(cause)}`);
    }
  };
  const seek = (bar: number) => {
    setPosition(bar);
    void play(bar);
  };
  const choose = (next: "after" | "before") => {
    if (which() === next) return;
    setWhich(next);
    if (!audio.paused) void play(position());
  };

  const strength = (draft: Draft) => strengths()[draft.block] ?? draft.slider;
  const commitStrength = (draft: Draft, value: number) => act("strength", async () => {
    await props.bridge.strength({ scope: session(), block: draft.block, value });
    setStrengths((all) => { const next = { ...all }; delete next[draft.block]; return next; });
    if (!audio.paused) void play(position());
  });
  const decide = (draft: Draft, action: "accept" | "reject") => act(`${action}:${draft.block}`, async () => {
    await props.bridge.decide({ scope: session(), action, block: draft.block });
    setNotice(action === "accept" ? `Kept ${draft.name}.` : `Discarded ${draft.name}.`);
    if (!audio.paused) void play(position());
  });
  const saveSettings = () => act("settings", async () => {
    const result = JSON.parse(await props.bridge.configure({ scope: session(), settings: form() })) as JamState;
    setState(result);
    loaded = "";
    setShowSettings(false);
  });

  const askChange = (draft: Draft) => props.insert(`Change ${draft.name} on ${draft.where}: `);

  return <section class="sj" aria-label="SuperJam">
    <style>{styles}</style>
    <header class="sj-bar">
      <img src={icon} alt="" />
      <span class="name">SuperJam</span>
      <span class="title grow">{timeline()?.title ?? ""}</span>
      <Show when={timeline()}>
        <Show when={newestDraft()}>
          <span class="sj-compare" title={`Compare the music without and with ${newestDraft()!.name}`}>{newestDraft()!.name}:</span>
          <span class="sj-seg" role="group" aria-label="Compare">
            <button aria-pressed={which() === "before"} onClick={() => choose("before")} title={`Hear it without ${newestDraft()!.name}`}>Before</button>
            <button aria-pressed={which() === "after"} onClick={() => choose("after")} title={`Hear it with ${newestDraft()!.name}`}>After</button>
          </span>
        </Show>
        <span class="sj-time">{clock(position() !== undefined ? secondsAt(timeline()!, position()!) : 0)} / {clock(timeline()!.seconds)}</span>
        <button class="primary play" onClick={() => void play()} disabled={loading()} data-testid="play">
          {loading() ? <span class="sj-busy" /> : playing() ? <Pause /> : <Play />}
          {loading() ? "Getting" : playing() ? "Pause" : "Play"}
        </button>
      </Show>
      <button class="frameless" onClick={() => setShowSettings(!showSettings())} title="Where SuperJam is" aria-label="Settings" aria-pressed={showSettings()}><Gear /></button>
    </header>

    <Show when={showSettings()}>
      <div class="sj-settings">
        <label>Project: a folder ending in .sj (blank: the one open in SuperJam)
          <input type="text" value={form().session} placeholder={state()?.session || ""} onInput={(e) => setForm({ ...form(), session: e.currentTarget.value })} data-testid="project" />
        </label>
        <label>The sj program (leave blank: SuperJam finds it)
          <input type="text" value={form().sj} placeholder={state()?.sj || "/path/to/sj"} onInput={(e) => setForm({ ...form(), sj: e.currentTarget.value })} />
        </label>
        <div class="row"><button onClick={() => setShowSettings(false)}>Cancel</button><button class="primary" onClick={() => void saveSettings()}>Save</button></div>
      </div>
    </Show>

    <div class="sj-scroll">
      <Show when={!props.local()}>
        <div class="sj-empty"><img src={icon} alt="" /><div class="title">SuperJam runs on this computer</div>
          <div>This chat is on another machine, so the panel cannot reach your music. Open a chat on this computer's own opencode.</div></div>
      </Show>
      <Show when={props.local() && !state()}>
        <div class="sj-empty"><span class="sj-busy" /><div>Opening SuperJam…</div></div>
      </Show>
      <Show when={props.local() && state()?.problem}>
        <div class="sj-empty" data-testid="problem"><img src={icon} alt="" /><div class="title">{state()!.problem}</div>
          <div>{state()!.fix}</div>
          <button onClick={() => setShowSettings(true)}>Open settings</button></div>
      </Show>

      <Show when={props.local() && timeline()}>
        <div class="sj-timeline">
          <TimelineView timeline={timeline()!} playhead={position()} playing={playing()} seek={seek} />
          <div class="sj-legend">
            <Show when={(state()?.unheard ?? 0) > 0}>
              <span data-testid="unheard"><span class="mark" />Changed since you last listened: press Play to hear it</span>
            </Show>
            <Show when={drafts().length}><span><span class="swatch draft" /> amber: a sound waiting for you to keep or discard</span></Show>
          </div>
          <Show when={state()?.hint}>
            <div class="sj-hint" data-testid="hint"><span class="grow">{state()!.hint}</span>
              <button onClick={() => props.insert("Write a song from this loop: verse, chorus, verse, chorus.")}>Ask the agent</button></div>
          </Show>
        </div>

        <div class="sj-cols">
          <div class="sj-box" data-testid="decide">
            <h3>Your turn{drafts().length ? <span class="count">{drafts().length}</span> : ""}</h3>
            <Show when={!drafts().length}>
              <div class="sj-none">Nothing to decide. When the agent makes or changes a sound, it waits here for you to keep or discard it.</div>
            </Show>
            <For each={drafts()}>{(draft) => <div class="sj-draft" data-block={draft.block}>
              <div class="head">
                <i class="who" style={{ background: colour(draft.target) }} />
                <span class="nm grow">{draft.name}</span>
                <span class="tag">{draft.version > 1 ? "changed" : "new"}</span>
              </div>
              <p>{draft.words}</p>
              <div class="sj-strength">
                <span class="lab">Strength</span>
                <input type="range" min={draft.bipolar ? -100 : 0} max={100} step={1} value={Math.round(strength(draft) * 100)}
                  aria-label={`${draft.name} strength`} disabled={!!working()}
                  onInput={(e) => setStrengths({ ...strengths(), [draft.block]: Number(e.currentTarget.value) / 100 })}
                  onChange={(e) => void commitStrength(draft, Number(e.currentTarget.value) / 100)} />
                <span class="val">{percent(strength(draft))}</span>
                <span class="v"><span>{draft.bipolar ? draft.less : "off"}</span><span>{draft.more}</span></span>
              </div>
              <div class="acts">
                <button class="primary" onClick={() => void decide(draft, "accept")} disabled={!!working()}>
                  {working() === `accept:${draft.block}` ? <span class="sj-busy" /> : null}Keep</button>
                <button onClick={() => void decide(draft, "reject")} disabled={!!working()}>
                  {working() === `reject:${draft.block}` ? <span class="sj-busy" /> : null}Discard</button>
                <span class="grow" />
                <button class="link" onClick={() => askChange(draft)} title="Write to the agent about this sound">Ask for a change</button>
              </div>
            </div>}</For>
          </div>

          <div class="sj-box" data-testid="activity">
            <h3>What the agent is doing</h3>
            <Show when={!feed().length}><div class="sj-none">Nothing yet. What the agent does to your music shows up here.</div></Show>
            <ul class="sj-feed">
              <For each={feed()}>{(item, i) => <li class={`${item.who === "human" ? "you" : ""}${item.failed ? " bad" : ""}${i() === 0 ? " first" : ""}`}>
                <span class="t" title={new Date(item.t).toLocaleString()}>{ago(item.t, now())}</span>
                <span class="x">{feedText(item)}</span>
              </li>}</For>
            </ul>
            <Show when={picture() && state()?.picture}>
              <div class="sj-pic" data-testid="picture">
                <img src={picture()} alt={state()!.picture!.caption} onClick={() => setLightbox(true)} />
                <div class="cap">{plainCaption(state()!.picture!.caption)}</div>
              </div>
            </Show>
          </div>
        </div>
      </Show>
    </div>

    <Show when={lightbox() && picture()}>
      <div class="sj-lightbox" onClick={() => setLightbox(false)}><img src={picture()} alt="" />
        <div class="weak">{plainCaption(state()?.picture?.caption ?? "")} · click to close</div></div>
    </Show>
    <Show when={error()}><div class="sj-toast err" role="alert"><span class="grow">{error()}</span><button class="frameless" onClick={() => setError("")}>Close</button></div></Show>
    <Show when={!error() && notice()}><div class="sj-toast" role="status">{notice()}</div></Show>
  </section>;
}
