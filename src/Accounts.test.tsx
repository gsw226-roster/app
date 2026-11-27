import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { AccountsView, actionsFor, snippetText } from "./Accounts";
import type { AccountInfo, AccountPlan } from "./types";

const main: AccountInfo = { label: "main", configDir: "/fake/.claude", email: "main@example.test", provider: "claude", providerByRoster: false };
const work: AccountInfo = { label: "work", configDir: "/fake/.claude-work", email: "work@example.test", provider: null, providerByRoster: false };
const noop = () => {};

function render(plan: AccountPlan | null, accounts: AccountInfo[] | null = [main, work]) {
  return renderToStaticMarkup(
    <AccountsView accounts={accounts} plan={plan} busy={false} onPreview={noop} onConfirm={noop} onCancel={noop} onLaunch={noop} />,
  );
}

const plan: AccountPlan = {
  request: { kind: "registerProvider", name: "work" },
  changes: [{ action: "edit", path: "/fake/.paseo/config.json", target: null }],
  snippet: ',\n  "claude-work": {}',
  fingerprint: "1-0",
};

describe("accounts screen", () => {
  it("shows main and work with their emails", () => {
    const html = render(null);
    expect(html).toContain("main@example.test");
    expect(html).toContain("work@example.test");
    expect(html).toContain("Paseo 미등록");
  });

  it("has no confirm button until a preview is open", () => {
    expect(render(null)).not.toContain("확인하고 실행");
    const html = render(plan);
    expect(html).toContain("확인하고 실행");
    expect(html).toContain("/fake/.paseo/config.json");
    expect(html).toContain("claude-work");
  });

  it("offers writes only as previews, none for main", () => {
    expect(actionsFor(main)).toEqual([]);
    expect(actionsFor(work).map((a) => a.req.kind)).toEqual(["registerProvider"]);
    const fresh = { ...work, email: null, provider: "claude-work", providerByRoster: true };
    expect(actionsFor(fresh).map((a) => a.req.kind)).toEqual(["unregisterProvider", "removeAccount"]);
  });

  it("shows the inserted JSON without file indentation", () => {
    expect(snippetText(',\n      "k": {\n        "a": 1\n      }')).toBe('"k": {\n  "a": 1\n}');
    expect(snippetText('"k":{"a":1}')).toBe('"k":{"a":1}');
  });

  it("marks items missing from main as skipped", () => {
    const add: AccountPlan = {
      request: { kind: "addAccount", name: "side" },
      changes: [
        { action: "create", path: "/fake/.claude-side", target: null },
        { action: "skip", path: "/fake/.claude-side/chrome", target: "/fake/.claude/chrome" },
      ],
      snippet: null,
      fingerprint: null,
    };
    expect(render(add)).toContain("(main에 없음)");
  });
});
