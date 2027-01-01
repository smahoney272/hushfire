import { describe, expect, it } from "vitest";
import { contrastRatio, highContrast, parseHex, type Rgb } from "./contrast";
import { hearthlight, themeIds, type ColorToken } from "./tokens";
import { deficiencies, difference, simulate } from "./vision";

const hex = (value: string): Rgb => {
  const rgb = parseHex(value);
  if (!rgb) throw new Error(`${value} isn't a colour`);
  return rgb;
};

it("leaves greys alone, and measures from the same to opposite", () => {
  for (const deficiency of deficiencies)
    for (const grey of ["#000000", "#808080", "#FFFFFF"])
      expect(difference(hex(grey), simulate(hex(grey), deficiency))).toBeLessThan(0.01);
  expect(difference(hex("#FFFFFF"), hex("#000000"))).toBeCloseTo(1, 2);
});

it("mixes up red and green, but not for someone missing blue", () => {
  // As light as each other.
  const [red, green] = [hex("#C8553D"), hex("#6B8E23")];
  const apart = (kind: (typeof deficiencies)[number]) =>
    difference(simulate(red, kind), simulate(green, kind));
  expect(apart("deuteranopia")).toBeLessThan(apart("tritanopia") / 2);
});

const themes = themeIds.flatMap((id) => [
  { name: id, colors: hearthlight[id].colors },
  { name: `${id} in high contrast`, colors: highContrast(hearthlight[id]).colors },
]);

describe.each(themes)("the $name theme", ({ colors }) => {
  it.each(deficiencies)("tells a game's sides apart with %s", (deficiency) => {
    const see = (name: ColorToken) => simulate(hex(colors[name]), deficiency);
    const sides = ["faction-town", "faction-shadow", "faction-wild"] as const;
    for (const [at, side] of sides.entries())
      for (const other of sides.slice(at + 1))
        expect(difference(see(side), see(other)), `${side} and ${other}`).toBeGreaterThan(0.08);
  });

  it.each(deficiencies)("can still be read with %s", (deficiency) => {
    const see = (name: ColorToken) => simulate(hex(colors[name]), deficiency);
    // The contrast rules are for full sight. This is a check that nothing falls far below them.
    const read = ["text", "text-muted", "ember", "danger", "faction-shadow"] as const;
    for (const name of read)
      expect(contrastRatio(see(name), see("surface")), name).toBeGreaterThan(4);
  });
});
