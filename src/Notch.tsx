import { useEffect, useMemo, useState } from "react";
import type { CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Avatar } from "./Avatar";
import { Tally, UsageList, pauseMotion, storedLeadBodies, useNow, useSnapshot } from "./App";
import { findCrew } from "./Crew";
import { seatLook } from "./OrgChart";
import { agoLabel, buildTree, notchAction, notchPanel, notchStrip, notchTargets, sessionTitle, statusText } from "./tree";
import type { NotchItem } from "./tree";
import type { CrewMember, Snapshot } from "./types";

/** Mirrors `Layout` in src-tauri/src/notch.rs (see the contract at the top of that file). */
export interface NotchLayout {
  expanded: boolean;
  frameWidth: number;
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

interface Seat {
  members: CrewMember[];
  bodies: string[];
  picks: Record<string, string>;
}

function NotchAvatar({ item: { row, lead }, size, seat }: { item: NotchItem; size: number; seat: Seat }) {
  const s = row.s;
  return <Avatar id={s.sessionId ?? s.key} status={s.status} size={size} {...seatLook(s, lead, seat.members, seat.bodies, seat.picks)} />;
}

function PanelRow({ item, seat, now, i }: { item: NotchItem; seat: Seat; now: number; i: number }) {
  const { s, host } = item.row;
  const member = findCrew(seat.members, s.crew);
  const name = member?.displayName ?? sessionTitle(s).text;
  const task = s.task && s.task !== name ? s.task : null;
  const pending = s.pendingPermissions > 0 ? ` ${s.pendingPermissions}건` : "";
  const [cmd, args] = notchAction(item.row);
  return (
    <li className="notch-in" style={{ "--i": i } as CSSProperties}>
      <button type="button" className="notch-row" onClick={() => invoke(cmd, args)}>
        <NotchAvatar item={item} size={28} seat={seat} />
        <span className="notch-row-body">
          <span className="notch-row-line">
            <span className="notch-row-project">{item.project}</span>
            <span className="notch-row-name">{name}</span>
          </span>
          <span className="notch-row-line notch-row-sub">
            <span className={`status status-${s.status}`}>
              {statusText(s)}
              {pending}
            </span>
            {task && <span className="notch-row-task">{task}</span>}
          </span>
        </span>
        <span className="notch-row-meta">
          <span>{s.updatedAt ? agoLabel(s.updatedAt, now).replace(" 기준", "") : ""}</span>
          {!host.local && <span>{host.label}</span>}
        </span>
      </button>
    </li>
  );
}

interface ViewProps {
  layout: NotchLayout;
  snap: Snapshot;
  now: number;
  picks: Record<string, string>;
  /** The panel content, measured so Rust can size the window to it. */
  panelRef: (el: HTMLDivElement | null) => void;
}

export function NotchView({ layout: l, snap, now, picks, panelRef }: ViewProps) {
  const tree = buildTree(snap.hosts, false, now);
  const items = notchTargets(tree);
  const strip = notchStrip(items);
  const panel = notchPanel(items);
  const seat: Seat = { members: snap.crew, bodies: snap.crew.map((m) => m.avatar), picks };
  // Left slots end at the notch, right slots start after it; positions are inside the strip.
  const slotX = (i: number) =>
    i < l.left ? l.notchX - l.stripX - (l.left - i) * l.slotWidth : l.notchX + l.notchWidth - l.stripX + (i - l.left) * l.slotWidth;
  const slot = { width: l.slotWidth, height: l.barHeight };
  // The island is one black shape the size of the open frame, clipped down to the strip when
  // collapsed; clip-path animates on the compositor and retargets mid-flight.
  const cut = l.expanded
    ? "inset(0px 0px 0px 0px round 0px 0px 22px 22px)"
    : `inset(0px ${l.frameWidth - l.stripX - l.stripWidth}px ${l.panelHeight}px ${l.stripX}px round 0px 0px 10px 10px)`;
  // x is in open-frame coordinates; when the window is only the strip, shift left by stripX.
  // Written against 100vw so the shift lands in the same layout as the window resize.
  const k = l.frameWidth > l.stripWidth ? l.stripX / (l.frameWidth - l.stripWidth) : 0;
  const rows = panel.rows.length + (panel.more > 0 ? 1 : 0);
  return (
    <div
      className="notch"
      data-open={l.expanded || undefined}
      style={{ transform: `translateX(calc((100vw - ${l.frameWidth}px) * ${k}))` }}
    >
      <div className="notch-island" style={{ width: l.frameWidth, height: l.barHeight + l.panelHeight, clipPath: cut }}>
        <button type="button" className="notch-strip" aria-label="roster 열기" style={{ left: l.stripX, width: l.stripWidth, height: l.barHeight }} onClick={() => invoke("open_main")}>
          {strip.avatars.map((item, i) => (
            <span key={item.row.s.key + item.row.host.id} className="notch-slot" style={{ ...slot, left: slotX(i) }}>
              <NotchAvatar item={item} size={20} seat={seat} />
            </span>
          ))}
          {strip.more > 0 && (
            <span className="notch-more" style={{ ...slot, left: slotX(strip.avatars.length) }}>
              +{strip.more}
            </span>
          )}
        </button>
        <div className="notch-panel" inert={!l.expanded} style={{ top: l.barHeight, left: l.panelX, width: l.panelWidth }}>
          <div ref={panelRef} className="notch-panel-inner" style={{ "--n": rows + 1 } as CSSProperties}>
            <Tally tree={tree} />
            <ul className="notch-rows">
              {panel.rows.map((item, i) => (
                <PanelRow key={item.row.s.key + item.row.host.id} item={item} seat={seat} now={now} i={i + 1} />
              ))}
              {panel.more > 0 && (
                <li className="notch-in" style={{ "--i": rows } as CSSProperties}>
                  <button type="button" className="notch-row notch-row-more" onClick={() => invoke("open_main")}>
                    외 {panel.more}개
                  </button>
                </li>
              )}
            </ul>
            <UsageList accounts={snap.accounts} now={now} compact />
          </div>
        </div>
      </div>
    </div>
  );
}

export function Notch() {
  const snap = useSnapshot();
  const now = useNow();
  const [layout, setLayout] = useState<NotchLayout | null>(null);
  const [panel, setPanel] = useState<HTMLDivElement | null>(null);
  // Picks are made in the main window; both windows share this origin's storage, so read them each snapshot.
  const picks = useMemo(storedLeadBodies, [snap]);
  const { left, right } = notchStrip(snap ? notchTargets(buildTree(snap.hosts, false, now)) : []);

  useEffect(() => {
    const un = listen<NotchLayout>("notch-layout", (e) => setLayout(e.payload));
    return () => void un.then((f) => f());
  }, []);

  // Collapsed, the strip is glanced at, not watched: no looping motion.
  useEffect(() => pauseMotion(!layout?.expanded), [layout?.expanded]);

  useEffect(() => {
    if (!snap) return;
    invoke<NotchLayout | null>("notch_set_slots", { left, right })
      .then(setLayout)
      .catch(() => {});
  }, [snap === null, left, right]);

  useEffect(() => {
    if (!panel) return;
    const ro = new ResizeObserver(() => void invoke("notch_set_panel_height", { height: Math.ceil(panel.offsetHeight) }).catch(() => {}));
    ro.observe(panel);
    return () => ro.disconnect();
  }, [panel]);

  if (!snap || !layout || left + right === 0) return null;
  return <NotchView layout={layout} snap={snap} now={now} picks={picks} panelRef={setPanel} />;
}
