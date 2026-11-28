import { describe, expect, it } from "vitest";
import {
  agoLabel,
  attentionCounts,
  buildTree,
  folderLabel,
  homeDir,
  hostCountLabel,
  isVisible,
  liveSubagents,
  parentLabel,
  percentLabel,
  resetLabel,
  resumeCommand,
  sessionTitle,
  shortModel,
  statusText,
  subagentSummary,
  syncLabel,
} from "./tree";
import type { Host, Session, Status, Subagent } from "./types";

const NOW = 1_800_000_000_000;
const HOUR = 3_600_000;

function s(over: Partial<Session>): Session {
  return {
    key: "k",
    source: "paseo",
    agentId: "a",
    sessionId: null,
    name: null,
    cwd: "/fake/alpha",
    account: "work",
    provider: "claude-work",
    status: "done",
    statusRaw: "closed",
    task: null,
    model: null,
    updatedAt: NOW - HOUR,
    archived: false,
    pendingPermissions: 0,
    subagents: [],
    crew: null,
    ...over,
  };
}

const host = (sessions: Session[], over: Partial<Host> = {}): Host => ({
  id: "mac",
  label: "Mac",
  connected: true,
  error: null,
  local: true,
  sessions,
  ...over,
});

describe("buildTree", () => {
  const sessions = [
    s({ key: "recent", cwd: "/fake/alpha" }),
    s({ key: "old", cwd: "/fake/alpha", updatedAt: NOW - 30 * HOUR }),
    s({ key: "archived", cwd: "/fake/beta", archived: true }),
    s({ key: "running-old", cwd: "/fake/beta", status: "working", updatedAt: NOW - 50 * HOUR }),
    s({ key: "win", cwd: "C:\\Users\\U\\gamma" }),
  ];

  it("groups host -> folder -> session and hides old or archived by default", () => {
    const [node] = buildTree([host(sessions)], false, NOW);
    expect(node.paseo).toBe(5);
    expect(node.terminal).toBe(0);
    expect(node.shown).toBe(3);
    expect(node.folders.map((f) => f.label)).toEqual(["beta", "alpha", "gamma"]);
    expect(node.folders[0].sessions.map((x) => x.key)).toEqual(["running-old"]);
  });

  it("shows every session with the archive toggle, so counts match paseo ls -a", () => {
    const [node] = buildTree([host([...sessions, s({ key: "term", source: "local" })])], true, NOW);
    expect(node.shown).toBe(6);
    expect([node.paseo, node.terminal]).toEqual([5, 1]);
    expect(node.folders.flatMap((f) => f.sessions).length).toBe(6);
  });

  it("keeps disconnected hosts in the tree", () => {
    const nodes = buildTree([host(sessions), host([], { id: "windows", connected: false, error: "응답 없음" })], false, NOW);
    expect(nodes.map((n) => [n.host.id, n.folders.length])).toEqual([["mac", 3], ["windows", 0]]);
  });

  it("shows sessions whose activity time is unknown", () => {
    expect(isVisible(s({ updatedAt: null }), false, NOW)).toBe(true);
  });
});

describe("labels", () => {
  it("folder label handles both separators", () => {
    expect(folderLabel("/Users/u/Documents/GitHub/roster")).toBe("roster");
    expect(folderLabel("C:\\Users\\U\\Documents\\GitHub\\ai_project\\")).toBe("ai_project");
  });

  it("usage age and missing values", () => {
    expect(agoLabel(NOW - 20_000, NOW)).toBe("방금 전 기준");
    expect(agoLabel(NOW - 12 * 60_000, NOW)).toBe("12분 전 기준");
    expect(agoLabel(NOW - 3 * HOUR, NOW)).toBe("3시간 전 기준");
    expect(agoLabel(NOW - 49 * HOUR, NOW)).toBe("2일 전 기준");
    expect(percentLabel(null)).toBe("정보 없음");
    expect(resetLabel({ usedPercentage: 5, resetsAt: NOW - 1 }, NOW)).toBe("초기화 지남");
    expect(resetLabel({ usedPercentage: 5, resetsAt: null }, NOW)).toBeNull();
    expect(percentLabel({ usedPercentage: 41.6, resetsAt: null })).toBe("42%");
  });

  it("unknown status shows the raw value", () => {
    expect(statusText({ status: "unknown", statusRaw: "paused" })).toBe("paused");
    expect(statusText({ status: "waiting" })).toBe("입력/승인 대기");
  });

  it("resume command keeps the account folder", () => {
    const accounts = [
      { label: "main", configDir: "/h/.claude", usage: null },
      { label: "work", configDir: "/h/.claude-work", usage: null },
    ];
    const local = s({ source: "local", sessionId: "sess-1", cwd: "/fake/it's" });
    expect(resumeCommand({ ...local, account: "main" }, accounts)).toBe("cd '/fake/it'\\''s' && claude --resume sess-1");
    expect(resumeCommand(local, accounts)).toBe("cd '/fake/it'\\''s' && CLAUDE_CONFIG_DIR='/h/.claude-work' claude --resume sess-1");
    expect(resumeCommand({ ...local, account: null }, accounts)).toBe("cd '/fake/it'\\''s' && claude --resume sess-1");
  });
});

