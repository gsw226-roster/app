#!/usr/bin/env node
// Screenshots of the real UI with made-up data, in a headless browser. No app, no window, no Paseo call.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../../..");
process.chdir(root);

const click = (text) => `[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === ${JSON.stringify(text)}).click()`;
const SCENES = {
  // Tall enough for the whole list; the app itself opens at 960x720.
  home: { height: 1500 },
  narrow: { width: 560, height: 1800 },
  dark: { dark: true, height: 1500 },
  empty: { query: "data=empty" },
  org: { run: click("조직도") },
  crew: { run: click("직원"), height: 1500 },
  accounts: { run: click("계정") },
  settings: { run: click("설정") },
  notch: { query: "view=notch", width: 560, height: 520 },
};

const { values: o, positionals } = parseArgs({
  allowPositionals: true,
  options: { out: { type: "string" }, run: { type: "string" }, query: { type: "string" }, width: { type: "string" }, height: { type: "string" }, dark: { type: "boolean" } },
});
const names = positionals.length ? positionals : Object.keys(SCENES);
const unknown = names.filter((n) => !SCENES[n]);
if (unknown.length) {
  console.error(`unknown scene: ${unknown.join(", ")} (have: ${Object.keys(SCENES).join(", ")})`);
  process.exit(2);
}

// The mock is checked against src/types.ts first, so it cannot drift from the real data shape.
const tsc = spawnSync(process.execPath, ["node_modules/typescript/bin/tsc", "--noEmit", "-p", here], { encoding: "utf8" });
if (tsc.status !== 0) {
  console.error(`mock.ts does not match src/types.ts:\n${tsc.stdout}${tsc.stderr}`);
  process.exit(1);
}

const browser = [
  process.env.CHROME,
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
].find((p) => p && existsSync(p));
if (!browser) {
  console.error("no Chrome found; set CHROME=<path>");
  process.exit(2);
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const out = resolve(o.out ?? mkdtempSync(join(tmpdir(), "roster-shots-")));
mkdirSync(out, { recursive: true });
const profile = mkdtempSync(join(tmpdir(), "roster-chrome-"));

const { createServer } = await import("vite");
const vite = await createServer({
  root,
  logLevel: "error",
  // Own port and cache, so a running `tauri dev` is left alone.
  cacheDir: join(profile, "vite"),
  server: { port: 0, strictPort: false, host: "127.0.0.1", hmr: false, watch: null },
  plugins: [{ name: "mock-tauri", transformIndexHtml: () => [{ tag: "script", attrs: { type: "module", src: "/.claude/skills/verify/mock.ts" }, injectTo: "head-prepend" }] }],
});

let chrome;
let failed = false;
try {
  await vite.listen();
  const base = `http://127.0.0.1:${vite.httpServer.address().port}/`;
  chrome = spawn(browser, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run", "--hide-scrollbars", "--mute-audio", "about:blank"], { stdio: "ignore" });

  const portFile = join(profile, "DevToolsActivePort");
  for (let i = 0; i < 100 && chrome.exitCode === null && chrome.signalCode === null && !(existsSync(portFile) && readFileSync(portFile, "utf8").includes("\n")); i++) await sleep(100);
  if (!existsSync(portFile)) throw new Error(`the browser did not start: ${browser}`);
  const [port, path] = readFileSync(portFile, "utf8").trim().split("\n");
  const ws = new WebSocket(`ws://127.0.0.1:${port}${path}`);
  await new Promise((ok, no) => ((ws.onopen = ok), (ws.onerror = no)));

  let seq = 0;
  const pending = new Map();
  let onEvent = () => {};
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    if (!m.id) return onEvent(m);
    const { ok, no } = pending.get(m.id);
    pending.delete(m.id);
    if (m.error) no(new Error(m.error.message));
    else ok(m.result);
  };
  const send = (method, params = {}, sessionId) => new Promise((ok, no) => (pending.set(++seq, { ok, no }), ws.send(JSON.stringify({ id: seq, method, params, sessionId }))));

  for (const name of names) {
    const scene = { ...SCENES[name], ...Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined)) };
    const width = Number(scene.width ?? 960);
    const height = Number(scene.height ?? 720);
    const { browserContextId } = await send("Target.createBrowserContext");
    const { targetId } = await send("Target.createTarget", { url: "about:blank", browserContextId });
    const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
    const page = (method, params) => send(method, params, sessionId);
    const lines = [];
    const fail = (text) => (lines.push(`  ERROR ${text}`), (failed = true));
    onEvent = (m) => {
      if (m.sessionId !== sessionId) return;
      if (m.method === "Runtime.exceptionThrown") fail(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
      if (m.method !== "Runtime.consoleAPICalled") return;
      const text = m.params.args.map((a) => a.value ?? a.description ?? "").join(" ");
      if (m.params.type === "error") fail(text);
      else if (text.startsWith("[call]")) lines.push(`  ${text}`);
    };
    const evaluate = async (expression) => {
      const r = await page("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
      return r.result.value;
    };
    await page("Runtime.enable");
    await page("Page.enable");
    await page("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 2, mobile: false });
    await page("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: scene.dark ? "dark" : "light" }] });
    await page("Page.navigate", { url: `${base}${scene.query ? `?${scene.query}` : ""}` });

    const ready = scene.query?.includes("view=notch") ? ".notch" : ".host";
    let up = false;
    for (let i = 0; i < 100 && !up; i++) {
      await sleep(100);
      up = await evaluate(`!!document.querySelector(${JSON.stringify(ready)})`).catch(() => false);
    }
    if (!up) fail(`${ready} never appeared`);
    else if (scene.run) await evaluate(`(async () => { ${scene.run} })()`).catch((e) => fail(`--run: ${e.message}`));
    await sleep(700); // entrance motion
    const over = await evaluate("document.documentElement.scrollWidth - innerWidth");
    if (over > 0) fail(`content is ${over}px wider than the ${width}px window`);

    const file = join(out, `${name}.png`);
    const { data } = await page("Page.captureScreenshot", { format: "png" });
    writeFileSync(file, Buffer.from(data, "base64"));
    console.log([`${name} ${width}x${height} ${file}`, ...lines].join("\n"));
    await send("Target.disposeBrowserContext", { browserContextId });
  }
  await send("Browser.close").catch(() => {});
} finally {
  if (chrome && chrome.exitCode === null) {
    const gone = new Promise((r) => chrome.once("exit", r));
    chrome.kill();
    await Promise.race([gone, sleep(3000)]);
  }
  await vite.close();
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
process.exit(failed ? 1 : 0);
