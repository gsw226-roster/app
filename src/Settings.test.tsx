import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { AutostartView } from "./Settings";
import type { AutostartStatus } from "./types";

const off: AutostartStatus = {
  supported: true,
  enabled: false,
  location: String.raw`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\roster`,
  command: String.raw`"C:\fake\roster.exe" --hidden`,
  stale: false,
};
const noop = () => {};

describe("login start toggle", () => {
  it("shows where it writes and what it runs before it is on", () => {
    const html = renderToStaticMarkup(<AutostartView status={off} onToggle={noop} />);
    expect(html).toContain("켜면 쓰는 곳");
    expect(html).toContain(String.raw`CurrentVersion\Run\roster`);
    expect(html).toContain("--hidden");
    expect(html).not.toContain("checked");
  });

  it("is checked when on and warns when the entry points elsewhere", () => {
    const html = renderToStaticMarkup(<AutostartView status={{ ...off, enabled: true, stale: true }} onToggle={noop} />);
    expect(html).toContain("쓰여 있는 곳");
    expect(html).toContain("checked");
    expect(html).toContain("지금 실행 파일과 다릅니다");
  });

  it("says unsupported instead of a toggle", () => {
    const html = renderToStaticMarkup(<AutostartView status={{ ...off, supported: false }} onToggle={noop} />);
    expect(html).not.toContain("checkbox");
  });
});
