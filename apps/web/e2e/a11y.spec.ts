import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { check } from "./check";

// ADR 0005: axe-core on every screen, in both themes, from desktop down to 320px reflow.
const routes = [
  "/",
  "/in-person",
  "/online",
  "/table/sample",
  "/settings",
  "/roles/werewolf",
  "/sign-in",
  "/account",
  "/report",
  "/safety",
  "/report/none",
  "/decision/none",
  "/moderation",
  "/moderation/none",
];
const themes = [
  { name: "night", colorScheme: "dark" },
  { name: "day", colorScheme: "light" },
] as const;
const widths = [1280, 390, 320];

for (const route of routes) {
  for (const theme of themes) {
    for (const width of widths) {
      test(`${route} has no axe violations in ${theme.name} at ${width}px`, async ({ page }) => {
        await page.emulateMedia({ colorScheme: theme.colorScheme });
        await page.setViewportSize({ width, height: 900 });
        await page.goto(route);
        await expect(page.locator("html")).toHaveAttribute("data-theme", theme.name);
        await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
        const results = await new AxeBuilder({ page })
          .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"])
          .analyze();
        expect(
          results.violations.map(
            (v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`,
          ),
        ).toEqual([]);
        // 1.4.10 reflow: nothing scrolls sideways.
        const overflow = await page.evaluate(
          () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
        );
        expect(overflow).toBeLessThanOrEqual(0);
      });
    }
  }
}

test("every screen turns round for a language written right to left", async ({ page }) => {
  test.setTimeout(120_000);
  await page.addInitScript(() => {
    new MutationObserver(() => {
      const { documentElement: html } = document;
      if (html.dir !== "rtl") html.dir = "rtl";
    }).observe(document, { childList: true, subtree: true });
  });
  for (const width of [1280, 320]) {
    await page.setViewportSize({ width, height: 900 });
    for (const route of routes) {
      await page.goto(route);
      await expect(page.locator("html")).toHaveAttribute("dir", "rtl");
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      const found = await page.evaluate(() => {
        const { scrollWidth, clientWidth } = document.documentElement;
        const { right } = document.querySelector("h1")!.getBoundingClientRect();
        const main = document.querySelector("main")!.getBoundingClientRect();
        return { sideways: scrollWidth > clientWidth, starts: main.right - right < main.width / 2 };
      });
      expect(found, `${route} at ${width}px`).toEqual({ sideways: false, starts: true });
    }
  }
  // A table stays the way round it is in the room.
  await page.goto("/table/sample");
  const lefts = () =>
    page
      .locator(".circle__seat, .around__seat")
      .evaluateAll((all) => all.map((seat) => seat.getBoundingClientRect().left));
  await page.setViewportSize({ width: 1280, height: 900 });
  const turned = await lefts();
  await page.evaluate(() => (document.documentElement.style.direction = "ltr"));
  const usual = await lefts();
  const order = (all: number[]) => all.map((x) => all.map((y) => Math.sign(Math.round(x - y))));
  const circle = usual.length - 3;
  expect(order(turned.slice(0, circle))).toEqual(order(usual.slice(0, circle)));
  expect(order(turned.slice(circle))).toEqual(order(usual.slice(circle)));
});

for (const theme of themes) {
  test(`every screen's words reach 7:1 in ${theme.name} when the device asks for more contrast`, async ({
    page,
  }) => {
    // Every screen in one go, which is slow on a busy machine.
    test.setTimeout(120_000);
    await page.emulateMedia({ colorScheme: theme.colorScheme, contrast: "more" });
    for (const route of routes) {
      await page.goto(route);
      await expect(page.locator("html")).toHaveAttribute("data-contrast", "high");
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      const results = await new AxeBuilder({ page }).withRules("color-contrast-enhanced").analyze();
      const found = results.violations.flatMap((v) => v.nodes.map((n) => n.target.join(" ")));
      expect(found, route).toEqual([]);
      expect(results.passes.flatMap((v) => v.nodes).length, route).toBeGreaterThan(3);
    }
  });
}

test("wider spacing fits every screen at 320px", async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 320, height: 900 });
  await page.goto("/settings");
  await page.getByRole("radio", { name: /^Wider/ }).check();
  for (const route of routes) {
    await page.goto(route);
    await expect(page.locator("html")).toHaveAttribute("data-spacing", "wide");
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(overflow, route).toBeLessThanOrEqual(0);
  }
});

for (const view of ["Circle", "Nearby"]) {
  test(`the ${view} view passes axe at 320px too, with a player pinned`, async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 900 });
    await page.goto("/table/sample");
    await page.getByRole("button", { name: /^Pin / }).click();
    await page.getByRole("button", { name: view }).click();
    await expect(page.getByRole("list", { name: "Pinned" })).toBeVisible();
    const results = await new AxeBuilder({ page }).analyze();
    expect(results.violations.map((v) => v.id)).toEqual([]);
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(overflow).toBeLessThanOrEqual(0);
  });
}

test("every target is at least 44 by 44 px", async ({ page }) => {
  for (const route of routes) {
    await page.goto(route);
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    const small = await page.evaluate(() =>
      [
        ...document.querySelectorAll(
          "main button, main a, main input, main textarea, header a, footer a",
        ),
      ]
        .map((el) => {
          const target = el instanceof HTMLInputElement ? (el.closest("label") ?? el) : el;
          const box = target.getBoundingClientRect();
          return {
            name: el.textContent.trim() || el.getAttribute("aria-label"),
            w: box.width,
            h: box.height,
          };
        })
        .filter((b) => b.w < 44 || b.h < 44),
    );
    expect(small, route).toEqual([]);
  }
});

test("on a phone, a player opens over the table and gives the focus back", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 700 });
  await page.goto("/table/sample");
  const theo = page.getByRole("button", { name: /^Theo/ });
  await theo.click();
  const sheet = page.getByRole("dialog", { name: "Theo" });
  await expect(sheet.getByRole("heading", { name: "Theo", exact: true })).toBeFocused();
  await check(page);
  // It leaves the top of the screen, and is all on it.
  const { y = 0, height = 0 } = (await sheet.boundingBox()) ?? {};
  expect(y).toBeGreaterThan(100);
  expect(y + height).toBeLessThanOrEqual(700);
  await page.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0);
  await expect(theo).toBeFocused();
});
