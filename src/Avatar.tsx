import { useState } from "react";
import type { CSSProperties } from "react";
import { BODIES } from "./avatars";
import type { Status } from "./types";

/** FNV-1a, so the same session id always draws the same bot. */
export function hash(s: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}

export function accountClass(account: string | null): string {
  if (!account) return "acc-unknown";
  if (account === "main" || account === "work") return `acc-${account}`;
  return "acc-other";
}

/** mulberry32: stretches the 32-bit hash over every trait choice. */
function rng(seed: number) {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// Eyes in a 32-unit box over the body picture; every body has the same eyes, scaled to fit it.
const EYE_X = 4.6;
const EYE_W = 4;
const EYE_H = 7;

/** The body a session id picks, from the bodies not in `avoid` (the ones crew members wear).
 * Returns an index into BODIES. Exported for tests. */
export function look(id: string, avoid: readonly string[] = []) {
  const r = rng(hash(id));
  const free = BODIES.filter((b) => !avoid.includes(b.name));
  const pool = free.length ? free : BODIES;
  return {
    body: BODIES.indexOf(pool[Math.floor(r() * pool.length)]),
    // Spreads blinks and bobs so a list of working bots doesn't move in step.
    delay: Math.floor(r() * 6000),
  };
}

/** Closed eyes, drawn as a line instead of the capsule. Each reads apart from the others at 18px. */
const LINES = ["smile", "sleep", "wince", "flat"] as const;
type Line = (typeof LINES)[number];
const LINE: Partial<Record<Status, Line>> = { done: "smile", idle: "sleep", error: "wince", unknown: "flat" };

/** One closed eye centred on (x, y); `side` is -1 for the left eye, 1 for the right. */
function linePath(line: Line, side: number, x: number, y: number, k: number): string {
  if (line === "smile") return `M${x - 2.2 * k} ${y + 1 * k}q${2.2 * k} ${-3.9 * k} ${4.4 * k} 0`;
  if (line === "sleep") return `M${x - 2.1 * k} ${y + 0.4 * k}q${2.1 * k} ${2.9 * k} ${4.2 * k} 0`;
  if (line === "flat") return `M${x - 1.7 * k} ${y}h${3.4 * k}`;
  const out = side * 1.6 * k;
  return `M${x + out} ${y - 1.9 * k}L${x - out} ${y}L${x + out} ${y + 1.9 * k}`;
}

/** Each status is a pose of the same capsule eyes, so the change can ease between them.
 * A status with closed eyes shuts the capsule while its line fades in. */
const SHUT = "scale(1, 0.25)";
const POSE: Record<Status, string> = {
  working: "scale(1, 0.96)",
  waiting: "translate(0px, -1.2px) scale(1.24, 1.16)",
  error: SHUT,
  done: SHUT,
  idle: SHUT,
  unknown: SHUT,
};

export interface AvatarProps {
  id: string;
  status: Status;
  size?: number;
  /** Body picture to wear, e.g. a crew member's. Otherwise one is picked from `id`. */
  body?: string | null;
  avoid?: readonly string[];
}

export function Avatar({ id, status, size = 32, body: wear, avoid }: AvatarProps) {
  const small = size < 24;
  // Set once the status changes in front of the user, so finishing or failing plays its reaction
  // then and not on every bot when the list first draws.
  const [seen, setSeen] = useState({ status, changed: false });
  if (seen.status !== status) setSeen({ status, changed: true });
  const t = look(id, avoid);
  const body = BODIES.find((b) => b.name === wear) ?? BODIES[t.body];
  const cx = body.x * 32;
  const ey = body.y * 32;
  const signal = status === "working" || status === "waiting" || status === "error";
  const line = LINE[status];
  // Small bots get still, slightly bigger eyes.
  const k = small ? body.s * 1.15 : body.s;
  const at = (s: number) => cx + s * EYE_X * body.s;
  const pill = (s: number) => ({ x: at(s) - (EYE_W * k) / 2, y: ey - (EYE_H * k) / 2, width: EYE_W * k, height: EYE_H * k, rx: (EYE_W * k) / 2 });
  const eyes = small ? (
    [-1, 1].map((s) =>
      line ? (
        <path key={s} className="bot-line" d={linePath(line, s, at(s), ey, k)} style={{ strokeWidth: 2.1 * k }} />
      ) : (
        <rect key={s} className="bot-ink bot-eye" {...pill(s)} style={{ transform: POSE[status] }} />
      ),
    )
  ) : (
    <g className="bot-eyes">
      <g className="bot-blink">
        {[-1, 1].map((s) => (
          <g key={s}>
            <g className="bot-eye" style={{ transform: POSE[status], opacity: line ? 0 : 1 }}>
              <rect className="bot-ink" {...pill(s)} />
              <circle className="bot-glint" cx={at(s) + 0.6 * k} cy={ey - 1.9 * k} r={0.85 * k} style={{ opacity: status === "waiting" ? 1 : 0 }} />
            </g>
            {LINES.map((l) => (
              <path key={l} className="bot-line" d={linePath(l, s, at(s), ey, k)} style={{ opacity: line === l ? 1 : 0, strokeWidth: 1.9 * k }} />
            ))}
          </g>
        ))}
      </g>
    </g>
  );
  return (
    <span
      className={`avatar ${small ? "avatar-sm " : ""}is-${status}${seen.changed ? " is-new" : ""}`}
      style={{ width: size, height: size, "--bot-delay": `-${t.delay}ms` } as CSSProperties}
      aria-hidden="true"
    >
      <span className="bot">
        <img className="bot-body" src={body.src} alt="" width={size} height={size} draggable={false} />
        <svg viewBox="0 0 32 32" width={size} height={size}>
          {eyes}
        </svg>
      </span>
      {signal && <span className={`badge badge-${status}`} />}
    </span>
  );
}
