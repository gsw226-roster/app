import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { OrgChartView, bestColumns, fitScale, seatLook } from "./OrgChart";
import { buildTree } from "./tree";
import type { HostNode } from "./tree";
import type { CrewMember, Host, Session, Subagent } from "./types";

const NOW = 1_800_000_000_000;

const s = (over: Partial<Session>): Session => ({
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
  updatedAt: NOW - 60_000,
  archived: false,
  pendingPermissions: 0,
  subagents: [],
  crew: null,
  parent: null,
  ...over,
});
const host = (id: string, sessions: Session[], over: Partial<Host> = {}): Host => ({ id, label: id.toUpperCase(), connected: true, error: null, local: id === "mac", sessions, ...over });
const sub = (id: string, status: Subagent["status"] = "done", crew: string | null = null): Subagent => ({
  id,
  kind: "Explore",
  description: "지어낸 일",
  model: null,
  status,
  updatedAt: NOW,
  crew,
});
const member = (id: string, displayName: string, role: string, avatar: string): CrewMember => ({
  id,
  displayName,
  role,
  avatar,
  description: "",
  model: null,
  skills: [],
  tools: [],
  installed: "installed",
});
const crew = [member("lead", "도토리", "팀장·지휘", "acorn"), member("frontend", "별", "프런트 구현", "star"), member("explorer", "올챙이", "코드 탐색", "tadpole")];

interface Node {
  kind: string;
  name: string;
  html: string;
  kids: Node[];
}

/** The drawn tree: each `oc-branch` with its kind, its first `oc-name` and the branches nested under it. */
function parse(html: string): Node[] {
  const root: Node = { kind: "root", name: "", html: "", kids: [] };
  const stack = [root];
  const re = /<li class="oc-branch is-(\w+)">|<\/li>|class="oc-name[^"]*">([^<]*)</g;
  let start = 0;
  for (let m = re.exec(html); m; m = re.exec(html)) {
    if (m[1]) {
      const n: Node = { kind: m[1], name: "", html: "", kids: [] };
      stack[stack.length - 1].kids.push(n);
      stack.push(n);
      start = m.index;
    } else if (m[0] === "</li>") {
      stack.pop();
    } else {
      const top = stack[stack.length - 1];
      if (!top.name) {
        top.name = m[2];
        top.html = html.slice(start, m.index + 200);
      }
    }
  }
  return root.kids;
}

const draw = (tree: HostNode[], open: string[] = []) =>
  renderToStaticMarkup(<OrgChartView tree={tree} members={crew} open={new Set(open)} onToggle={() => {}} />);

const hosts = [
  host("mac", [
    s({ key: "lead1", name: "팀장 세션", crew: "lead", status: "working", subagents: [sub("x1", "working", "explorer"), sub("x2"), sub("x3")] }),
    s({ key: "fe1", parent: "lead1", crew: "frontend", name: "트리 화면", cwd: "/fake/wt/fe", status: "waiting" }),
    s({ key: "solo", name: "혼자 도는 세션", cwd: "/fake/solo" }),
  ]),
  host("win", [s({ key: "te1", parent: "lead1", name: "윈도우 확인", cwd: "C:\\fake\\wt\\te", status: "working" })]),
  host("idle", []),
];

