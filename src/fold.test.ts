import { describe, expect, it } from "vitest";
import { attentionCounts, buildTree, hostCountLabel } from "./tree";
import { NO_FOLD, foldAll, foldSummary, pruneFold, readFold, rowKey, toggleKey } from "./fold";
import type { Host, Session, Subagent } from "./types";

const NOW = 1_800_000_000_000;

const s = (key: string, over: Partial<Session> = {}): Session => ({
  key,
  source: "paseo",
  agentId: key,
  sessionId: null,
  name: null,
  cwd: "/fake/alpha",
  account: "work",
  provider: "claude-work",
  status: "done",
  statusRaw: "closed",
  task: null,
  model: null,
  updatedAt: NOW - 1000,
  archived: false,
  pendingPermissions: 0,
  subagents: [],
  crew: null,
  parent: null,
  ...over,
});
const sub = (id: string): Subagent => ({ id, kind: null, description: null, status: "done", model: null, updatedAt: null, crew: null });
const host = (sessions: Session[], over: Partial<Host> = {}): Host => ({
  id: "mac",
  label: "Mac",
  connected: true,
  error: null,
  local: true,
  sessions,
  ...over,
});

const hosts = [
  host([
    s("lead", { crew: "lead", subagents: [sub("x")] }),
    s("m1", { parent: "lead", status: "waiting" }),
    s("m2", { parent: "lead", status: "error", subagents: [sub("y")] }),
    s("m3", { parent: "lead", status: "working" }),
    s("m4", { parent: "lead" }),
    s("solo", { cwd: "/fake/beta" }),
  ]),
];
const tree = buildTree(hosts, false, NOW);
const project = tree[0].projects.find((p) => p.members.length)!;

describe("fold state", () => {
  it("starts with members open and subagents folded", () => {
    expect(readFold(null)).toEqual(NO_FOLD);
  });

  it("survives broken or foreign stored values", () => {
    for (const raw of ["{", "null", "42", '"x"', "[]", '{"leads":"mac:lead","subs":[1,null]}']) expect(readFold(raw)).toEqual(NO_FOLD);
    expect(readFold('{"leads":["mac:lead",3],"subs":["mac:m2"]}')).toEqual({ leads: ["mac:lead"], subs: ["mac:m2"] });
  });

  it("toggles one key", () => {
    expect(toggleKey([], "a")).toEqual(["a"]);
    expect(toggleKey(["a", "b"], "a")).toEqual(["b"]);
  });

  it("folds and opens everything", () => {
    expect(foldAll(tree, true)).toEqual({ leads: ["mac:lead"], subs: [] });
    expect(foldAll(tree, false)).toEqual({ leads: [], subs: ["mac:lead", "mac:m2"] });
  });

  it("drops keys of sessions gone from the snapshot and keeps the same object when nothing went", () => {
    const f = { leads: ["mac:lead", "mac:gone", "old-host:x"], subs: ["mac:m2", "mac:gone2"] };
    expect(pruneFold(f, hosts)).toEqual({ leads: ["mac:lead"], subs: ["mac:m2"] });
    const clean = { leads: ["mac:lead"], subs: [] };
    expect(pruneFold(clean, hosts)).toBe(clean);
  });

  it("keeps keys of a host that is not connected right now, and of an empty snapshot", () => {
    const f = { leads: ["win:a"], subs: ["mac:lead"] };
    expect(pruneFold(f, [...hosts, host([], { id: "win", connected: false, error: "확인 중" })])).toBe(f);
    expect(pruneFold(f, [])).toBe(f);
  });
});

describe("fold summary", () => {
  it("counts the folded members by status and leaves out zeros", () => {
    expect(rowKey(project.lead)).toBe("mac:lead");
    expect(foldSummary(project.members)).toEqual([
      { text: "직원 4명" },
      { text: "대기 1", status: "waiting" },
      { text: "오류 1", status: "error" },
      { text: "작업 중 1", status: "working" },
    ]);
    expect(foldSummary(project.members.filter((r) => r.s.status === "done"))).toEqual([{ text: "직원 1명" }]);
  });

  it("does not change the top bar or host counts, which come from the tree", () => {
    // Folding is view state only: the tree it is drawn from is the same, so counts are the same.
    expect(attentionCounts(tree)).toEqual({ waiting: 1, error: 1, working: 1 });
    expect(hostCountLabel(tree[0])).toBe("6개 표시 · Paseo 6개");
  });
});
