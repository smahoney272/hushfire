import { expect, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { giveAge, withPasskeys } from "./people";
import { setupCode } from "./server";
import { test } from "./test";

async function check(page: Page) {
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  const wide = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(wide).toBe(0);
}

// Every other online test waits for this one, which opens the instance they use.
test("a new instance is closed until its operator sets it up", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  await withPasskeys(page);
  const progress = await page.request.get("/api/setup");
  const { open } = (await progress.json()) as { open: boolean };
  test.skip(open, "this database's instance is set up already");

  // Nobody can make an account yet.
  await page.goto("/sign-in");
  await expect(page.getByText(/isn't open yet/)).toBeVisible();
  await page.getByRole("button", { name: "Make an account with a passkey" }).click();
  await giveAge(page, 30);
  await expect(page.getByRole("alert")).toContainText("isn't open yet");

  await page.getByRole("link", { name: "Set it up" }).click();
  await page.getByLabel("Setup code").fill(await setupCode());
  await check(page);
  await page.getByRole("button", { name: "Continue" }).click();
  await page.getByRole("button", { name: "Make an account or sign in" }).click();
  await page.getByRole("button", { name: "Make an account with a passkey" }).click();
  await giveAge(page, 30);
  await page.getByRole("button", { name: "Make the passkey" }).click();
  await page.getByRole("button", { name: "I've saved them" }).click();
  await check(page);
  await page.getByRole("button", { name: "Make me the operator" }).click();

  await expect(page.getByRole("heading", { level: 1, name: "Before you open" })).toBeVisible();
  await check(page);
  await page.getByRole("button", { name: "Open Lantern Club" }).press("Enter");
  await expect(page.getByRole("heading", { level: 1, name: /is open$/ })).toBeFocused();
  await check(page);
  await page.getByRole("main").getByRole("link", { name: "Moderation" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Moderation" })).toBeVisible();
  await expect(page.getByText(/isn't open yet/)).toHaveCount(0);
});
