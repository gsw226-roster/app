import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { Avatar, look } from "./Avatar";
import { BODIES } from "./avatars";
import type { Status } from "./types";

const ids = Array.from({ length: 300 }, (_, i) => `fake-session-${i.toString(36)}-${(i * 7919) % 1000}`);
const draw = (id: string, size = 36, status: Status = "idle") => renderToStaticMarkup(<Avatar id={id} status={status} size={size} />);
const eyes = (html: string) => html.slice(html.indexOf('<g class="bot-eyes">'));
const body = (html: string) => html.match(/<img[^>]*>/)![0];
const STATUSES: Status[] = ["working", "waiting", "error", "done", "idle", "unknown"];

describe("Avatar", () => {
  it("draws the same body for the same id", () => {
    expect(draw("fake-a")).toBe(draw("fake-a"));
    expect(draw("fake-a", 18)).toBe(draw("fake-a", 18));
  });

  it("spreads 300 ids over every body", () => {
    const counts = new Map<number, number>();
    for (const id of ids) counts.set(look(id).body, (counts.get(look(id).body) ?? 0) + 1);
    expect(counts.size).toBe(BODIES.length);
    expect(Math.max(...counts.values())).toBeLessThan(30);
  });

  it("lists bodies that exist, with eyes inside the picture", () => {
    expect(BODIES.length).toBeGreaterThanOrEqual(36);
    const pictures = Object.keys(import.meta.glob("./assets/avatars/*.png")).map((f) => f.slice(17, -4));
    expect(BODIES.map((b) => b.name).sort()).toEqual(pictures.sort());
    for (const b of BODIES) {
      // src comes from the files actually in src/assets/avatars, so a missing picture leaves it empty.
      expect(b.src, b.name).toBeTruthy();
      for (const v of [b.x, b.y]) expect(v > 0.15 && v < 0.85, b.name).toBe(true);
      expect(b.s > 0.5 && b.s < 1.5, b.name).toBe(true);
    }
  });

  it("puts two eyes on a picture, with no outline or head piece", () => {
    for (const id of ids.slice(0, 40)) {
      const html = draw(id, 36, "working");
      expect(html.match(/class="bot-eye"/g)!.length).toBe(2);
      expect(html.match(/<img/g)!.length).toBe(1);
      for (const gone of ["bot-acc", "bot-head", "acc-", "stroke-dasharray", "mouth"]) expect(html).not.toContain(gone);
    }
  });

  it("gives every status its own eyes", () => {
    for (const id of ids.slice(0, 20)) {
      const shown = STATUSES.map((s) => eyes(draw(id, 36, s)));
      expect(new Set(shown).size).toBe(STATUSES.length);
    }
  });

  it("keeps the body when the status or size changes", () => {
    for (const s of STATUSES) {
      expect(body(draw("fake-d", 36, s)).replace(/\d+"/g, "")).toBe(body(draw("fake-d", 18)).replace(/\d+"/g, ""));
    }
  });

  it("draws two still eyes below 24px, a different pair for every status", () => {
    const svg = (html: string) => html.match(/<svg.*<\/svg>/)![0];
    for (const id of ids.slice(0, 40)) {
      const shown = STATUSES.map((s) => draw(id, 18, s));
      for (const small of shown) {
        expect(small).toContain("avatar-sm");
        expect(small).not.toContain("bot-eyes");
        expect(small.match(/<(rect|path)/g)!.length).toBe(2);
      }
      expect(new Set(shown.map(svg)).size).toBe(STATUSES.length);
    }
  });

  it("does not play a reaction on the first draw", () => {
    for (const s of STATUSES) expect(draw("fake-c", 36, s)).not.toContain("is-new");
  });

  it("wears a given body, and keeps non-crew ids off the crew's bodies", () => {
    const src = (name: string) => BODIES.find((b) => b.name === name)!.src;
    expect(body(renderToStaticMarkup(<Avatar id="fake-a" status="idle" body="star" />))).toContain(`src="${src("star")}"`);
    const crew = BODIES.slice(0, 12).map((b) => b.name);
    const used = new Set(ids.map((id) => BODIES[look(id, crew).body].name));
    for (const c of crew) expect(used.has(c), c).toBe(false);
    expect(used.size).toBe(BODIES.length - crew.length);
    // Same id, same pick; with no crew it picks from every body as before.
    expect(look("fake-a", crew)).toEqual(look("fake-a", crew));
    expect(look("fake-a", [])).toEqual(look("fake-a"));
    expect(look("fake-a", BODIES.map((b) => b.name)).body).toBeGreaterThanOrEqual(0);
  });

  it("badges only working, waiting and error", () => {
    for (const s of ["working", "waiting", "error"] as const) expect(draw("fake-b", 36, s)).toContain(`badge badge-${s}`);
    for (const s of ["done", "idle", "unknown"] as const) expect(draw("fake-b", 36, s)).not.toContain("badge");
  });
});
