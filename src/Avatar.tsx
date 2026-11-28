import type { CSSProperties } from "react";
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

// Heads in a 32-unit box, all resting on y=30 so the family lines up: round, a touch wide, a touch tall.
const HEADS = [
  { rx: 11.5, ry: 11.5 },
  { rx: 12.2, ry: 10.9 },
  { rx: 11, ry: 12 },
];
const ACCESSORIES = [
  "none",
  "antenna",
  "antennae",
  "ears",
  "cat",
  "sprout",
  "horns",
  "headphones",
  "stem",
  "beanie",
  "bow",
  "cowlick",
] as const;
type Accessory = (typeof ACCESSORIES)[number];
const COLORS = 8;
// Every bot has the same eyes; only the status changes them.
const EYE_X = 4.6;
const EYE_W = 4;
const EYE_H = 7;

/** The traits a session id picks. Exported for tests. */
export function look(id: string) {
  const r = rng(hash(id));
  const pick = (n: number) => Math.floor(r() * n);
  return {
    head: pick(HEADS.length),
    color: pick(COLORS) + 1,
    accessory: ACCESSORIES[pick(ACCESSORIES.length)],
    // Spreads blinks and bobs so a list of working bots doesn't move in step.
    delay: pick(6000),
  };
}

const mirror = (d: string) => d.replace(/(-?\d+(?:\.\d+)?) (-?\d+(?:\.\d+)?)/g, (_, x, y) => `${(32 - Number(x)).toFixed(2)} ${y}`);

