import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { Spotlight } from "./Spotlight";
import { buildTree, spotlight } from "./tree";
import type { Host, Session } from "./types";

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
const host = (sessions: Session[]): Host => ({ id: "mac", label: "Mac", connected: true, error: null, local: true, sessions });
const render = (sessions: Session[]) => {
  const tree = buildTree([host(sessions)], false, NOW);
  return renderToStaticMarkup(<Spotlight spots={spotlight(tree, NOW)} crew={{ members: [], bodies: [], picks: {}, pick: () => {} }} now={NOW} hosts={1} />);
};

describe("spotlight row", () => {
  it("renders nothing when no team qualifies", () => {
    expect(render([s("old", { status: "idle", updatedAt: NOW - 5 * 3_600_000 })])).toBe("");
  });

  it("renders each lead as a button named by project and status", () => {
    const html = render([s("l", { status: "waiting" }), s("m", { parent: "l", cwd: "/wt/1", status: "working" })]);
    expect(html).toContain("일하는 팀");
    expect(html).toMatch(/<button[^>]*type="button"[^>]*aria-label="alpha, 입력\/승인 대기[^"]*"/);
    expect(html).toContain("이름-l");
    expect(html).toContain("직원 1명");
    expect(html).toContain('<span class="status status-working">작업 중 1</span>');
    expect(html).toMatch(/class="spot-card is-waiting"/);
  });

  it("puts a picker button beside the card, not inside it", () => {
    const html = render([s("l", { status: "waiting" }), s("m", { parent: "l", cwd: "/wt/1", status: "working" })]);
    expect(html).toMatch(/<\/button><button[^>]*aria-label="alpha 팀장 아바타 바꾸기"[^>]*>바꾸기<\/button><\/li>/);
  });
});
