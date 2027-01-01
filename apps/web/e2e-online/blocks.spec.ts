import { expect, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person, signUp } from "./people";
import { test } from "./test";

async function arrive(page: Page, url: string, name: string, go: string) {
  await page.goto(url);
  await giveAge(page, 30);
  await page.getByLabel("Your name").fill(name);
  await expect(page.getByText(/this place will belong to your account/)).toBeVisible();
  await page.getByRole("button", { name: go }).click();
}

const lobby = (page: Page) =>
  expect(page.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();

test("someone blocked can't join the next room, until it's undone", async ({ browser }) => {
  const ana = await person(browser, "/sign-in");
  await signUp(ana);
  const ben = await person(browser, "/sign-in");
  await signUp(ben);

  await arrive(ana, "/online", "Ana", "Open a room");
  await lobby(ana);
  await arrive(ben, await ana.getByLabel("Invite link").inputValue(), "Ben", "Join");
  await lobby(ben);
  await expect(ben.getByText(/This place belongs to your account/)).toBeVisible();
  // The chat comes after the lobby.
  await expect(ben.getByRole("heading", { name: "Chat" })).toBeVisible();
  const before = await ben.locator("main").innerText();

  await ana.getByRole("button", { name: "Report Ben" }).click();
  await ana.setViewportSize({ width: 320, height: 800 });
  await check(ana);
  await ana.getByRole("button", { name: "Block Ben" }).click();
  await expect(ana.getByText(/Ben is blocked, and wasn't told/)).toBeFocused();
  await check(ana);
  expect(await ben.locator("main").innerText()).toEqual(before);

  await arrive(ana, "/online", "Ana", "Open a room");
  await lobby(ana);
  await arrive(ben, await ana.getByLabel("Invite link").inputValue(), "Ben", "Join");
  await expect(ben.getByText("Sorry, you can't join this room.")).toBeVisible();

  await ana.goto("/account");
  await check(ana);
  await ana.getByRole("button", { name: "Unblock Ben" }).click();
  await expect(ana.getByRole("heading", { name: "People you've blocked" })).toBeFocused();
  await arrive(ana, "/online", "Ana", "Open a room");
  await lobby(ana);
  await arrive(ben, await ana.getByLabel("Invite link").inputValue(), "Ben", "Join");
  await lobby(ben);
});
