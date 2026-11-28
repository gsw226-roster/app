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
  notchAction,
  notchPanel,
  notchStrip,
  notchTargets,
  pickLead,
  parentLabel,
  percentLabel,
  resetLabel,
  resumeCommand,
  sessionTitle,
  shortModel,
  SPOTLIGHT_MAX,
  spotlight,
  statusText,
  subagentSummary,
  syncLabel,
} from "./tree";
import type { HostNode, Project, Row } from "./tree";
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
    parent: null,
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

/** Lead first, then members, as the screen lists them. */
const keys = (p: Project) => [p.lead, ...p.members].map((r) => r.s.key);
const allKeys = (n: HostNode) => n.projects.flatMap(keys);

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
    expect(node.projects.map((f) => f.label)).toEqual(["beta", "alpha", "gamma"]);
    expect(keys(node.projects[0])).toEqual(["running-old"]);
  });

  it("shows every session with the archive toggle, so counts match paseo ls -a", () => {
    const [node] = buildTree([host([...sessions, s({ key: "term", source: "local" })])], true, NOW);
    expect(node.shown).toBe(6);
    expect([node.paseo, node.terminal]).toEqual([5, 1]);
    expect(allKeys(node).length).toBe(6);
  });

  it("keeps disconnected hosts in the tree", () => {
    const nodes = buildTree([host(sessions), host([], { id: "windows", connected: false, error: "응답 없음" })], false, NOW);
    expect(nodes.map((n) => [n.host.id, n.projects.length])).toEqual([["mac", 3], ["windows", 0]]);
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
    expect(allKeys(n)).toEqual(["t"]);
    expect(hostCountLabel(n)).toBe("연결 안 됨 · 터미널 1개");
    expect(hostCountLabel(buildTree([host([], off)], false, NOW)[0])).toBe("연결 안 됨");
    expect(hostCountLabel(buildTree([host([], { ...off, error: "확인 중" })], false, NOW)[0])).toBe("확인 중");
    expect(hostCountLabel(buildTree([host([s({})])], false, NOW)[0])).toBe("1개 표시 · Paseo 1개");
  });
});

