import AxeBuilder from "@axe-core/playwright";
import { expect, type Page } from "@playwright/test";
import type { SafetyPage } from "../src/safety/generated/protocol";
import { test } from "./test";

/** Passes axe, and nothing scrolls sideways, on a narrow phone. */
async function fitsAPhone(page: Page) {
  await page.setViewportSize({ width: 320, height: 900 });
  const results = await new AxeBuilder({ page }).analyze();
  expect(results.violations.map((v) => v.id)).toEqual([]);
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);
}

test("anyone can read the safety settings, from any page and by keyboard", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("link", { name: "Safety settings" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { level: 1, name: "Safety settings" })).toBeFocused();
  // What the server says is in force.
  await expect(page.getByText(/^Nothing\. This site uses/)).toBeVisible();
  await expect(page.getByText(/^13\. Everyone gives/)).toBeVisible();
  await fitsAPhone(page);
});

test("what's different stands out, and still fits a phone", async ({ page }) => {
  await page.route("/api/safety", async (route) => {
    const answer = (await (await route.fetch()).json()) as SafetyPage;
    answer.settings.minimum_age = 16;
    answer.settings.direct_messages = "everyone";
    answer.departures = [
      { setting: "minimum_age", direction: "stricter" },
      { setting: "direct_messages", direction: "looser" },
    ];
    await route.fulfill({ json: answer });
  });
  await page.goto("/safety");
  await expect(page.getByText("Looser than recommended")).toBeVisible();
  await expect(page.getByText("Stricter than recommended")).toBeVisible();
  await fitsAPhone(page);
});
