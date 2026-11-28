// Avatar bodies: blank-faced pictures in src/assets/avatars (how they were made: docs/avatars.md).
// Each body places its own eyes: x, y are the point between the eyes as a fraction of the
// square picture, s scales the eyes and their spacing.
const files = import.meta.glob<string>("./assets/avatars/*.png", { eager: true, import: "default" });

const FACES: Record<string, [x: number, y: number, s: number]> = {
  acorn: [0.493, 0.6, 1.1],
  bat: [0.5, 0.667, 0.85],
  bean: [0.5, 0.6, 0.9],
  bear: [0.493, 0.58, 1.1],
  blob: [0.493, 0.54, 1.15],
  bunny: [0.493, 0.68, 0.9],
  cat: [0.493, 0.65, 0.9],
  chick: [0.493, 0.66, 0.95],
  cloud: [0.493, 0.57, 1],
  dino: [0.493, 0.58, 1.1],
  drop: [0.493, 0.64, 1],
  egg: [0.493, 0.6, 1],
  ghost: [0.493, 0.55, 1],
  heart: [0.5, 0.5, 1],
  jellyfish: [0.472, 0.36, 0.85],
  koala: [0.493, 0.6, 1],
  mochi: [0.493, 0.65, 0.9],
  mushroom: [0.493, 0.76, 0.85],
  octopus: [0.493, 0.45, 1],
  pudding: [0.5, 0.64, 1],
  puppy: [0.493, 0.6, 1],
  riceball: [0.493, 0.62, 1.05],
  star: [0.493, 0.56, 0.85],
  tadpole: [0.403, 0.6, 1],
};

export type Body = { name: string; src: string; x: number; y: number; s: number };

export const BODIES: Body[] = Object.entries(FACES).map(([name, [x, y, s]]) => ({
  name,
  src: files[`./assets/avatars/${name}.png`],
  x,
  y,
  s,
}));
