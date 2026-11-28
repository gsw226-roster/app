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

type EyeLook = { left: string; right: string; arc?: boolean };
/** Each status is a pose of the same capsule eyes, so the change can ease between them. */
const EYES: Record<Status, EyeLook> = {
  working: { left: "scale(1, 1.08)", right: "scale(1, 1.08)" },
  waiting: { left: "translate(0px, -2.4px) scale(1.22)", right: "translate(0px, -2.4px) scale(1.22)" },
  error: { left: "translate(0px, 0.6px) scale(0.85, 0.62)", right: "translate(0px, 1.2px) scale(0.85, 0.34)" },
  done: { left: "translate(0px, -0.6px) scale(1, 0.3)", right: "translate(0px, -0.6px) scale(1, 0.3)", arc: true },
  idle: { left: "translate(0px, 1.1px) scale(1.1, 0.34)", right: "translate(0px, 1.1px) scale(1.1, 0.34)" },
  unknown: { left: "scale(0.88, 0.8)", right: "scale(0.88, 0.8)" },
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
  const t = look(id, avoid);
  const body = BODIES.find((b) => b.name === wear) ?? BODIES[t.body];
  const cx = body.x * 32;
  const ey = body.y * 32;
  const signal = status === "working" || status === "waiting" || status === "error";
  const pose = EYES[status];
  const k = body.s;
  const eyes = small ? (
    [-1, 1].map((s) => <rect key={s} className="bot-ink" x={cx + s * EYE_X * k - 2.4 * k} y={ey - 3 * k} width={4.8 * k} height={6 * k} rx={2.4 * k} />)
  ) : (
    <g className="bot-eyes">
      <g className="bot-blink">
        {[-1, 1].map((s) => (
          <g key={s}>
            <rect
              className="bot-ink bot-eye"
              x={cx + s * EYE_X * k - (EYE_W * k) / 2}
              y={ey - (EYE_H * k) / 2}
              width={EYE_W * k}
              height={EYE_H * k}
              rx={(EYE_W * k) / 2}
              style={{ transform: s < 0 ? pose.left : pose.right, opacity: pose.arc ? 0 : 1 }}
            />
            <path
              className="bot-smile"
              d={`M${cx + s * EYE_X * k - 2.1 * k} ${ey + 0.8 * k}q${2.1 * k} ${-3.6 * k} ${4.2 * k} 0`}
              style={{ opacity: pose.arc ? 1 : 0, strokeWidth: 1.9 * k }}
            />
          </g>
        ))}
      </g>
    </g>
  );
  return (
    <span
      className={`avatar ${small ? "avatar-sm " : ""}is-${status}`}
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
