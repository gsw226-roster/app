// Stands in for the Rust side so the UI runs in a plain browser. Every value here is made up:
// never paste real `dump` output, it contains conversation text.
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type { AccountInfo, AppConfig, AutostartStatus, CrewMember, CrewPlan, Session, Snapshot, Subagent, SwapStatus } from "../../../src/types";
import type { NotchLayout } from "../../../src/Notch";

const NOW = Date.now();
const MIN = 60_000;
const DAY = 24 * 60 * MIN;
const params = new URLSearchParams(location.search);

const session = (key: string, o: Partial<Session>): Session => ({
  key, source: "paseo", agentId: key, sessionId: `${key}-0000`, name: key, cwd: "/Users/me/dev/alpha", account: "work", provider: "claude",
  status: "done", statusRaw: "closed", task: null, model: "claude-opus-5-6", updatedAt: NOW - 5 * MIN, archived: false, pendingPermissions: 0,
  subagents: [], crew: null, parent: null, ...o,
});
const sub = (id: string, o: Partial<Subagent>): Subagent => ({ id, kind: "Explore", description: null, model: "claude-haiku-5-5", status: "done", updatedAt: NOW - MIN, crew: null, ...o });

const field = (md: string, key: string) => new RegExp(`^${key}: *"?(.*?)"?$`, "m").exec(md)?.[1] ?? "";
const crewFiles = import.meta.glob<string>("/crew/*.md", { query: "?raw", import: "default", eager: true });
const crew: CrewMember[] = Object.entries(crewFiles).map(([path, md], i) => {
  const id = path.split("/").pop()!.replace(".md", "");
  return {
    id, displayName: field(md, "displayName") || id, role: field(md, "role"), avatar: field(md, "avatar"), description: field(md, "description"),
    model: field(md, "model") || null, skills: [], tools: [], installed: (["installed", "installed", "different", "missing"] as const)[i % 4],
  };
});

const usage = (five: number, seven: number) => ({
  fiveHour: { usedPercentage: five, resetsAt: NOW + 90 * MIN }, sevenDay: { usedPercentage: seven, resetsAt: NOW + 3 * DAY }, updatedAt: NOW - 2 * MIN, source: "statusline",
});

const full: Snapshot = {
  takenAt: NOW,
  accounts: [
    { label: "main", configDir: "/Users/me/.claude", usage: usage(34, 61) },
    { label: "work", configDir: "/Users/me/.claude-work", usage: usage(86, 12) },
    { label: "spare", configDir: "/Users/me/.claude-spare", usage: null },
  ],
  hosts: [
    {
      id: "mac", label: "Mac", connected: true, error: null, local: true,
      sessions: [
        session("lead-a", { name: "결제 화면 개편", crew: "lead", status: "working", statusRaw: "running", task: "직원 결과 합치는 중" }),
        session("build-a", { name: "결제 폼", crew: "builder", parent: "lead-a", status: "waiting", statusRaw: "running", pendingPermissions: 2, subagents: [sub("s1", { status: "working", description: "호출하는 곳 찾기", crew: "explorer" }), sub("s2", { description: "문서 확인" })] }),
        session("test-a", { name: "경계값 테스트", crew: "tester", parent: "lead-a", status: "error", statusRaw: "error" }),
        session("rev-a", { name: "변경 검토", crew: "reviewer", parent: "lead-a", updatedAt: NOW - 40 * MIN }),
        session("long", { cwd: "/Users/me/dev/beta", name: "이름이 아주 길어서 한 줄에 다 들어가지 않는 세션이 있을 때 말줄임이 제대로 되는지 보기 위한 제목", task: "작업 설명도 길게 적어서 좁은 창에서 다른 칸을 밀어내지 않는지 함께 본다", status: "working", statusRaw: "running" }),
        session("term", { source: "local", agentId: null, name: null, cwd: "/Users/me/dev/gamma", account: "main", status: "idle", statusRaw: "idle", updatedAt: NOW - 3 * 60 * MIN }),
        session("old", { cwd: "/Users/me/dev/alpha", name: "지난주 작업", archived: true, updatedAt: NOW - 8 * DAY }),
      ],
    },
    {
      id: "win", label: "Windows", connected: true, error: null, local: false,
      sessions: [session("win-a", { cwd: "C:\\Users\\me\\dev\\delta", name: "Windows 빌드", account: "main", status: "unknown", statusRaw: "paused", model: null, updatedAt: null })],
    },
    { id: "off", label: "꺼진 컴퓨터", connected: false, error: "연결할 수 없습니다", local: false, sessions: [] },
  ],
  synced: [{ hostId: "win", writtenAt: NOW - 12 * MIN, accounts: [{ label: "main", configDir: "C:\\Users\\me\\.claude", usage: usage(50, 40) }] }],
  crew,
};
const empty: Snapshot = { takenAt: NOW, accounts: [], hosts: [{ id: "mac", label: "Mac", connected: true, error: null, local: true, sessions: [] }], synced: [], crew };

