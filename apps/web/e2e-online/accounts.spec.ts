import { readFile } from "node:fs/promises";
import { expect } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person, withPasskeys } from "./people";
import { test } from "./test";

test("a passkey makes an account, then signs in to it with nothing typed", async ({ page }) => {
  await withPasskeys(page);
  await page.goto("/sign-in");
  await page.getByRole("button", { name: "Make an account with a passkey" }).click();
  await giveAge(page, 30);
  await expect(page.getByRole("heading", { level: 1, name: "Make your passkey" })).toBeFocused();
  await page.getByLabel("Passkey name").fill("Test laptop");
  await page.getByRole("button", { name: "Make the passkey" }).click();

  await expect(page.getByRole("heading", { level: 1, name: "Your account is made" })).toBeVisible();
  const codes = page.getByRole("region", { name: "Your new recovery codes" });
  await expect(codes.getByRole("listitem")).toHaveCount(10);
  await check(page);
  await page.getByRole("button", { name: "I've saved them" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "You're signed in" })).toBeVisible();

  await page.getByRole("link", { name: "Go to your account" }).click();
  await expect(page.getByText("Test laptop")).toBeVisible();
  await page.getByRole("button", { name: "Sign out on this device" }).click();
  await expect(page.getByRole("link", { name: "Sign in" }).first()).toBeVisible();

  await page.goto("/sign-in");
  await page.getByRole("button", { name: "Sign in with a passkey" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "You're signed in" })).toBeVisible();
});

test("a guest makes an account in the room, and takes their place on another device", async ({
  browser,
}) => {
  const nia = await person(browser, "/online");
  await giveAge(nia, 40);
  await nia.getByLabel("Your name").fill("Nia");
  await nia.getByRole("button", { name: "Open a room" }).click();
  const link = await nia.getByLabel("Invite link").inputValue();

  const ana = await person(browser, link);
  await withPasskeys(ana);
  await giveAge(ana, 30);
  await ana.getByLabel("Your name").fill("Ana");
  await ana.getByRole("button", { name: "Join" }).click();
  await expect(ana.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
  await check(ana);

  await ana.getByRole("button", { name: "Sign in or make an account" }).click();
  await ana.getByRole("button", { name: "Make an account with a passkey" }).click();
  await check(ana);
  await giveAge(ana, 30);
  await ana.getByRole("button", { name: "Make the passkey" }).click();
  await ana.getByRole("button", { name: "I've saved them" }).click();
  await expect(ana.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
  const place = ana.getByRole("region", { name: "Keep your place" });
  await expect(place.getByText(/This place belongs to your account/)).toBeVisible();
  await check(ana);

  // The account's data names the room, and says when they were born, which no screen does.
  await ana.getByRole("link", { name: "Account" }).click();
  await check(ana);
  const downloading = ana.waitForEvent("download");
  await ana.getByRole("button", { name: "Download my data" }).click();
  const file = await downloading;
  expect(file.suggestedFilename()).toMatch(/^my-data-.*\.json$/);
  const data = JSON.parse(await readFile(await file.path(), "utf8")) as {
    account: { born: { year: number } };
    rooms: { name: string; narrator: boolean }[];
  };
  expect(data.account.born.year).toBeGreaterThan(1900);
  expect(data.rooms).toMatchObject([{ name: "Ana", narrator: false }]);

  // Another device, signed in to the account: its cookies, and no key for the room.
  const context = await browser.newContext();
  await context.addCookies(await ana.context().cookies());
  const tablet = await context.newPage();
  await tablet.goto(link);
  await expect(tablet.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
  await expect(tablet.getByRole("listitem").filter({ hasText: "Ana · You" })).toBeVisible();
  expect(await tablet.evaluate(() => localStorage.getItem("hushfire.rooms.v1"))).toBeNull();
  // To the Narrator there's still one Ana.
  await expect(nia.getByRole("heading", { name: "1 player" })).toBeVisible();
});