describe("org chart", () => {
  const tree = buildTree(hosts, false, NOW);
  const [mac, win, idle] = parse(draw(tree));

  it("draws the same lead and member relation as buildTree", () => {
    expect([mac, win, idle].map((h) => [h.kind, h.name])).toEqual([
      ["host", "MAC"],
      ["host", "WIN"],
      ["host", "IDLE"],
    ]);
    expect(mac.kids.map((p) => p.name)).toEqual(tree[0].projects.map((p) => p.label));
    const alpha = mac.kids.find((p) => p.name === "alpha")!;
    expect(alpha.kids).toHaveLength(1);
    const lead = alpha.kids[0];
    expect(lead.name).toBe("도토리");
    const project = tree[0].projects.find((p) => p.label === "alpha")!;
    const seats = lead.kids.filter((k) => k.kind === "seat");
    expect(seats).toHaveLength(project.members.length);
    expect(seats.map((k) => k.name)).toEqual(project.members.map((r) => (r.s.crew === "frontend" ? "별" : r.s.name)));
  });

  it("marks the lead and names crew members with their role", () => {
    const lead = mac.kids.find((p) => p.name === "alpha")!.kids[0];
    expect(lead.html).toContain("팀장");
    const fe = lead.kids.find((k) => k.name === "별")!;
    expect(fe.html).toContain("프런트 구현");
    expect(fe.html).not.toContain(">팀장<");
  });

  it("names the other computer a member runs on", () => {
    const lead = mac.kids.find((p) => p.name === "alpha")!.kids[0];
    const te = lead.kids.find((k) => k.name === "윈도우 확인")!;
    expect(te.html).toContain("WIN");
    const fe = lead.kids.find((k) => k.name === "별")!;
    expect(fe.html).not.toContain("MAC");
  });

  it("draws a computer with nothing shown as the computer alone", () => {
    expect(win.kids).toEqual([]);
    expect(idle.kids).toEqual([]);
  });

  it("draws a single-session project as one seat without the lead mark", () => {
    const solo = mac.kids.find((p) => p.name === "solo")!;
    expect(solo.kids).toHaveLength(1);
    expect(solo.kids[0].name).toBe("혼자 도는 세션");
    expect(solo.kids[0].kids).toEqual([]);
    expect(solo.kids[0].html).not.toContain(">팀장<");
  });

  it("folds subagents into one bundle and spreads them when open", () => {
    const html = draw(tree);
    expect(html).toContain("서브에이전트 3개 · 작업 중 1개");
    expect(html).toContain('aria-expanded="false"');
    const bundle = () => parse(draw(tree, ["mac:lead1"]))[0].kids.find((p) => p.name === "alpha")!.kids[0].kids.find((k) => k.kind === "bundle")!;
    expect(parse(html)[0].kids.find((p) => p.name === "alpha")!.kids[0].kids.find((k) => k.kind === "bundle")!.kids).toEqual([]);
    expect(bundle().kids.map((k) => k.name)).toEqual(["올챙이 · 코드 탐색", "Explore", "Explore"]);
    expect(draw(tree, ["mac:lead1"])).toContain('aria-expanded="true"');
  });

  it("follows the archived toggle through buildTree", () => {
    const h = [host("mac", [s({ key: "old", name: "보관된 세션", archived: true })])];
    expect(parse(draw(buildTree(h, false, NOW)))[0].kids).toEqual([]);
    expect(parse(draw(buildTree(h, true, NOW)))[0].kids[0].kids[0].name).toBe("보관된 세션");
  });

  it("dims a disconnected computer", () => {
    const html = draw(buildTree([host("off", [], { connected: false })], false, NOW));
    expect(html).toContain("is-off");
    expect(html).toContain("연결 안 됨");
  });

  it("says so when there is no computer", () => {
    expect(draw([])).toContain("표시할 컴퓨터가 없습니다");
  });

  it("lets a lead wear any body, and keeps other crew members and sessions as they were", () => {
    const worn = crew.map((m) => m.avatar);
    // A lead picks from every body by its id, whether it sits on the lead seat or ran as `lead`.
    expect(seatLook(s({}), true, crew, worn)).toEqual({ avoid: [] });
    expect(seatLook(s({ crew: "lead" }), false, crew, worn)).toEqual({ avoid: [] });
    // Another crew member keeps its own body, even on the lead seat.
    expect(seatLook(s({ crew: "frontend" }), true, crew, worn)).toEqual({ body: "star", avoid: worn });
    // Other sessions stay off the bodies crew members wear.
    expect(seatLook(s({}), false, crew, worn)).toEqual({ avoid: worn });
  });

  it("dresses a lead in the body picked for it, and ignores picks for anyone else", () => {
    const worn = crew.map((m) => m.avatar);
    const id = s({}).sessionId ?? s({}).key;
    const picks = { [id]: "cat" };
    expect(seatLook(s({}), true, crew, worn, picks)).toEqual({ body: "cat", avoid: [] });
    expect(seatLook(s({ crew: "lead" }), false, crew, worn, picks)).toEqual({ body: "cat", avoid: [] });
    expect(seatLook(s({ crew: "frontend" }), true, crew, worn, picks)).toEqual({ body: "star", avoid: worn });
    expect(seatLook(s({}), false, crew, worn, picks)).toEqual({ avoid: worn });
  });
});

describe("fitScale", () => {
  it("shrinks by the tighter of the two ratios", () => {
    expect(fitScale({ w: 2000, h: 500 }, { w: 1000, h: 1000 })).toBe(0.5);
    expect(fitScale({ w: 500, h: 4000 }, { w: 1000, h: 1000 })).toBe(0.25);
  });

  it("never grows past actual size", () => {
    expect(fitScale({ w: 300, h: 200 }, { w: 1000, h: 1000 })).toBe(1);
  });

  it("stays at actual size when nothing has been measured", () => {
    expect(fitScale({ w: 0, h: 0 }, { w: 1000, h: 800 })).toBe(1);
    expect(fitScale({ w: 1200, h: 900 }, { w: 0, h: 0 })).toBe(1);
  });
});

describe("bestColumns", () => {
  const box = { w: 1180, h: 554 };

  it("stacks computers when the chart is short enough to fit at actual size", () => {
    expect(bestColumns([{ w: 748, h: 252 }, { w: 580, h: 44 }], 24, 16, box)).toBe(1);
  });

  it("puts computers side by side when stacking them would be too tall", () => {
    expect(bestColumns([{ w: 967, h: 1212 }, { w: 1015, h: 768 }], 24, 16, box)).toBe(2);
  });

  it("uses one column for a single computer or none", () => {
    expect(bestColumns([{ w: 900, h: 3000 }], 24, 16, box)).toBe(1);
    expect(bestColumns([], 24, 16, box)).toBe(1);
  });
});