describe("synced hosts", () => {
  it("labels the sync file age", () => {
    expect(syncLabel(NOW - 12 * 60000, NOW)).toBe("동기화 12분 전 기준");
    expect(syncLabel(NOW, NOW)).toBe("동기화 방금 전 기준");
  });

  it("counts synced terminal sessions under a disconnected host", () => {
    const off = { connected: false, error: "응답 없음", local: false, id: "windows" };
    const [n] = buildTree([host([s({ key: "t", source: "local", agentId: null })], off)], false, NOW);
    expect(n.folders.flatMap((f) => f.sessions).map((x) => x.key)).toEqual(["t"]);
    expect(hostCountLabel(n)).toBe("연결 안 됨 · 터미널 1개");
    expect(hostCountLabel(buildTree([host([], off)], false, NOW)[0])).toBe("연결 안 됨");
    expect(hostCountLabel(buildTree([host([], { ...off, error: "확인 중" })], false, NOW)[0])).toBe("확인 중");
    expect(hostCountLabel(buildTree([host([s({})])], false, NOW)[0])).toBe("1개 표시 · Paseo 1개");
  });
});

describe("attention", () => {
  it("orders waiting, error, working, then the rest by recent activity", () => {
    const list = [
      s({ key: "done-new", updatedAt: NOW }),
      s({ key: "working", status: "working", updatedAt: NOW - 2 * HOUR }),
      s({ key: "error", status: "error" }),
      s({ key: "waiting", status: "waiting", updatedAt: NOW - 3 * HOUR }),
      s({ key: "idle-old", status: "idle", updatedAt: NOW - 2 * HOUR }),
    ];
    const [node] = buildTree([host(list)], false, NOW);
    expect(node.folders[0].sessions.map((x) => x.key)).toEqual(["waiting", "error", "working", "done-new", "idle-old"]);
  });

  it("puts the folder with a waiting session first", () => {
    const [node] = buildTree([host([s({ key: "a", status: "working", cwd: "/f/a" }), s({ key: "b", status: "waiting", cwd: "/f/b", updatedAt: NOW - 5 * HOUR })])], false, NOW);
    expect(node.folders.map((f) => f.label)).toEqual(["b", "a"]);
  });

  it("counts shown waiting, failed and working sessions across hosts", () => {
    const nodes = buildTree(
      [
        host([s({ status: "waiting" }), s({ status: "working" }), s({ status: "error" }), s({ status: "waiting", archived: true })]),
        host([s({ status: "working" }), s({ status: "done" })], { id: "windows" }),
      ],
      false,
      NOW,
    );
    expect(attentionCounts(nodes)).toEqual({ waiting: 1, error: 1, working: 2 });
    expect(attentionCounts([])).toEqual({ waiting: 0, error: 0, working: 0 });
  });
});

describe("display names", () => {
  it("shortens model ids and keeps unknown forms", () => {
    expect(shortModel("claude-opus-5-5")).toBe("opus 5.5");
    expect(shortModel("claude-fable-5-2")).toBe("fable 5.2");
    expect(shortModel("claude-sonnet-5-5")).toBe("sonnet 5.5");
    expect(shortModel("claude-opus-4-1-20250805")).toBe("opus 4.1");
    expect(shortModel("claude-sonnet-4-20250514")).toBe("sonnet 4");
    expect(shortModel("opus")).toBe("opus");
    expect(shortModel("haiku")).toBe("haiku");
    expect(shortModel("gpt-x")).toBe("gpt-x");
  });

  it("finds the home folder from account folders", () => {
    expect(homeDir([{ configDir: "/Users/u/.claude" }])).toBe("/Users/u");
    expect(homeDir([{ configDir: "C:\\Users\\U\\.claude-work" }])).toBe("C:\\Users\\U");
    expect(homeDir([{ configDir: "/somewhere/else" }])).toBeNull();
    expect(homeDir([])).toBeNull();
  });

  it("labels the parent folder with ~ for home", () => {
    expect(parentLabel("/Users/u/Documents/GitHub/roster", "/Users/u")).toBe("~/Documents/GitHub");
    expect(parentLabel("/Users/u/scratch", "/Users/u")).toBe("~");
    expect(parentLabel("/Users/uu/x/y", "/Users/u")).toBe("/Users/uu/x");
    expect(parentLabel("C:\\Users\\U\\Documents\\GitHub\\ai_project\\", "C:\\Users\\U")).toBe("~\\Documents\\GitHub");
    expect(parentLabel("c:\\users\\u\\proj", "C:\\Users\\U")).toBe("~");
    expect(parentLabel("/opt/proj", null)).toBe("/opt");
    expect(parentLabel("/proj", "/Users/u")).toBeNull();
  });

  it("titles a session by name, then task, then kind", () => {
    expect(sessionTitle(s({ name: "결제", task: "테스트" }))).toEqual({ text: "결제", named: true });
    expect(sessionTitle(s({ source: "local", task: "테스트" }))).toEqual({ text: "테스트", named: false });
    expect(sessionTitle(s({ source: "local" }))).toEqual({ text: "터미널 세션", named: false });
    expect(sessionTitle(s({}))).toEqual({ text: "이름 없는 세션", named: false });
  });
});

describe("subagents", () => {
  const sub = (status: Status, id: string = status): Subagent => ({ id, kind: null, description: null, model: null, status, updatedAt: null, crew: null });

  it("summarizes the folded list", () => {
    const subs = [sub("working"), ...Array.from({ length: 10 }, (_, i) => sub("done", `d${i}`))];
    expect(subagentSummary(subs)).toBe("서브에이전트 11개 · 작업 중 1개");
    expect(subagentSummary([sub("done"), sub("error"), sub("waiting")])).toBe("서브에이전트 3개 · 입력/승인 대기 1개 · 오류 1개");
  });

  it("keeps working, waiting and failed subagents visible while folded", () => {
    expect(liveSubagents([sub("done"), sub("working"), sub("idle"), sub("error")]).map((x) => x.id)).toEqual(["working", "error"]);
  });
});
