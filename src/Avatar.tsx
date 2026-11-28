import type { CSSProperties, ReactNode } from "react";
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

const ellipse = (cx: number, cy: number, rx: number, ry: number) =>
  `M${cx - rx} ${cy}a${rx} ${ry} 0 1 0 ${2 * rx} 0a${rx} ${ry} 0 1 0 ${-2 * rx} 0Z`;
const rrect = (x: number, y: number, w: number, h: number, r: number) =>
  `M${x + r} ${y}h${w - 2 * r}a${r} ${r} 0 0 1 ${r} ${r}v${h - 2 * r}a${r} ${r} 0 0 1 ${-r} ${r}h${-(w - 2 * r)}a${r} ${r} 0 0 1 ${-r} ${-r}v${-(h - 2 * r)}a${r} ${r} 0 0 1 ${r} ${-r}Z`;

// Bodies in a 32-unit box, all ending near y=30.5. `top` is where head pieces attach.
const BODIES = [
  { d: ellipse(16, 19.5, 11, 11), top: 8.5 }, // round
  { d: ellipse(16, 21, 12.5, 9.5), top: 11.5 }, // wide
  { d: rrect(6, 8.5, 20, 22, 10), top: 8.5 }, // capsule
  { d: rrect(4.5, 9.5, 23, 21, 8.5), top: 9.5 }, // soft square
  { d: "M16 8.5C22.5 8.5 27 16 27 22C27 27.5 22 30.5 16 30.5C10 30.5 5 27.5 5 22C5 16 9.5 8.5 16 8.5Z", top: 8.5 }, // egg
  { d: "M16 9.5C23.5 9.5 27.5 15 27.5 22C27.5 28 25.5 30.5 21 30.5H11C6.5 30.5 4.5 28 4.5 22C4.5 15 8.5 9.5 16 9.5Z", top: 9.5 }, // gumdrop
];
const HATS = ["none", "antenna", "antennae", "ears", "cat", "sprout"] as const;
const MOUTHS = ["none", "smile", "o", "flat"] as const;
const GAPS = [3.8, 4.6, 5.4];
const EYES = [1.7, 1.85, 2];
const COLORS = 8;

/** The traits a session id picks. Exported for tests. */
export function look(id: string) {
  const r = rng(hash(id));
  const pick = (n: number) => Math.floor(r() * n);
  return {
    body: pick(BODIES.length),
    color: pick(COLORS) + 1,
    hat: HATS[pick(HATS.length)],
    gap: pick(GAPS.length),
    eye: pick(EYES.length),
    mouth: MOUTHS[pick(MOUTHS.length)],
    blush: r() < 0.5,
    // Spreads blinks and bobs so a list of working bots doesn't move in step.
    delay: pick(4000),
  };
}

function hat(kind: (typeof HATS)[number], t: number) {
  switch (kind) {
    case "antenna":
      return (
        <>
          <path d={`M16 ${t + 1}V${t - 3.2}`} />
          <circle cx={16} cy={t - 4.6} r={1.9} />
        </>
      );
    case "antennae":
      return (
        <>
          <path d={`M13 ${t + 1.5}L11 ${t - 2.6}M19 ${t + 1.5}L21 ${t - 2.6}`} />
          <circle cx={10.5} cy={t - 3.8} r={1.5} />
          <circle cx={21.5} cy={t - 3.8} r={1.5} />
        </>
      );
    case "ears":
      return (
        <>
          <circle cx={8.6} cy={t + 2.6} r={3.4} />
          <circle cx={23.4} cy={t + 2.6} r={3.4} />
        </>
      );
    case "cat":
      return (
        <path
          d={`M6.8 ${t + 6}L7.6 ${t - 1.2}Q7.9 ${t - 2.6} 9.1 ${t - 1.8}L14 ${t + 1.6}ZM25.2 ${t + 6}L24.4 ${t - 1.2}Q24.1 ${t - 2.6} 22.9 ${t - 1.8}L18 ${t + 1.6}Z`}
        />
      );
    case "sprout":
      return (
        <>
          <path d={`M16 ${t + 1}V${t - 2.6}`} />
          <path d={`M16 ${t - 2.6}C15.4 ${t - 5} 12.6 ${t - 5.6} 11.4 ${t - 4.4}C12.4 ${t - 2.6} 14.6 ${t - 2.2} 16 ${t - 2.6}Z`} />
          <path d={`M16 ${t - 2.6}C16.6 ${t - 5} 19.4 ${t - 5.6} 20.6 ${t - 4.4}C19.6 ${t - 2.6} 17.4 ${t - 2.2} 16 ${t - 2.6}Z`} />
        </>
      );
    default:
      return null;
  }
}