/** Head pieces. `back` sits behind the head, `front` over it. t is the top of the head. */
function accessory(kind: Accessory, t: number, rx: number) {
  const f = (n: number) => n.toFixed(2);
  switch (kind) {
    case "antenna":
      return { back: <><path className="bot-wire" d={`M16 ${f(t + 1)}V${f(t - 2.8)}`} /><circle cx={16} cy={t - 4.2} r={1.7} /></> };
    case "antennae":
      return {
        back: (
          <>
            <path className="bot-wire" d={`M12.6 ${f(t + 1.6)}L10.9 ${f(t - 2.2)}M19.4 ${f(t + 1.6)}L21.1 ${f(t - 2.2)}`} />
            <circle cx={10.5} cy={t - 3.3} r={1.35} />
            <circle cx={21.5} cy={t - 3.3} r={1.35} />
          </>
        ),
      };
    case "ears":
      return { back: <><circle cx={16 - rx + 3} cy={t + 3} r={3.2} /><circle cx={16 + rx - 3} cy={t + 3} r={3.2} /></> };
    case "cat": {
      const d = `M6.6 ${f(t + 7)}L7.5 ${f(t - 0.4)}Q7.8 ${f(t - 1.9)} 9.1 ${f(t - 1.1)}L14 ${f(t + 2.2)}Z`;
      return { back: <><path d={d} /><path d={mirror(d)} /></> };
    }
    case "sprout":
      return {
        back: (
          <>
            <path className="bot-wire" d={`M16 ${f(t + 1)}V${f(t - 2.4)}`} />
            <path d={`M16 ${f(t - 2.4)}C15.4 ${f(t - 4.8)} 12.6 ${f(t - 5.4)} 11.4 ${f(t - 4.2)}C12.4 ${f(t - 2.4)} 14.6 ${f(t - 2)} 16 ${f(t - 2.4)}Z`} />
            <path d={`M16 ${f(t - 2.4)}C16.6 ${f(t - 4.8)} 19.4 ${f(t - 5.4)} 20.6 ${f(t - 4.2)}C19.6 ${f(t - 2.4)} 17.4 ${f(t - 2)} 16 ${f(t - 2.4)}Z`} />
          </>
        ),
      };
    case "horns": {
      const d = `M9.6 ${f(t + 3.4)}C8.6 ${f(t + 0.4)} 8.6 ${f(t - 1.6)} 9.4 ${f(t - 2.2)}C10.4 ${f(t - 1.4)} 12.4 ${f(t - 0.2)} 13.6 ${f(t + 1.2)}Z`;
      return { back: <><path d={d} /><path d={mirror(d)} /></> };
    }
    case "headphones": {
      const cy = t + 11;
      return {
        back: <path className="bot-band" d={`M${f(16 - rx - 0.4)} ${f(cy - 1)}A${f(rx + 0.4)} ${f(rx + 0.6)} 0 0 1 ${f(16 + rx + 0.4)} ${f(cy - 1)}`} />,
        front: (
          <>
            <rect x={16 - rx - 1.9} y={cy - 2.6} width={3.8} height={6.4} rx={1.9} />
            <rect x={16 + rx - 1.9} y={cy - 2.6} width={3.8} height={6.4} rx={1.9} />
          </>
        ),
      };
    }
    case "stem":
      return {
        back: (
          <>
            <path className="bot-band" d={`M15.8 ${f(t + 1)}V${f(t - 2.4)}`} />
            <path d={`M16.4 ${f(t - 1.6)}C17 ${f(t - 3.6)} 19.4 ${f(t - 4)} 20.6 ${f(t - 3)}C19.6 ${f(t - 1.4)} 17.6 ${f(t - 1)} 16.4 ${f(t - 1.6)}Z`} />
          </>
        ),
      };
    case "beanie":
      return {
        front: (
          <>
            <circle cx={16} cy={t - 1.4} r={1.8} />
            <path d={`M7 ${f(t + 4)}C7 ${f(t - 1.6)} 25 ${f(t - 1.6)} 25 ${f(t + 4)}Z`} />
            <rect x={5.9} y={t + 3} width={20.2} height={3.2} rx={1.6} />
          </>
        ),
      };
    case "bow":
      return {
        front: (
          <>
            <path d={`M21.6 ${f(t + 2.4)}L18.4 ${f(t + 0.2)}Q17.6 ${f(t + 2.4)} 18.4 ${f(t + 4.6)}Z`} />
            <path d={`M21.6 ${f(t + 2.4)}L24.8 ${f(t + 0.2)}Q25.6 ${f(t + 2.4)} 24.8 ${f(t + 4.6)}Z`} />
            <circle cx={21.6} cy={t + 2.4} r={1.2} />
          </>
        ),
      };
    case "cowlick":
      return { back: <path className="bot-band" d={`M15.4 ${f(t + 1)}C14.8 ${f(t - 2.4)} 18.8 ${f(t - 3.8)} 20.2 ${f(t - 1.8)}`} /> };
    default:
      return {};
  }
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

export function Avatar({ id, account, status, size = 32 }: { id: string; account: string | null; status: Status; size?: number }) {
  const small = size < 24;
  const t = look(id);
  const { rx, ry } = HEADS[t.head];
  const cy = 30 - ry;
  const ey = cy + 1.6;
  const signal = status === "working" || status === "waiting" || status === "error";
  const acc = small ? {} : accessory(t.accessory, cy - ry, rx);
  const pose = EYES[status];
  const eyes = small ? (
    [-1, 1].map((s) => <rect key={s} className="bot-ink" x={16 + s * EYE_X - 1.9} y={ey - 2.5} width={3.8} height={5} rx={1.9} />)
  ) : (
    <g className="bot-eyes">
      <g className="bot-blink">
        {[-1, 1].map((s) => (
          <g key={s}>
            <rect
              className="bot-ink bot-eye"
              x={16 + s * EYE_X - EYE_W / 2}
              y={ey - EYE_H / 2}
              width={EYE_W}
              height={EYE_H}
              rx={EYE_W / 2}
              style={{ transform: s < 0 ? pose.left : pose.right, opacity: pose.arc ? 0 : 1 }}
            />
            <path
              className="bot-smile"
              d={`M${16 + s * EYE_X - 2.1} ${ey + 0.8}q2.1 -3.6 4.2 0`}
              style={{ opacity: pose.arc ? 1 : 0 }}
            />
          </g>
        ))}
      </g>
    </g>
  );
  return (
    <span
      className={`avatar ${small ? "avatar-sm " : ""}${accountClass(account)} is-${status}`}
      style={{ width: size, height: size, "--bot-fill": `var(--bot-${t.color})`, "--bot-delay": `-${t.delay}ms` } as CSSProperties}
      aria-hidden="true"
    >
      <svg viewBox={small ? "3.5 6 25 25" : "0 0 32 32"} width={size} height={size}>
        <g className="bot" strokeWidth={small ? 1.5 : 1.25}>
          {acc.back && <g className="bot-acc">{acc.back}</g>}
          <ellipse className="bot-head" cx={16} cy={cy} rx={rx} ry={ry} />
          {acc.front && <g className="bot-acc">{acc.front}</g>}
          {eyes}
        </g>
      </svg>
      {signal && <span className={`badge badge-${status}`} />}
    </span>
  );
}
