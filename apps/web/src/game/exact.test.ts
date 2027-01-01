import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { expect, it } from "vitest";
import en from "../i18n/locales/en.json";

const source = resolve(import.meta.dirname, "../../../../crates/hushfire-games/src/exact");

/** Every sentence the rules can say, with its gaps: `say!("kill", "target": …)` in the Rust. */
function said(): Map<string, Set<string>> {
  const found = new Map<string, Set<string>>();
  for (const file of readdirSync(source)) {
    const rust = readFileSync(resolve(source, file), "utf8");
    for (const start of rust.matchAll(/say!\(\s*"([a-z-]+)"/g)) {
      const gaps = found.get(start[1] ?? "") ?? new Set();
      let depth = 1;
      for (let at = start.index + start[0].length; depth > 0; at += 1) {
        if (rust[at] === "(") depth += 1;
        if (rust[at] === ")") depth -= 1;
        const gap = depth === 1 ? /^"([a-z]+)": /.exec(rust.slice(at, at + 20))?.[1] : undefined;
        if (gap) gaps.add(gap);
      }
      found.set(start[1] ?? "", gaps);
    }
  }
  return found;
}

it("has a sentence for everything the rules can say, with nothing left out of it", () => {
  const sentences: Record<string, string> = en.exact;
  const used = new Set<string>();
  for (const [key, gaps] of said()) {
    const forms = sentences[key] === undefined ? [`${key}_one`, `${key}_other`] : [key];
    for (const form of forms) {
      used.add(form);
      const sentence = sentences[form] ?? "";
      const named = [...sentence.matchAll(/\{\{([a-zA-Z]+)\}\}/g)].map((match) => match[1]);
      const wanted = named.filter((gap) => gap !== "narratorWord").sort();
      expect(wanted, form).toEqual([...gaps].sort());
    }
  }
  expect(Object.keys(sentences).filter((key) => !used.has(key))).toEqual([]);
});
