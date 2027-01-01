import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { expect, test } from "@playwright/test";
import { check } from "./check";

/** An email as the server writes it, which its own tests keep up to date. */
const kept = resolve(
  import.meta.dirname,
  "../../../crates/hushfire-server/tests/mail/sign-in.html",
);

test("an email from the instance is accessible, and loads nothing", async ({ page }) => {
  const asked: string[] = [];
  page.on("request", (request) => asked.push(request.url()));
  for (const width of [320, 1280]) {
    await page.setViewportSize({ width, height: 800 });
    await page.setContent(await readFile(kept, "utf8"));
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(/^Your code for/);
    await expect(page.getByRole("link", { name: "Sign in" })).toBeVisible();
    await check(page);
  }
  expect(asked).toEqual([]);
});
