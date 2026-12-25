// Avatar bodies: blank-faced pictures in src/assets/avatars (how they were made: docs/avatars.md).
// Each body places its own eyes: x, y are the point between the eyes as a fraction of the
// square picture, s scales the eyes and their spacing.
const files = import.meta.glob<string>("./assets/avatars/*.png", { eager: true, import: "default" });

const FACES: Record<string, [x: number, y: number, s: number]> = {
  acorn: [0.5, 0.66, 1.05],
  axolotl: [0.5, 0.6, 1.05],
  bat: [0.5, 0.68, 0.9],
  bean: [0.45, 0.62, 0.9],
  bear: [0.5, 0.6, 1.1],
  blob: [0.5, 0.56, 1.15],
  bunny: [0.5, 0.7, 0.95],
  cat: [0.5, 0.6, 1.05],
  chick: [0.5, 0.64, 0.95],
  cloud: [0.49, 0.68, 0.95],
  crab: [0.5, 0.72, 0.9],
  cupcake: [0.5, 0.79, 0.8],
  dino: [0.5, 0.6, 1.1],
  drop: [0.5, 0.68, 1],
  egg: [0.5, 0.6, 1.05],
  elephant: [0.5, 0.42, 0.9],
  fox: [0.5, 0.6, 1],
  ghost: [0.5, 0.52, 1.05],
  heart: [0.5, 0.5, 1],
  hedgehog: [0.5, 0.56, 0.9],
  jellyfish: [0.5, 0.33, 0.9],
  koala: [0.5, 0.64, 1],
  mochi: [0.49, 0.66, 0.95],
  moon: [0.29, 0.71, 0.75],
  mushroom: [0.5, 0.78, 0.85],
  octopus: [0.5, 0.45, 1.05],
  penguin: [0.5, 0.45, 0.95],
  planet: [0.5, 0.5, 1],
  pudding: [0.5, 0.64, 1],
  puppy: [0.5, 0.58, 1],
  riceball: [0.5, 0.64, 1.05],
  sheep: [0.5, 0.53, 0.75],
  snail: [0.25, 0.42, 0.7],
  star: [0.5, 0.58, 0.9],
  tadpole: [0.4, 0.42, 1],
  whale: [0.3, 0.64, 0.9],
};

export type Body = { name: string; src: string; x: number; y: number; s: number };

export const BODIES: Body[] = Object.entries(FACES).map(([name, [x, y, s]]) => ({
  name,
  src: files[`./assets/avatars/${name}.png`],
  x,
  y,
  s,
}));
