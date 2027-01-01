import { expect, test } from "@playwright/test";
import { check } from "./check";

test("the role sheet opens from the board's QR code address, and works offline", async ({
  page,
  context,
}) => {
  await page.goto("/in-person");
  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.reload();
  await context.setOffline(true);
  await page.goto("/roles/low-tide");
  await expect(page.getByRole("heading", { level: 1, name: "Role sheet: Low Tide" })).toBeVisible();
  await expect(page.getByRole("heading", { level: 2, name: "Night order" })).toBeVisible();
  await expect(
    page.getByRole("region", { name: "The first night" }).getByRole("listitem"),
  ).toHaveCount(7);
  await check(page);
  await context.setOffline(false);
});

test("the print layout shows the sheet alone", async ({ page }) => {
  await page.goto("/roles/werewolf");
  await expect(page.getByRole("heading", { level: 2, name: "Roles" })).toBeVisible();
  await page.getByRole("checkbox", { name: /Narrator's copy/ }).check();
  await page.emulateMedia({ media: "print" });
  await expect(page.getByRole("banner")).toBeHidden();
  await expect(page.getByRole("group", { name: "Printing" })).toBeHidden();
  await expect(page.getByText("Seer is asked: Choose someone to check").first()).toBeVisible();
});

test("role cards print alone, all the same size", async ({ page }) => {
  await page.goto("/roles/low-tide");
  await page.getByRole("checkbox", { name: /Role cards to cut out/ }).check();
  const cards = page.getByRole("region", { name: "Role cards" }).getByRole("listitem");
  await expect(cards.first()).toBeVisible();
  await check(page);
  await page.emulateMedia({ media: "print" });
  await expect(page.getByRole("heading", { level: 1 })).toBeHidden();
  const sizes = await cards.evaluateAll((all) =>
    all.map((card) => {
      const { width, height } = card.getBoundingClientRect();
      return `${Math.round(width)}x${Math.round(height)}`;
    }),
  );
  expect(sizes.length).toBeGreaterThan(5);
  expect(new Set(sizes).size).toBe(1);
});
