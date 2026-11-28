import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { NotchView } from "./Notch";
import type { NotchLayout } from "./Notch";
import type { Session, Snapshot } from "./types";

const NOW = 1_800_000_000_000;

const s = (i: number, over: Partial<Session> = {}): Session => ({
  key: `k${i}`,
  source: "paseo",
  agentId: `a${i}`,
  sessionId: null,
  name: `이름-${i}`,
  cwd: `/fake/p${i}`,
  account: "work",
  provider: null,
  status: "working",
  statusRaw: "",
  task: null,
  model: null,
  updatedAt: NOW - i * 1000,
  archived: false,
  pendingPermissions: 0,
  subagents: [],
  crew: null,
  parent: null,
  ...over,
});

const snap = (n: number): Snapshot => ({
  hosts: [{ id: "mac", label: "Mac", connected: true, error: null, local: true, sessions: Array.from({ length: n }, (_, i) => s(i)) }],
  accounts: [],
  takenAt: NOW,
  synced: [],
  crew: [],
});

const layout = (expanded: boolean): NotchLayout => ({
  expanded,
  windowWidth: 400,
  windowHeight: expanded ? 300 : 38,
  barHeight: 38,
  notchX: 98,
  notchWidth: 209,
  stripX: 0,
  stripWidth: 400,
  slotWidth: 26,
  sidePad: 10,
  left: 3,
  right: 3,
  panelX: 20,
  panelWidth: 360,
  panelHeight: expanded ? 262 : 0,
});

const render = (n: number, expanded: boolean) =>
  renderToStaticMarkup(<NotchView layout={layout(expanded)} snap={snap(n)} now={NOW} picks={{}} panelRef={() => {}} />);
const count = (html: string, cls: string) => html.split(`class="${cls}"`).length - 1;

describe("NotchView", () => {
  it("draws five avatars and +N on the strip past six", () => {
    const html = render(9, false);
    expect(count(html, "notch-slot")).toBe(5);
    expect(html).toContain(">+4<");
  });

  it("keeps the panel hidden while collapsed", () => {
    expect(render(9, false)).toMatch(/class="notch-panel"[^>]*hidden/);
    expect(render(9, true)).not.toMatch(/class="notch-panel"[^>]*hidden/);
  });

  it("lists eight rows and an 외 N개 line", () => {
    const html = render(11, true);
    expect(count(html, "notch-row")).toBe(8);
    expect(html).toContain("외 3개");
  });
});
