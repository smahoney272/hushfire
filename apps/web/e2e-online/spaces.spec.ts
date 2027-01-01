import { expect } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person, signUp } from "./people";
import { test } from "./test";

test("someone makes a space, and a friend joins by its link", async ({ browser }) => {
  const ana = await person(browser, "/sign-in");
  await signUp(ana);
  await ana.goto("/");
  await ana.getByRole("link", { name: "Spaces" }).click();
  await ana.setViewportSize({ width: 320, height: 800 });
  await check(ana);
  await ana.getByLabel("The space's name").fill("Night Owls");
  await ana.getByLabel("What you're called here").fill("Ana");
  await ana.getByRole("button", { name: "Make it" }).click();
  await expect(ana.getByRole("heading", { level: 1, name: "Night Owls" })).toBeVisible();
  await ana.getByRole("button", { name: "Make a link" }).click();
  const link = await ana.getByLabel("Invite link").inputValue();
  await check(ana);

  // Signed out, Ben's sent to make an account and brought back.
  const ben = await person(browser, link);
  await ben.setViewportSize({ width: 320, height: 800 });
  await expect(ben.getByText(/You need an account to join/)).toBeVisible();
  await check(ben);
  await signUp(ben);
  await ben.goto(link);
  await check(ben);
  await ben.getByLabel("What you're called here").fill("Ben");
  await ben.getByRole("button", { name: "Join" }).click();
  await expect(ben.getByRole("heading", { name: "2 people here" })).toBeVisible();
  await expect(ben.getByRole("heading", { name: "Invite people" })).toHaveCount(0);
  await check(ben);

  await ana.reload();
  await ana.getByText("Change Ben").click();
  const bens = ana.getByRole("group", { name: "What Ben can do" });
  await bens.getByRole("checkbox", { name: /^Moderator/ }).click();
  await expect(ana.getByText("Ben now has the role Moderator.")).toBeVisible();
  await check(ana);

  // Ana opens a room there, and Ben finds it.
  await ana.getByRole("link", { name: "Open a room" }).click();
  await giveAge(ana, 30);
  await expect(ana.getByLabel("Your name")).toHaveValue("Ana");
  await check(ana);
  await ana.getByRole("button", { name: "Open a room" }).click();
  await expect(ana.getByText(/^It's in Night Owls/)).toBeVisible();
  await check(ana);
  await ben.getByRole("button", { name: "Look again" }).click();
  await expect(ben.getByText("run by Ana")).toBeVisible();
  await check(ben);
  await ben.getByRole("link", { name: "Join Ana's game" }).click();
  await giveAge(ben, 30);
  await ben.getByLabel("Your name").fill("Ana");
  await ben.getByRole("button", { name: "Join" }).click();
  await expect(ben.getByRole("alert")).toContainText("Someone else in the space has that name");
  await ben.getByLabel("Your name").fill("Ben");
  await ben.getByRole("button", { name: "Join" }).click();
  await expect(ben.getByRole("heading", { name: "The lobby" })).toBeVisible();
  await expect(ana.getByRole("button", { name: "Remove Ben" })).toBeVisible();
  // Someone who isn't in the space has only its link.
  const cy = await person(browser, ana.url());
  await giveAge(cy, 30);
  await cy.getByLabel("Your name").fill("Cy");
  await cy.getByRole("button", { name: "Join" }).click();
  await expect(cy.getByRole("alert")).toContainText("Only the people in this room's space");
  await check(cy);
  await ana.getByRole("link", { name: "Spaces" }).click();
  await ana.getByRole("link", { name: "Night Owls" }).click();

  // A group by link, which Ben joins and leaves.
  await ana.getByText("Make one").click();
  await ana.getByLabel("What it's called").fill("Quiet table");
  await ana.getByRole("radio", { name: /^Only people with its link/ }).check();
  await check(ana);
  await ana.getByRole("button", { name: "Make it" }).click();
  await expect(ana.getByRole("heading", { level: 1, name: "Quiet table" })).toBeVisible();
  await ana.getByRole("button", { name: "Make a link" }).click();
  const quiet = await ana.getByLabel("Invite link").inputValue();
  await check(ana);
  await ben.goto(quiet);
  await expect(ben.getByRole("heading", { name: "Join Quiet table" })).toBeVisible();
  await check(ben);
  await ben.getByRole("button", { name: "Join" }).click();
  await expect(ben.getByRole("heading", { name: "2 people here" })).toBeVisible();
  await check(ben);
  await ben.getByRole("button", { name: "Leave the group" }).click();
  await ben.getByRole("button", { name: "Yes, leave" }).click();
  await expect(ben.getByRole("heading", { level: 1, name: "Night Owls" })).toBeVisible();
  await ana.getByRole("link", { name: "Go to Night Owls" }).click();
  await ana.getByText("Change Ben").click();

  await ana.getByRole("button", { name: "Take Ben out" }).click();
  await expect(ana.getByRole("heading", { name: "1 person here" })).toBeFocused();
  await ben.reload();
  await expect(ben.getByText(/you aren't in it/)).toBeVisible();

  await ana.getByRole("button", { name: "Delete it" }).click();
  await ana.getByRole("button", { name: "Yes, delete Night Owls for good" }).click();
  await expect(ana.getByRole("heading", { level: 1, name: "Your spaces" })).toBeVisible();
  await expect(ana.getByText(/^None yet/)).toBeVisible();
});
