import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { Avatar } from "./Avatar";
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

  it("gives nearly every id its own mark at both sizes", () => {
    expect(new Set(ids.map((id) => marks(draw(id)))).size).toBeGreaterThanOrEqual(190);
    expect(new Set(ids.map((id) => marks(draw(id, 18)))).size).toBeGreaterThanOrEqual(190);
  });

  it("never leaves a tile blank", () => {
    for (const id of ids) expect(draw(id, 18).match(/<path/g)!.length).toBeGreaterThanOrEqual(2);
  });

  it("drops the accent cell and thins the border below 24px", () => {
    const big = ids.map((id) => draw(id));
    expect(big.some((h) => h.includes("avatar-accent"))).toBe(true);
    for (const id of ids) {
      const small = draw(id, 18);
      expect(small).not.toContain("avatar-accent");
      expect(small).toContain('stroke-width="1.5"');
      expect(small).toContain("avatar-sm");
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
