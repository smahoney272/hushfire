import { expect } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person, signUp } from "./people";
import { test } from "./test";

test("someone makes a role with a form, and opens a room to play it", async ({ browser }) => {
  test.setTimeout(90_000);
  const ana = await person(browser, "/sign-in");
  await signUp(ana);
  await ana.goto("/spaces");
  await ana.setViewportSize({ width: 320, height: 800 });
  await ana.getByLabel("The space's name").fill("Night Owls");
  await ana.getByLabel("What you're called here").fill("Ana");
  await ana.getByRole("button", { name: "Make it" }).click();
  await ana.getByRole("link", { name: "Game packs" }).click();
  await ana.getByRole("link", { name: "Make new roles" }).click();

  await ana.getByLabel("What to call the pack").fill("River Night");
  await check(ana);
  // A name is missing, and what's been written stays when the page is opened again.
  await ana.getByRole("button", { name: "Make the pack" }).click();
  await expect(ana.getByRole("alert")).toContainText("One of the roles has no name");
  await ana.reload();
  await expect(ana.getByLabel("What to call the pack")).toHaveValue("River Night");
  await ana.getByLabel("Role's name").fill("Ferryman");
  await ana.getByLabel("Add something it can do").selectOption("Protect someone at night");
  await ana.getByLabel("Add something it can do").selectOption("Survive an attack");
  await ana.getByRole("button", { name: "Fill the card in for me" }).click();
  await check(ana);
  await ana.getByRole("button", { name: "Make the pack" }).click();
  await expect(ana.getByRole("heading", { level: 3, name: "River Night" })).toBeFocused();
  await expect(ana.getByText(/^Adapted from Folk Werewolf/)).toBeVisible();
  await check(ana);
  const file = ana.waitForEvent("download");
  await ana.getByRole("link", { name: "Download the pack's files" }).click();
  expect((await file).suggestedFilename()).toMatch(/^made-.*\.zip$/);
  await ana.getByRole("checkbox", { name: /^I've looked at this pack/ }).check();
  await ana.getByRole("button", { name: "Add River Night" }).click();
  await expect(ana.getByText(/^River Night is added/)).toBeFocused();
  await check(ana);

  await ana.getByRole("link", { name: "Back to game packs" }).click();
  await expect(ana.getByRole("heading", { level: 3, name: "River Night" })).toBeVisible();
  await ana.getByRole("link", { name: "Back" }).click();
  await ana.getByRole("link", { name: "Open a room" }).click();
  await giveAge(ana, 30);
  await ana.getByLabel("Which game?").selectOption("River Night");
  await ana.getByRole("button", { name: "Open a room" }).click();
  await expect(ana.getByText(/^It's in Night Owls/)).toBeVisible();
  await expect(ana.getByRole("heading", { name: "The lobby" })).toBeVisible();
});