describe("attention", () => {
  it("lists the lead first, then members waiting, error, working, then the rest by recent activity", () => {
    const list = [
      s({ key: "done-new", updatedAt: NOW }),
      s({ key: "working", status: "working", updatedAt: NOW - 2 * HOUR }),
      s({ key: "error", status: "error" }),
      s({ key: "waiting", status: "waiting", updatedAt: NOW - 3 * HOUR }),
      s({ key: "idle-old", status: "idle", updatedAt: NOW - 2 * HOUR }),
    ];
    const [node] = buildTree([host(list)], false, NOW);
    expect(keys(node.projects[0])).toEqual(["done-new", "waiting", "error", "working", "idle-old"]);
  });

  it("puts the folder with a waiting session first", () => {
    const [node] = buildTree([host([s({ key: "a", status: "working", cwd: "/f/a" }), s({ key: "b", status: "waiting", cwd: "/f/b", updatedAt: NOW - 5 * HOUR })])], false, NOW);
    expect(node.projects.map((f) => f.label)).toEqual(["b", "a"]);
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

describe("leads", () => {
  const row = (over: Partial<Session>, h: Host = host([])): Row => ({ s: s(over), host: h });

  it("moves a worker into its parent's project instead of its own worktree folder", () => {
    const [node] = buildTree(
      [
        host([
          s({ key: "lead", cwd: "/fake/roster", updatedAt: NOW - 2 * HOUR }),
          s({ key: "w1", cwd: "/wt/orch-a-1", parent: "lead", status: "working" }),
          s({ key: "w2", cwd: "/wt/orch-a-2", parent: "w1" }),
        ]),
      ],
      false,
      NOW,
    );
    expect(node.projects.map((p) => p.label)).toEqual(["roster"]);
    expect(keys(node.projects[0])).toEqual(["lead", "w1", "w2"]);
  });

  it("puts a worker on another host under its parent's host, counting it where it runs", () => {
    const nodes = buildTree(
      [
        host([s({ key: "lead", cwd: "/fake/roster" })]),
        host([s({ key: "win-w", cwd: "C:\\wt\\orch-b", parent: "lead", status: "waiting" }), s({ key: "t", source: "local", cwd: "C:\\x" })], { id: "windows", label: "Windows" }),
      ],
      false,
      NOW,
    );
    expect(keys(nodes[0].projects[0])).toEqual(["lead", "win-w"]);
    expect(nodes[0].projects[0].members[0].host.id).toBe("windows");
    expect(allKeys(nodes[1])).toEqual(["t"]);
    expect(hostCountLabel(nodes[0])).toBe("1개 표시 · Paseo 1개");
    expect(hostCountLabel(nodes[1])).toBe("2개 표시 · Paseo 1개 · 터미널 1개");
    expect(attentionCounts(nodes)).toEqual({ waiting: 1, error: 0, working: 0 });
  });

  it("treats a missing parent as none and cuts cycles", () => {
    const [node] = buildTree(
      [
        host([
          s({ key: "orphan", cwd: "/wt/orch-x", parent: "gone" }),
          s({ key: "c1", cwd: "/f/c1", parent: "c2" }),
          s({ key: "c2", cwd: "/f/c2", parent: "c1" }),
          s({ key: "self", cwd: "/f/self", parent: "self" }),
        ]),
      ],
      false,
      NOW,
    );
    // The cycle is cut at its smallest key, so c1 becomes the root and c2 its child.
    expect(node.projects.map((p) => [p.label, ...keys(p)])).toEqual([
      ["orch-x", "orphan"],
      ["c1", "c1", "c2"],
      ["self", "self"],
    ]);
  });

  it("reads snapshots without parent at all", () => {
    const old = s({ key: "x" }) as Partial<Session>;
    delete old.parent;
    const [node] = buildTree([host([old as Session, s({ key: "y" })])], false, NOW);
    expect(allKeys(node).sort()).toEqual(["x", "y"]);
  });

  it("picks the lead: crew lead, then most children, then a root Paseo agent, then the rest", () => {
    const parents = (rows: Row[], links: Record<string, string>) => new Map(rows.map((r) => [r, rows.find((p) => p.s.key === links[r.s.key]) ?? null]));
    const a = row({ key: "a", updatedAt: NOW - 5 * HOUR });
    const b = row({ key: "b", updatedAt: NOW - 4 * HOUR });
    const c = row({ key: "c", updatedAt: NOW - 3 * HOUR });
    const d = row({ key: "d", crew: "lead", updatedAt: NOW - 9 * HOUR });
    const t = row({ key: "t", source: "local", updatedAt: NOW });
    // (1) crew lead wins over a session with children.
    let rows = [a, b, c, d];
    expect(pickLead(rows, parents(rows, { b: "a", c: "a" })).s.key).toBe("d");
    // (2) more children wins, then recent activity on a tie.
    rows = [a, b, c, row({ key: "e" }), row({ key: "f" })];
    expect(pickLead(rows, parents(rows, { e: "a", f: "a", c: "b" })).s.key).toBe("a");
    expect(pickLead(rows, parents(rows, { e: "a", c: "b" })).s.key).toBe("b");
    // (3) a root Paseo agent beats a newer terminal session.
    rows = [t, a, b];
    expect(pickLead(rows, parents(rows, {})).s.key).toBe("b");
    // (4) otherwise the most recent.
    rows = [row({ key: "t1", source: "local", updatedAt: NOW - HOUR }), row({ key: "t2", source: "local", updatedAt: NOW })];
    expect(pickLead(rows, parents(rows, {})).s.key).toBe("t2");
  });

  it("shows an archived lead when a member is visible, and hides projects with only archived sessions", () => {
    const [node] = buildTree(
      [
        host([
          s({ key: "lead", cwd: "/fake/roster", archived: true }),
          s({ key: "w", cwd: "/wt/orch-1", parent: "lead", status: "working" }),
          s({ key: "gone-lead", cwd: "/fake/quiet", archived: true }),
          s({ key: "gone-w", cwd: "/wt/orch-2", parent: "gone-lead", archived: true }),
        ]),
      ],
      false,
      NOW,
    );
    expect(node.projects.map(keys)).toEqual([["lead", "w"]]);
    expect(node.projects[0].leadOutside).toBe(true);
    expect(node.shown).toBe(1);
    expect(attentionCounts([node])).toEqual({ waiting: 0, error: 0, working: 1 });
  });

  it("keeps an unarchived lead older than 24 hours, alone or with old members hidden", () => {
    const nodes = buildTree(
      [
        host([], { id: "mac" }),
        host(
          [
            s({ key: "solo", cwd: "C:\\f\\solo", updatedAt: NOW - 40 * HOUR }),
            s({ key: "old-lead", cwd: "C:\\f\\team", updatedAt: NOW - 50 * HOUR }),
            s({ key: "old-w", cwd: "C:\\wt\\1", parent: "old-lead", updatedAt: NOW - 50 * HOUR }),
            s({ key: "archived-w", cwd: "C:\\wt\\2", parent: "old-lead", archived: true }),
            s({ key: "new-w", cwd: "C:\\wt\\3", parent: "old-lead", updatedAt: NOW - 60 * HOUR, status: "working" }),
          ],
          { id: "windows", label: "Windows" },
        ),
      ],
      false,
      NOW,
    );
    const win = nodes[1];
    expect(win.projects.map(keys)).toEqual([["old-lead", "new-w"], ["solo"]]);
    expect(win.projects.every((p) => !p.leadOutside)).toBe(true);
    expect(win.shown).toBe(3);
    expect(hostCountLabel(win)).toBe("3개 표시 · Paseo 5개");
    expect(hostCountLabel(nodes[0])).toBe("0개 표시 · Paseo 0개");
    expect(attentionCounts(nodes)).toEqual({ waiting: 0, error: 0, working: 1 });
  });

  it("keeps an archived ancestor above an unarchived one as a lead candidate", () => {
    const [node] = buildTree(
      [
        host([
          s({ key: "top", cwd: "/f/top", archived: true }),
          s({ key: "mid", cwd: "/wt/1", parent: "top", updatedAt: NOW - 30 * HOUR }),
          s({ key: "leaf", cwd: "/wt/2", parent: "mid", status: "working" }),
        ]),
      ],
      false,
      NOW,
    );
    expect(node.projects.map(keys)).toEqual([["top", "leaf"]]);
    expect(node.projects[0].leadOutside).toBe(true);
  });

  it("picks the lead among unarchived sessions even when only old ones are left", () => {
    const [node] = buildTree(
      [host([s({ key: "t", source: "local", updatedAt: NOW - 30 * HOUR }), s({ key: "p", updatedAt: NOW - 90 * HOUR }), s({ key: "arch", archived: true, crew: "lead" })])],
      false,
      NOW,
    );
    expect(node.projects.map(keys)).toEqual([["p"]]);
    expect(node.shown).toBe(1);
  });

  it("orders projects by the most urgent session, members included", () => {
    const [node] = buildTree(
      [
        host([
          s({ key: "a", cwd: "/f/a", status: "working" }),
          s({ key: "b", cwd: "/f/b", updatedAt: NOW - 5 * HOUR }),
          s({ key: "bw", cwd: "/wt/orch", parent: "b", status: "waiting", updatedAt: NOW - 6 * HOUR }),
        ]),
      ],
      false,
      NOW,
    );
    expect(node.projects.map((p) => p.label)).toEqual(["b", "a"]);
  });

  it("keeps the same counts with the archive toggle", () => {
    const list = [s({ key: "l", archived: true }), s({ key: "w", parent: "l", cwd: "/wt/1", archived: true, status: "error" })];
    const [off] = buildTree([host(list)], false, NOW);
    const [on] = buildTree([host(list)], true, NOW);
    expect(off.projects).toEqual([]);
    expect(keys(on.projects[0])).toEqual(["l", "w"]);
    expect(attentionCounts([on])).toEqual({ waiting: 0, error: 1, working: 0 });
  });
});

describe("spotlight", () => {
  const spot = (sessions: Session[]) => spotlight(buildTree([host(sessions)], false, NOW), NOW);
  const leads = (list: ReturnType<typeof spotlight>) => list.map((x) => x.project.lead.s.key);

  it("takes the lead of a team with a working member", () => {
    const list = spot([
      s({ key: "l", updatedAt: NOW - 5 * HOUR }),
      s({ key: "m", parent: "l", cwd: "/wt/1", status: "working", updatedAt: NOW - 5 * HOUR }),
    ]);
    expect(leads(list)).toEqual(["l"]);
    expect(list[0].top.s.key).toBe("m");
  });

  it("leaves out a quiet team last active over an hour ago, and keeps one active within the hour", () => {
    const list = spot([
      s({ key: "old", cwd: "/f/old", status: "idle", updatedAt: NOW - 2 * HOUR }),
      s({ key: "oldm", cwd: "/wt/o", parent: "old", status: "done", updatedAt: NOW - 61 * 60_000 }),
      s({ key: "solo", cwd: "/f/solo", status: "done", updatedAt: NOW - 10 * 60_000 }),
    ]);
    expect(leads(list)).toEqual(["solo"]);
    expect(list[0].at).toBe(NOW - 10 * 60_000);
  });

  it("keeps an archived lead's team when its members qualify", () => {
    const list = spot([s({ key: "l", archived: true, updatedAt: NOW - 30 * HOUR }), s({ key: "m", parent: "l", cwd: "/wt/1", status: "working" })]);
    expect(leads(list)).toEqual(["l"]);
  });

  it("orders waiting, error, working, then recent activity", () => {
    const list = spot([
      s({ key: "recent", cwd: "/f/a", status: "done", updatedAt: NOW - 60_000 }),
      s({ key: "older", cwd: "/f/b", status: "done", updatedAt: NOW - 20 * 60_000 }),
      s({ key: "work", cwd: "/f/c", status: "working", updatedAt: NOW - 3 * HOUR }),
      s({ key: "err", cwd: "/f/d", status: "error", updatedAt: NOW - 3 * HOUR }),
      s({ key: "lw", cwd: "/f/e", status: "idle", updatedAt: NOW - 3 * HOUR }),
      s({ key: "wait", cwd: "/wt/w", parent: "lw", status: "waiting", updatedAt: NOW - 3 * HOUR }),
    ]);
    expect(leads(list)).toEqual(["lw", "err", "work", "recent", "older"]);
  });

  it("stops at the maximum", () => {
    const list = spot(Array.from({ length: 11 }, (_, i) => s({ key: `p${i}`, cwd: `/f/p${i}`, status: "working", updatedAt: NOW - i * 1000 })));
    expect(list).toHaveLength(SPOTLIGHT_MAX);
    expect(SPOTLIGHT_MAX).toBe(8);
    expect(list[0].project.lead.s.key).toBe("p0");
  });

  it("counts a team across computers once, under its lead's computer", () => {
    const tree = buildTree(
      [
        host([s({ key: "l", updatedAt: NOW - 5 * HOUR })]),
        host([s({ key: "m", parent: "l", cwd: "C:\\wt\\1", status: "working" })], { id: "win", label: "Windows", local: false }),
      ],
      false,
      NOW,
    );
    const list = spotlight(tree, NOW);
    expect(list.map((x) => [x.host.id, x.project.lead.s.key])).toEqual([["mac", "l"]]);
  });
});

describe("notch", () => {
  const targets = (sessions: Session[], hosts: Host[] = []) => notchTargets(buildTree([host(sessions), ...hosts], false, NOW));
  const ks = (items: { row: Row }[]) => items.map((x) => x.row.s.key);

  it("takes waiting, error and working sessions from every computer, waiting first, then recent", () => {
    const items = targets(
      [
        s({ key: "work-old", cwd: "/fake/a", status: "working", updatedAt: NOW - 5 * HOUR }),
        s({ key: "done", cwd: "/fake/a", status: "done" }),
        s({ key: "work-new", cwd: "/fake/b", status: "working", updatedAt: NOW - 1000 }),
        s({ key: "err", cwd: "/fake/c", status: "error", updatedAt: NOW - 9 * HOUR }),
        s({ key: "wait", cwd: "/fake/d", status: "waiting", updatedAt: NOW - 20 * HOUR }),
        s({ key: "archived", cwd: "/fake/e", status: "waiting", archived: true }),
        s({ key: "idle", cwd: "/fake/f", status: "idle" }),
      ],
      [host([s({ key: "win-wait", cwd: "C:\\fake\\g", status: "waiting", updatedAt: NOW - 1000 })], { id: "win", label: "Windows", local: false })],
    );
    expect(ks(items)).toEqual(["win-wait", "wait", "err", "work-new", "work-old"]);
    expect(items[0].project).toBe("g");
  });

  it("marks the lead of a team the way the list does", () => {
    const items = targets([
      s({ key: "lead", status: "working", updatedAt: NOW - 3000 }),
      s({ key: "m1", parent: "lead", status: "working", updatedAt: NOW - 1000 }),
      s({ key: "solo", cwd: "/fake/solo", status: "working", updatedAt: NOW - 2000 }),
    ]);
    expect(items.map((x) => [x.row.s.key, x.lead])).toEqual([
      ["m1", false],
      ["solo", false],
      ["lead", true],
    ]);
  });

  const many = (n: number) => targets(Array.from({ length: n }, (_, i) => s({ key: `k${i}`, cwd: `/fake/p${i}`, status: "working", updatedAt: NOW - i * 1000 })));

  it("fills up to six slots from the left, three a side", () => {
    expect(notchStrip([])).toMatchObject({ avatars: [], more: 0, left: 0, right: 0 });
    expect(notchStrip(many(1))).toMatchObject({ more: 0, left: 1, right: 0 });
    expect(notchStrip(many(4))).toMatchObject({ more: 0, left: 3, right: 1 });
    const six = notchStrip(many(6));
    expect([six.avatars.length, six.more, six.left, six.right]).toEqual([6, 0, 3, 3]);
  });

  it("turns the last slot into +N past six", () => {
    const st = notchStrip(many(9));
    expect(ks(st.avatars)).toEqual(["k0", "k1", "k2", "k3", "k4"]);
    expect([st.more, st.left, st.right]).toEqual([4, 3, 3]);
  });

  it("lists up to eight rows in the panel and counts the rest", () => {
    expect(notchPanel(many(8))).toMatchObject({ more: 0 });
    const p = notchPanel(many(11));
    expect(p.rows.length).toBe(8);
    expect(p.more).toBe(3);
  });

  it("opens a Paseo session in Paseo and anything else in roster", () => {
    const paseo = { s: s({ key: "p", agentId: "agent-1" }), host: host([], { id: "win" }) };
    expect(notchAction(paseo)).toEqual(["open_agent", { hostId: "win", agentId: "agent-1" }]);
    expect(notchAction({ s: s({ source: "local", agentId: null }), host: host([]) })).toEqual(["open_main", {}]);
  });
});
