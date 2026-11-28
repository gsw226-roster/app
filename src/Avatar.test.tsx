import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { Avatar, look } from "./Avatar";
import type { Status } from "./types";

const ids = Array.from({ length: 200 }, (_, i) => `fake-session-${i.toString(36)}-${(i * 7919) % 1000}`);
const draw = (id: string, size = 36, status: Status = "idle", account: string | null = "main") =>
  renderToStaticMarkup(<Avatar id={id} account={account} status={status} size={size} />);
const eyes = (html: string) => html.match(/<g class="bot-eyes">(.*?)<\/g>/)?.[1] ?? "";
const STATUSES: Status[] = ["working", "waiting", "error", "done", "idle", "unknown"];

describe("Avatar", () => {
  it("draws the same bot for the same id", () => {
    expect(draw("fake-a")).toBe(draw("fake-a"));
    expect(draw("fake-a", 18)).toBe(draw("fake-a", 18));
  });

  it("gives 200 ids a wide spread of looks", () => {
    const looks = ids.map(look);
    const combo = (l: ReturnType<typeof look>) => `${l.body}/${l.color}/${l.hat}/${l.gap}/${l.eye}/${l.mouth}/${l.blush}`;
    expect(new Set(looks.map(combo)).size).toBeGreaterThanOrEqual(195);
    expect(new Set(looks.map((l) => `${l.body}/${l.color}/${l.hat}`)).size).toBeGreaterThanOrEqual(120);
    // Every trait value shows up.
    expect(new Set(looks.map((l) => l.body)).size).toBe(6);
    expect(new Set(looks.map((l) => l.color)).size).toBe(8);
    expect(new Set(looks.map((l) => l.hat)).size).toBe(6);
    expect(new Set(looks.map((l) => l.mouth)).size).toBe(4);
  });

  it("gives every status its own eyes", () => {
    for (const id of ids.slice(0, 20)) {
      const shown = STATUSES.map((s) => eyes(draw(id, 36, s)));
      expect(shown.every(Boolean)).toBe(true);
      expect(new Set(shown).size).toBe(STATUSES.length);
    }
  });

  it("keeps the body and color when the status changes", () => {
    const body = (html: string) => html.match(/<path class="bot-body"[^>]*>/)![0];
    const fill = (html: string) => html.match(/--bot-fill:[^;"]*/)![0];
    for (const s of STATUSES) {
      expect(body(draw("fake-d", 36, s))).toBe(body(draw("fake-d")));
      expect(fill(draw("fake-d", 36, s))).toBe(fill(draw("fake-d", 18)));
    }
  });

  it("draws only a body and two dot eyes below 24px", () => {
    for (const id of ids.slice(0, 40)) {
      const small = draw(id, 18, "waiting");
      expect(small).toContain("avatar-sm");
      expect(small).not.toContain("bot-hat");
      expect(small).not.toContain("bot-blush");
      expect(small).not.toContain("bot-line");
      expect(small.match(/<circle/g)!.length).toBe(2);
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
