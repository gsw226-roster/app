import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { LeadBodyGrid, readLeadBodies, setLeadBody } from "./LeadBody";
import { BODIES } from "./avatars";

describe("stored lead bodies", () => {
  it("keeps known bodies and drops unknown names, other values and broken JSON", () => {
    expect(readLeadBodies(JSON.stringify({ a: "bear", b: "nope", c: 3 }))).toEqual({ a: "bear" });
    expect(readLeadBodies("{broken")).toEqual({});
    expect(readLeadBodies(null)).toEqual({});
    expect(readLeadBodies("[\"bear\"]")).toEqual({});
  });

  it("sets a body, and auto removes the entry", () => {
    expect(setLeadBody({ a: "bear" }, "b", "cat")).toEqual({ a: "bear", b: "cat" });
    expect(setLeadBody({ a: "bear", b: "cat" }, "a", null)).toEqual({ b: "cat" });
  });
});

describe("lead body picker", () => {
  const draw = (current: string | null) => renderToStaticMarkup(<LeadBodyGrid id="fake-id" current={current} onPick={() => {}} />);

  it("offers auto first, then every body, named for screen readers", () => {
    const html = draw(null);
    expect(html.match(/<button/g)!.length).toBe(BODIES.length + 1);
    expect(html.indexOf("자동")).toBeLessThan(html.indexOf(`aria-label="${BODIES[0].name}"`));
    for (const b of BODIES) expect(html).toContain(`aria-label="${b.name}"`);
  });

  it("marks the current choice", () => {
    expect(draw(null).match(/aria-pressed="true"/g)!.length).toBe(1);
    expect(draw(null)).toMatch(/aria-pressed="true"[^>]*>[^]*?자동/);
    expect(draw("cat")).toMatch(/aria-label="cat" aria-pressed="true"|aria-pressed="true"[^>]*aria-label="cat"/);
  });
});
