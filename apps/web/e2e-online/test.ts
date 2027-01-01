import { test as base } from "@playwright/test";

/**
 * A test whose browser windows close when it ends. Playwright closes only the one it opened itself, and these open
 * up to six each: left open, they added up until the computer ran out of memory.
 */
export const test = base.extend<{ closes: undefined }>({
  closes: [
    async ({ browser }, use) => {
      await use(undefined);
      await Promise.all(browser.contexts().map((context) => context.close()));
    },
    { auto: true },
  ],
});
