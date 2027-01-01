import { expect, it } from "vitest";
import { countriesIn, countryIn } from "./countries";

it("lists every country once, by its name in the language", () => {
  const all = countriesIn("en");
  expect(all).toHaveLength(249);
  expect(new Set(all.map(({ code }) => code)).size).toBe(249);
  // A code the browser has no name for would be listed as itself.
  expect(all.filter(({ code, name }) => code === name)).toEqual([]);
  expect(all[0]?.name).toBe("Afghanistan");
  expect(countryIn("de", "GB")).toBe("Vereinigtes Königreich");
});