const config: AppConfig = {
  paseoBin: "paseo", hosts: [{ id: "mac", label: "Mac", host: null, hostFile: null, local: true }],
  notify: { waiting: true, done: false, error: true, limit: true, limitPercent: 80 }, sync: { enabled: true, repo: "/Users/me/dev/roster-sync" }, notch: true,
};
const swap: SwapStatus = { settingsPath: "/Users/me/.claude/settings.json", currentCommand: "my-statusline", rosterCommand: "roster statusline", swapped: false, state: null };
const autostart: AutostartStatus = { supported: true, enabled: false, location: "/Users/me/Library/LaunchAgents/roster.plist", command: "roster --hidden", stale: false };
const accounts: AccountInfo[] = [
  { label: "main", configDir: "/Users/me/.claude", email: "main@example.com", provider: "claude", providerByRoster: false },
  { label: "work", configDir: "/Users/me/.claude-work", email: null, provider: null, providerByRoster: false },
];
const crewPlan: CrewPlan = { request: "install", changes: crew.map((m) => ({ action: m.installed === "installed" ? "skip" : m.installed === "missing" ? "create" : "overwrite", path: `/Users/me/.claude/agents/roster/${m.id}.md`, before: null })) };
const crewRemovePlan: CrewPlan = { request: "remove", changes: crew.filter((m) => m.installed !== "missing").map((m) => ({ action: m.installed === "installed" ? "remove" : "keep", path: `/Users/me/.claude/agents/roster/${m.id}.md`, before: null })) };

/** An expanded notch, 200 px wide camera housing with three slots each side. */
let panelHeight = 420;
let slots: [number, number] = [0, 0];
const notch = (left: number, right: number): NotchLayout => ({
  expanded: params.get("notch") !== "closed", frameWidth: 560, barHeight: 32, notchX: 180, notchWidth: 200, stripX: 180 - left * 30 - 8, stripWidth: 200 + (left + right) * 30 + 16,
  slotWidth: 30, sidePad: 8, left, right, panelX: 0, panelWidth: 560, panelHeight,
});

// Reads answer with the data above. Writes change nothing and are listed by shots.mjs.
const reads: Record<string, (a: Record<string, unknown>) => unknown> = {
  get_snapshot: () => (params.get("data") === "empty" ? empty : full),
  get_config: () => config,
  statusline_status: () => swap,
  autostart_status: () => autostart,
  accounts_list: () => accounts,
  accounts_preview: (a) => ({ request: a.req, changes: [{ action: "create", path: "/Users/me/.claude-new", target: null }], snippet: null, fingerprint: null }),
  crew_preview: (a) => (a.req === "remove" ? crewRemovePlan : crewPlan),
  notch_set_slots: (a) => notch(...(slots = [a.left as number, a.right as number])),
  // Rust answers a new panel height by sending the layout again.
  notch_set_panel_height: (a) => {
    panelHeight = a.height as number;
    void emit("notch-layout", notch(...slots));
    return null;
  },
  set_visible: () => null,
};
const writes: Record<string, (a: Record<string, unknown>) => unknown> = {
  set_config: () => null,
  open_agent: () => null,
  open_main: () => null,
  copy_text: () => null,
  statusline_install: () => null,
  statusline_restore: () => true,
  autostart_set: (a) => ({ ...autostart, enabled: a.enabled }),
  accounts_apply: () => "적용했습니다.",
  account_launch: () => null,
  crew_apply: () => "적용했습니다.",
};

mockWindows("main");
mockIPC(
  (cmd, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>;
    if (cmd in reads) return reads[cmd](args);
    if (cmd in writes) {
      console.info(`[call] ${cmd} ${JSON.stringify(args)}`);
      return writes[cmd](args);
    }
    console.error(`mock.ts has no answer for the command "${cmd}"`);
    throw new Error(`no mock: ${cmd}`);
  },
  { shouldMockEvents: true },
);
