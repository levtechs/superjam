// A tiny headless-Chrome driver over the DevTools protocol, with no extra packages: used by the panel test and
// by dev/shoot.ts for the screenshots in docs/. Chrome always runs with --mute-audio, and the page's own audio
// is muted too, so nothing is ever heard.

import { spawn, type ChildProcess } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

const CANDIDATES = [
  process.env.CHROME_PATH ?? "",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
];

export const findChrome = () => CANDIDATES.find((path) => path && existsSync(path)) ?? "";

export class Browser {
  private id = 0;
  private waiting = new Map<number, { resolve: (v: any) => void; reject: (e: Error) => void }>();
  private constructor(private readonly chrome: ChildProcess, private readonly ws: WebSocket, private readonly profile: string) {
    ws.addEventListener("message", (event) => {
      const message = JSON.parse(String(event.data));
      const wait = this.waiting.get(message.id);
      if (!wait) return;
      this.waiting.delete(message.id);
      if (message.error) wait.reject(new Error(message.error.message));
      else wait.resolve(message.result);
    });
  }

  static async open(url: string, width = 760, height = 1000): Promise<Browser> {
    const chrome = findChrome();
    if (!chrome) throw new Error("Chrome was not found (set CHROME_PATH)");
    const profile = await mkdtemp(join(tmpdir(), "superjam-chrome-"));
    const child = spawn(chrome, [
      "--headless=new", "--mute-audio", "--autoplay-policy=no-user-gesture-required",
      "--disable-gpu", "--no-first-run", "--no-default-browser-check", "--hide-scrollbars",
      "--remote-debugging-port=0", `--user-data-dir=${profile}`, `--window-size=${width},${height}`, "about:blank",
    ], { stdio: "ignore" });
    let port = "";
    for (let i = 0; i < 100 && !port; i++) {
      await sleep(100);
      try { port = (await readFile(join(profile, "DevToolsActivePort"), "utf8")).split("\n")[0]; } catch { /* not yet */ }
    }
    if (!port) { child.kill(); throw new Error("Chrome did not start"); }
    const pages = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json() as { type: string; webSocketDebuggerUrl: string }[];
    const ws = new WebSocket(pages.find((p) => p.type === "page")!.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => { ws.addEventListener("open", resolve); ws.addEventListener("error", reject); });
    const browser = new Browser(child, ws, profile);
    await browser.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 2, mobile: false });
    await browser.send("Page.enable");
    // Every sound the page makes is muted before it starts, on top of Chrome's own --mute-audio.
    await browser.send("Page.addScriptToEvaluateOnNewDocument", {
      source: `{ const play = HTMLMediaElement.prototype.play; HTMLMediaElement.prototype.play = function () { this.muted = true; this.volume = 0; return play.call(this); }; }`,
    });
    await browser.send("Page.navigate", { url });
    return browser;
  }

  send(method: string, params: Record<string, unknown> = {}): Promise<any> {
    const id = ++this.id;
    this.ws.send(JSON.stringify({ id, method, params }));
    return new Promise((resolve, reject) => this.waiting.set(id, { resolve, reject }));
  }

  /** Runs `code` (an expression or an async function body's value) in the page and returns its JSON value. */
  async eval<T = unknown>(code: string): Promise<T> {
    const result = await this.send("Runtime.evaluate", { expression: code, awaitPromise: true, returnByValue: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
    return result.result.value as T;
  }

  /** Waits until `code` is truthy in the page. */
  async until(code: string, what: string, timeout = 20_000): Promise<void> {
    const end = Date.now() + timeout;
    while (Date.now() < end) {
      try { if (await this.eval(`!!(${code})`)) return; } catch { /* page still loading */ }
      await sleep(150);
    }
    throw new Error(`Timed out waiting for ${what}`);
  }

  /** Clicks the first button whose text is `label` (inside `scope` when given). */
  click(label: string, scope = "document"): Promise<boolean> {
    return this.eval(`(() => { const b = [...${scope}.querySelectorAll("button")].find((b) => b.textContent.trim() === ${JSON.stringify(label)}); if (b) b.click(); return !!b; })()`);
  }

  async screenshot(fullPage = true): Promise<Buffer> {
    let clip: Record<string, number> | undefined;
    if (fullPage) {
      const { contentSize } = await this.send("Page.getLayoutMetrics");
      clip = { x: 0, y: 0, width: contentSize.width, height: contentSize.height, scale: 1 };
    }
    const shot = await this.send("Page.captureScreenshot", { format: "png", captureBeyondViewport: fullPage, ...(clip ? { clip } : {}) });
    return Buffer.from(shot.data, "base64");
  }

  async close() {
    try { this.ws.close(); } catch { /* gone */ }
    const gone = new Promise((done) => this.chrome.once("exit", done));
    this.chrome.kill();
    await Promise.race([gone, sleep(3000)]);
    // Chrome's helpers can still be writing the profile for a moment after it quits.
    await rm(this.profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }).catch(() => {});
  }
}

export const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