/** One eye. The status sets the expression; the id only sets its size and spacing. */
function eye(status: Status, x: number, y: number, r: number, left: boolean) {
  switch (status) {
    case "working": // wide awake: tall eyes
      return <ellipse className="bot-ink" cx={x} cy={y} rx={r * 0.85} ry={r * 1.3} />;
    case "waiting": // big, looking up at you
      return (
        <>
          <circle className="bot-ink" cx={x} cy={y - 0.9} r={r * 1.3} />
          <circle className="bot-shine" cx={x + r * 0.45} cy={y - 0.9 - r * 0.5} r={r * 0.5} />
        </>
      );
    case "error": // dazed: hollow, uneven eyes
      return <circle className="bot-line" cx={x} cy={y} r={left ? r * 1.05 : r * 0.75} />;
    case "done": // smiling eyes
      return <path className="bot-line" d={`M${x - r} ${y + 0.7}a${r} ${r} 0 0 1 ${2 * r} 0`} />;
    case "idle": // sleepy
      return <path className="bot-line" d={`M${x - r} ${y + 0.4}h${2 * r}`} />;
    default: // plain, small dots
      return <circle className="bot-ink" cx={x} cy={y} r={r * 0.8} />;
  }
}

function mouth(kind: (typeof MOUTHS)[number], status: Status, y: number): ReactNode {
  if (status === "error") return <path className="bot-line" d={`M14 ${y}q1 -1 2 0t2 0`} />;
  if (kind === "smile") return <path className="bot-line" d={`M14.6 ${y - 0.4}q1.4 1.5 2.8 0`} />;
  if (kind === "o") return <circle className="bot-ink" cx={16} cy={y} r={0.9} />;
  if (kind === "flat") return <path className="bot-line" d={`M15 ${y}h2`} />;
  return null;
}

export function Avatar({ id, account, status, size = 32 }: { id: string; account: string | null; status: Status; size?: number }) {
  const small = size < 24;
  const t = look(id);
  const body = BODIES[t.body];
  const fy = (body.top + 30.5) / 2 + 0.8;
  const gap = GAPS[t.gap];
  const signal = status === "working" || status === "waiting" || status === "error";
  // Small bots drop their head pieces, so the view crops to the body alone.
  const view = small ? "3 7 26 25" : "0 0 32 32";
  const eyeR = small ? 2.3 : EYES[t.eye];
  const face = small ? (
    [-1, 1].map((s) => <circle key={s} className="bot-ink" cx={16 + s * gap} cy={fy} r={eyeR} />)
  ) : (
    <>
      {t.blush && (
        <g className="bot-blush">
          <ellipse cx={16 - gap - 2.6} cy={fy + 2.4} rx={1.6} ry={1} />
          <ellipse cx={16 + gap + 2.6} cy={fy + 2.4} rx={1.6} ry={1} />
        </g>
      )}
      <g className="bot-eyes">
        {eye(status, 16 - gap, fy, eyeR, true)}
        {eye(status, 16 + gap, fy, eyeR, false)}
      </g>
      {mouth(t.mouth, status, fy + 3.6)}
    </>
  );
  return (
    <span
      className={`avatar ${small ? "avatar-sm " : ""}${accountClass(account)} is-${status}`}
      style={{ width: size, height: size, "--bot-fill": `var(--bot-${t.color})`, "--bot-delay": `-${t.delay}ms` } as CSSProperties}
      aria-hidden="true"
    >
      <svg viewBox={view} width={size} height={size}>
        <g className="bot" strokeWidth={small ? 1.9 : 1.6}>
          {!small && <g className="bot-hat">{hat(t.hat, body.top)}</g>}
          <path className="bot-body" d={body.d} />
          {face}
        </g>
      </svg>
      {signal && <span className={`badge badge-${status}`} />}
    </span>
  );
}
