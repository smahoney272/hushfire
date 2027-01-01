import { colorTokenNames, shadowTokenNames } from "@hushfire/ui";
import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { expect, it } from "vitest";

const root = resolve(import.meta.dirname, "../../../..");

function read(folder: string, ending: RegExp): { file: string; text: string }[] {
  return readdirSync(join(root, folder), { recursive: true, encoding: "utf8" })
    .filter((file) => ending.test(file))
    .map((file) => ({ file, text: readFileSync(join(root, folder, file), "utf8") }));
}

// A browser drops a whole declaration that names an unknown value, without a word.
it("uses only values that exist", { timeout: 30_000 }, () => {
  const styles = [...read("apps/web/src", /\.css$/), ...read("packages/ui/src", /\.css$/)];
  const known = new Set<string>([...colorTokenNames, ...shadowTokenNames].map((n) => `--${n}`));
  for (const { text } of [...styles, ...read("apps/web/src", /(?<!\.test)\.tsx$/)]) {
    for (const [, name = ""] of text.matchAll(/(--[\w-]+)"?\]?\s*:/g)) known.add(name);
  }
  const unknown = styles.flatMap(({ file, text }) =>
    [...text.matchAll(/var\((--[\w-]+)\)/g)]
      .filter(([, name = ""]) => !known.has(name))
      .map(([, name = ""]) => `${file}: ${name}`),
  );
  expect(unknown).toEqual([]);
});
