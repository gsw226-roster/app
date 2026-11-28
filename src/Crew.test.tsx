import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { CrewView, crewLabel, findCrew } from "./Crew";
import type { CrewMember, CrewPlan } from "./types";

const m = (id: string, displayName: string, avatar: string, installed: CrewMember["installed"]): CrewMember => ({
  id,
  displayName,
  role: `${id} 직무`,
  avatar,
  description: "지어낸 설명",
  model: "opus",
  skills: ["fake-skill-a", "fake-skill-b"],
  tools: [],
  installed,
});
const crew = [m("fake-a", "가", "star", "installed"), m("fake-b", "나", "bear", "missing"), m("fake-c", "다", "cloud", "different")];
const noop = () => {};
const render = (plan: CrewPlan | null, members = crew) =>
  renderToStaticMarkup(<CrewView members={members} plan={plan} busy={false} onPreview={noop} onConfirm={noop} onCancel={noop} />);

describe("crew screen", () => {
  it("lists every member with name, role, model, skills and install state", () => {
    const html = render(null);
    for (const x of ["가", "fake-a 직무", "opus", "fake-skill-a, fake-skill-b", "설치됨", "설치 안 됨", "내용이 다름", "직원 3명"]) expect(html).toContain(x);
    expect(html.match(/<img/g)!.length).toBe(3);
  });

  it("has no confirm button until a preview is open", () => {
    expect(render(null)).not.toContain("확인하고 실행");
    const plan: CrewPlan = {
      request: "install",
      changes: [
        {
          action: "write",
          path: "/fake/.claude/agents/roster/fake-b.md",
          before: null,
        },
        {
          action: "overwrite",
          path: "/fake/.claude/agents/roster/fake-c.md",
          before: "1-0",
        },
      ],
    };
    const html = render(plan);
    expect(html).toContain("확인하고 실행");
    expect(html).toContain("덮어씀");
    expect(html).toContain("백업");
  });

  it("finds crew by id and labels them", () => {
    expect(findCrew(crew, "fake-b")?.displayName).toBe("나");
    expect(findCrew(crew, null)).toBeUndefined();
    expect(findCrew(crew, "Explore")).toBeUndefined();
    expect(crewLabel(crew[0])).toBe("가 · fake-a 직무");
  });

  it("says so when there are no definitions", () => {
    expect(render(null, [])).toContain("직원 정의가 없습니다");
  });
});
