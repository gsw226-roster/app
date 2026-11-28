import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { Avatar, look } from "./Avatar";
import type { Status } from "./types";

const ids = Array.from({ length: 200 }, (_, i) => `fake-session-${i.toString(36)}-${(i * 7919) % 1000}`);
const draw = (id: string, size = 36, status: Status = "idle", account: string | null = "main") =>
  renderToStaticMarkup(<Avatar id={id} account={account} status={status} size={size} />);
const eyes = (html: string) => html.slice(html.indexOf('<g class="bot-eyes">'));
const STATUSES: Status[] = ["working", "waiting", "error", "done", "idle", "unknown"];

describe("Avatar", () => {
  it("draws the same bot for the same id", () => {
    expect(draw("fake-a")).toBe(draw("fake-a"));
    expect(draw("fake-a", 18)).toBe(draw("fake-a", 18));
  });

  it("gives 200 ids a wide spread of looks", () => {
    const looks = ids.map(look);
    expect(new Set(looks.map((l) => `${l.head}/${l.color}/${l.accessory}`)).size).toBeGreaterThanOrEqual(110);
    // Every trait value shows up, none dominates.
    const count = (key: "head" | "color" | "accessory") =>
      Object.values(looks.reduce<Record<string, number>>((m, l) => ({ ...m, [l[key]]: (m[l[key]] ?? 0) + 1 }), {}));
    expect(count("head").length).toBe(3);
    expect(count("color").length).toBe(8);
    expect(count("accessory").length).toBe(12);
    expect(Math.max(...count("accessory"))).toBeLessThan(40);
    expect(Math.max(...count("color"))).toBeLessThan(45);
  });

  it("has a face of eyes only", () => {
    for (const id of ids.slice(0, 40)) {
      const html = draw(id, 36, "working");
      expect(html.match(/class="bot-ink bot-eye"/g)!.length).toBe(2);
      for (const gone of ["mouth", "blush", "bot-body", "bot-line", "bot-shine"]) expect(html).not.toContain(gone);
    }
  });

  it("gives every status its own eyes", () => {
    for (const id of ids.slice(0, 20)) {
      const shown = STATUSES.map((s) => eyes(draw(id, 36, s)));
      expect(new Set(shown).size).toBe(STATUSES.length);
    }
  });

  it("keeps the head, color and head piece when the status changes", () => {
    const head = (html: string) => html.slice(0, html.indexOf('<g class="bot-eyes">')).replace(/is-\w+/, "");
    const fill = (html: string) => html.match(/--bot-fill:[^;"]*/)![0];
    for (const s of STATUSES) {
      expect(head(draw("fake-d", 36, s))).toBe(head(draw("fake-d")));
      expect(fill(draw("fake-d", 36, s))).toBe(fill(draw("fake-d", 18)));
    }
  });

  it("draws only a head and two eyes below 24px", () => {
    for (const id of ids.slice(0, 40)) {
      const small = draw(id, 18, "waiting");
      expect(small).toContain("avatar-sm");
      expect(small).not.toContain("bot-acc");
      expect(small).not.toContain("bot-smile");
      expect(small.match(/<rect/g)!.length).toBe(2);
      const svg = (html: string) => html.match(/<svg.*<\/svg>/)![0];
      expect(svg(small)).toBe(svg(draw(id, 18, "idle")));
    }
  });

  it("badges only working, waiting and error", () => {
    for (const s of ["working", "waiting", "error"] as const) expect(draw("fake-b", 36, s)).toContain(`badge badge-${s}`);
    for (const s of ["done", "idle", "unknown"] as const) expect(draw("fake-b", 36, s)).not.toContain("badge");
  });

  it("marks the account on the outline", () => {
    expect(draw("fake-c", 36, "idle", "work")).toContain("acc-work");
    expect(draw("fake-c", 36, "idle", "other")).toContain("acc-other");
    expect(draw("fake-c", 36, "idle", null)).toContain("acc-unknown");
  });
});
