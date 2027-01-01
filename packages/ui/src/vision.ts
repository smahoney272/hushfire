/**
 * What colours look like to someone with a colour-vision deficiency (ADR 0005), for checking that the sides and
 * states a game colours can still be told apart. Colour is never the only sign of anything.
 */
import { linear, type Rgb } from "./contrast";

/** The three kinds of missing cone: red, green and blue. */
export type Deficiency = "protanopia" | "deuteranopia" | "tritanopia";

type Matrix = readonly [Rgb, Rgb, Rgb];

/**
 * How each kind mixes linear red, green and blue: Machado, Oliveira and Fernandes, "A Physiologically-based Model for
 * Simulation of Color Vision Deficiency" (2009), at full severity.
 */
const mixes: Readonly<Record<Deficiency, Matrix>> = {
  protanopia: [
    { r: 0.152286, g: 1.052583, b: -0.204868 },
    { r: 0.114503, g: 0.786281, b: 0.099216 },
    { r: -0.003882, g: -0.048116, b: 1.051998 },
  ],
  deuteranopia: [
    { r: 0.367322, g: 0.860646, b: -0.227968 },
    { r: 0.280085, g: 0.672501, b: 0.047413 },
    { r: -0.01182, g: 0.04294, b: 0.968881 },
  ],
  tritanopia: [
    { r: 1.255528, g: -0.076749, b: -0.178779 },
    { r: -0.078411, g: 0.930809, b: 0.147602 },
    { r: 0.004733, g: 0.691367, b: 0.3039 },
  ],
};

/** Every kind, in the order they're checked. */
export const deficiencies = Object.keys(mixes) as Deficiency[];

const encode = (channel: number): number => {
  const c = Math.min(1, Math.max(0, channel));
  return 255 * (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);
};

/** A colour as someone with this deficiency sees it. */
export function simulate({ r, g, b }: Rgb, deficiency: Deficiency): Rgb {
  const [red, green, blue] = [linear(r), linear(g), linear(b)];
  const mix = (by: Rgb) => encode(by.r * red + by.g * green + by.b * blue);
  const [toRed, toGreen, toBlue] = mixes[deficiency];
  return { r: mix(toRed), g: mix(toGreen), b: mix(toBlue) };
}

/** A colour in Oklab, where distances are close to how different colours look. */
function oklab({ r, g, b }: Rgb): readonly [number, number, number] {
  const [red, green, blue] = [linear(r), linear(g), linear(b)];
  const long = Math.cbrt(0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue);
  const middle = Math.cbrt(0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue);
  const short = Math.cbrt(0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue);
  return [
    0.2104542553 * long + 0.793617785 * middle - 0.0040720468 * short,
    1.9779984951 * long - 2.428592205 * middle + 0.4505937099 * short,
    0.0259040371 * long + 0.7827717662 * middle - 0.808675766 * short,
  ];
}

/** How different two colours look, from 0 for the same to 1 for black and white. About 0.02 can just be seen. */
export function difference(a: Rgb, b: Rgb): number {
  const [one, other] = [oklab(a), oklab(b)];
  return Math.hypot(one[0] - other[0], one[1] - other[1], one[2] - other[2]);
}
