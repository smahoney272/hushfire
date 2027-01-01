/** Test helpers shared by Hushfire client packages. Not for production code. */
import axe from "axe-core";

/**
 * Runs axe-core on a rendered element and returns the violations, as `rule: target` lines so a
 * failure says what to fix. Colour contrast can't be measured in jsdom, so it is checked on the
 * tokens (contrast.test.ts) and in the browser (Playwright) instead.
 */
export async function axeViolations(element: Element): Promise<string[]> {
  const results = await axe.run(element, {
    rules: { "color-contrast": { enabled: false } },
  });
  return results.violations.flatMap((v) =>
    v.nodes.map((n) => `${v.id}: ${n.target.join(" ")} (${v.help})`),
  );
}

/**
 * Matches an accessible name, allowing for jsdom dropping the space after a visually hidden
 * comma (browsers keep it). Use it as Testing Library's `name` option.
 */
export function accessibleName(expected: string): RegExp {
  const escaped = expected.replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/, /g, ",\\s?");
  return new RegExp(`^${escaped}$`);
}
