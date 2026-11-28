import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Mirrors `Layout` in src-tauri/src/notch.rs (see the contract at the top of that file). */
export interface NotchLayout {
  expanded: boolean;
  windowWidth: number;
  windowHeight: number;
  barHeight: number;
  notchX: number;
  notchWidth: number;
  stripX: number;
  stripWidth: number;
  slotWidth: number;
  sidePad: number;
  left: number;
  right: number;
  panelX: number;
  panelWidth: number;
  panelHeight: number;
}

// Placeholder until the real strip and panel land: a black strip and the numbers from Rust.
export function Notch() {
  const [l, setL] = useState<NotchLayout | null>(null);

  useEffect(() => {
    document.documentElement.style.background = "transparent";
    const un = listen<NotchLayout>("notch-layout", (e) => setL(e.payload));
    invoke<NotchLayout | null>("notch_set_slots", { left: 2, right: 1 }).then(setL);
    invoke("notch_set_panel_height", { height: 160 });
    return () => void un.then((f) => f());
  }, []);

  if (!l) return null;
  const text = { color: "#fff", font: "10px var(--mono)", whiteSpace: "nowrap" } as const;
  return (
    <>
      <div
        onClick={() => invoke("open_main")}
        style={{ position: "fixed", top: 0, left: l.stripX, width: l.stripWidth, height: l.barHeight, background: "#000", borderRadius: "0 0 8px 8px" }}
      >
        <span style={{ ...text, position: "absolute", left: 4, top: 9 }}>L{l.left}</span>
        <span style={{ ...text, position: "absolute", right: 4, top: 9 }}>R{l.right}</span>
      </div>
      {l.expanded && (
        <div style={{ position: "fixed", top: l.barHeight, left: l.panelX, width: l.panelWidth, height: l.panelHeight, background: "#000", borderRadius: "0 0 12px 12px", padding: 8, ...text }}>
          expanded · notch {l.notchWidth} · bar {l.barHeight} · slot {l.slotWidth} · pad {l.sidePad}
        </div>
      )}
    </>
  );
}
