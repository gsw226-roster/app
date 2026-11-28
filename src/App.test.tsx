import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { ProjectSessions } from "./App";
import { buildTree } from "./tree";
import type { Fold } from "./fold";
import type { Session, Subagent } from "./types";

const NOW = 1_800_000_000_000;

const s = (key: string, over: Partial<Session> = {}): Session => ({
  key,
  source: "paseo",
  agentId: key,
  sessionId: null,
  name: `이름-${key}`,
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
const sub = (id: string, status: Subagent["status"]): Subagent => ({ id, kind: "fake-kind", description: `설명-${id}`, status, model: null, updatedAt: null, crew: null });

const [node] = buildTree(
  [
    {
      id: "mac",
      label: "Mac",
      connected: true,
      error: null,
      local: true,
      sessions: [
        s("lead", { crew: "lead" }),
        s("m1", { parent: "lead", status: "waiting", subagents: [sub("quiet", "done"), sub("busy", "working")] }),
        s("m2", { parent: "lead" }),
      ],
    },
  ],
  false,
  NOW,
);
const render = (fold: Fold) =>
  renderToStaticMarkup(
    <ProjectSessions
      project={node.projects[0]}
      fold={fold}
      onToggleLead={() => {}}
      onToggleSubs={() => {}}
      shownOn="mac"
      accounts={[]}
      crew={{ members: [], bodies: [], picks: {}, pick: () => {} }}
      now={NOW}
    />,
  );

describe("project rows", () => {
  it("shows members by default, with an expanded lead button", () => {
    const html = render({ leads: [], subs: [] });
    expect(html).toContain("이름-m1");
    expect(html).toMatch(/aria-expanded="true"[^>]*>팀장</);
    expect(html).not.toContain("직원 2명");
  });

  it("folds members into one summary line that opens them again", () => {
    const html = render({ leads: ["mac:lead"], subs: [] });
    expect(html).toContain("이름-lead");
    expect(html).not.toContain("이름-m1");
    expect(html).not.toContain("이름-m2");
    expect(html).toMatch(/aria-expanded="false"[^>]*>팀장</);
    expect(html).toContain("직원 2명");
    expect(html).toContain('<span class="status status-waiting">대기 1</span>');
    expect((html.match(/aria-expanded="false"/g) ?? []).length).toBe(2);
  });

  it("keeps folded subagents showing the live ones and opens all of them by key", () => {
    const folded = render({ leads: [], subs: [] });
    expect(folded).toContain("설명-busy");
    expect(folded).not.toContain("설명-quiet");
    expect(folded).toMatch(/aria-expanded="false"[^>]*>서브에이전트 2개/);
    const open = render({ leads: [], subs: ["mac:m1"] });
    expect(open).toContain("설명-quiet");
    expect(open).toMatch(/aria-expanded="true"[^>]*>서브에이전트 2개/);
  });

  it("lets only the lead's avatar open the body picker", () => {
    const html = render({ leads: [], subs: [] });
    expect(html.match(/aria-label="팀장 아바타 바꾸기"/g)!.length).toBe(1);
  });
});
