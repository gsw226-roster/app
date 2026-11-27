import { describe, expect, it } from "vitest";
import { agoLabel, buildTree, folderLabel, isVisible, percentLabel, resetLabel, resumeCommand, statusText } from "./tree";
import type { Host, Session } from "./types";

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
