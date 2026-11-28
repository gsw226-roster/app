import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { Avatar, pattern } from "./Avatar";
import type { Status } from "./types";

const ids = Array.from({ length: 200 }, (_, i) => `fake-session-${i.toString(36)}-${(i * 7919) % 1000}`);
const draw = (id: string, size = 32, status: Status = "idle", account: string | null = "main") =>
  renderToStaticMarkup(<Avatar id={id} account={account} status={status} size={size} />);
const marks = (html: string) => html.match(/<path[^>]*>/g)?.join("") ?? "";

describe("Avatar", () => {
  it("draws the same mark for the same id", () => {
    expect(draw("fake-a")).toBe(draw("fake-a"));
    expect(draw("fake-a", 18)).toBe(draw("fake-a", 18));
  });

  it("gives nearly every id its own mark at 32px", () => {
    expect(new Set(ids.map((id) => marks(draw(id)))).size).toBeGreaterThanOrEqual(195);
  });

  it("never leaves a 32px tile blank", () => {
    for (const id of ids) expect(draw(id).match(/<path/g)!.length).toBeGreaterThanOrEqual(2);
  });

  it("draws one shape below 24px, spread evenly over shape × rotation", () => {
    const counts = new Map<string, number>();
    for (const id of ids) {
      const small = draw(id, 18);
      expect(small.match(/<path/g)!.length).toBe(1);
      expect(small).not.toContain("avatar-accent");
      expect(small).toContain('stroke-width="1.5"');
      const m = marks(small);
      counts.set(m, (counts.get(m) ?? 0) + 1);
    }
    // 5 non-square shapes: dot (1 look) + quarter, half, triangle, bar (4 turns each) = 17.
    expect(counts.size).toBeGreaterThanOrEqual(16);
    expect(Math.max(...counts.values())).toBeLessThanOrEqual(30);
  });

  it("never puts two marks side by side in a row (they read as eyes)", () => {
    const MARKS = [3, 5, 6]; // half circle, dot, bar
    for (let i = 0; i < 400; i++) {
      const { cells } = pattern(`fake-face-${i}`);
      for (const row of [0, 2]) {
        const pair = [cells[row].cell.shape, cells[row + 1].cell.shape];
        expect(pair.every((s) => MARKS.includes(s)), `fake-face-${i}`).toBe(false);
      }
    }
  });

  it("badges only working, waiting and error", () => {
    for (const s of ["working", "waiting", "error"] as const) expect(draw("fake-b", 32, s)).toContain(`badge badge-${s}`);
    for (const s of ["done", "idle", "unknown"] as const) expect(draw("fake-b", 32, s)).not.toContain("badge");
  });

  it("marks the account on the tile", () => {
    expect(draw("fake-c", 32, "idle", "work")).toContain("acc-work");
    expect(draw("fake-c", 32, "idle", null)).toContain("acc-unknown");
  });
});
