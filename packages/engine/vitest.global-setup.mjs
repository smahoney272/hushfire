// Before the tests run, says plainly when the WebAssembly engine is missing or out of date,
// rather than leaving the tests to fail with errors about missing properties. Shared by every
// test suite that runs the engine.
import { freshness } from "./freshness.mjs";

export default function setup() {
  const problem = freshness();
  if (!problem) return;
  const line = "!".repeat(Math.min(problem.message.length, 100));
  console.error(`\n${line}\n${problem.message}\n${line}\n`);
  // Without the engine every test that runs it fails, so stop before the noise.
  if (problem.kind === "missing") process.exit(1);
}
