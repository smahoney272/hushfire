// Writes the generated TypeScript with the generators `pnpm check` built along with the tests, so
// Cargo doesn't build the games and the server again with other features. By hand, use the
// `cargo run --example` commands in AGENTS.md.
//
//   node scripts/write-types.mjs <the stdout of cargo test --no-run --message-format=json>
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";

// The examples that write types. Their names differ because Cargo puts every example in one folder,
// where two of the same name overwrite each other.
const GENERATORS = ["typescript", "protocol-typescript"];

const [log] = process.argv.slice(2);
const generators = readFileSync(log, "utf8")
  .split(/\r?\n/)
  .filter((line) => line.startsWith("{") && line.includes('"compiler-artifact"'))
  .map((line) => JSON.parse(line))
  .filter(
    ({ target, executable }) =>
      GENERATORS.includes(target.name) && target.kind.includes("example") && executable,
  )
  .map(({ executable }) => executable);

if (generators.length === 0) {
  console.error(`${log} lists no TypeScript generator.`);
  process.exit(1);
}
if (new Set(generators).size !== generators.length) {
  console.error("Two TypeScript generators have the same name, so one overwrote the other.");
  process.exit(1);
}
for (const generator of generators) {
  console.log(generator);
  const { status, error } = spawnSync(generator, { stdio: "inherit" });
  if (error) console.error(error.message);
  if (status !== 0) process.exit(1);
}
