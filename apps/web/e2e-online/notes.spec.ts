import { expect, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { deal, seated } from "./table";
import { test } from "./test";

test("a player's notes stay on their own device", async ({ browser }) => {
  const { narrator, players } = await seated(browser);
  const [ana, ben] = players as [Page, Page];
  await deal(narrator, players);
  // A night choice can have a button with someone's name too.
  const seat = (page: Page, name: RegExp) =>
    page.getByRole("list", { name: /clockwise from you/ }).getByRole("button", { name });
  await seat(ana, /^Ben/).press("Enter");
  await ana.getByLabel("What you think they are").selectOption("Seer");
  await ana.getByLabel("Notes", { exact: true }).fill("Said so on the first night");
  await expect(seat(ana, /^Ben.*you suspect: Seer/)).toBeVisible();
  await check(ana);

  await ana.reload();
  await seat(ana, /^Ben.*you suspect: Seer/).click();
  await expect(ana.getByLabel("Notes", { exact: true })).toHaveValue("Said so on the first night");
  for (const page of [narrator, ben]) await expect(page.getByText(/you suspect/)).toHaveCount(0);
});
