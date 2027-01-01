import { expect } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person, signUp } from "./people";
import { test } from "./test";

test("an owner makes a role, and whoever has it runs games there", async ({ browser }) => {
  const ana = await person(browser, "/sign-in");
  await signUp(ana);
  await ana.goto("/spaces");
  await ana.getByLabel("The space's name").fill("Day Larks");
  await ana.getByLabel("What you're called here").fill("Ana");
  await ana.getByRole("button", { name: "Make it" }).click();
  await ana.getByRole("button", { name: "Make a link" }).click();
  const link = await ana.getByLabel("Invite link").inputValue();
  const ben = await person(browser, "/sign-in");
  await signUp(ben);
  await ben.goto(link);
  await ben.getByLabel("What you're called here").fill("Ben");
  await ben.getByRole("button", { name: "Join" }).click();
  await expect(ben.getByRole("heading", { name: "2 people here" })).toBeVisible();
  await expect(ben.getByRole("link", { name: "Open a room" })).toHaveCount(0);

  await ana.setViewportSize({ width: 320, height: 800 });
  await ana.reload();
  const roles = ana.getByRole("region", { name: "Roles" });
  await roles.getByText("Make a role", { exact: true }).click();
  await roles.getByLabel("What the role is called").fill("Trainee host");
  await roles.getByRole("checkbox", { name: "Run games", exact: true }).check();
  await expect(roles.getByText("Anyone here can have it, whatever their age.")).toBeVisible();
  await roles.getByRole("button", { name: "Make the role" }).click();
  await expect(roles.getByText("The role Trainee host is made.")).toBeVisible();
  await roles.getByText("Call the usual roles something else").click();
  await roles.getByLabel("What to call “Owner”").fill("Keeper");
  await roles.getByRole("button", { name: "Save the name for “Owner”" }).click();
  await expect(roles.getByText("Keeper is saved.")).toBeVisible();
  await check(ana);
  await ana.getByText("Change Ben").click();
  await ana
    .getByRole("group", { name: "What Ben can do" })
    .getByRole("checkbox", { name: "Trainee host: Run games" })
    .click();
  await expect(ana.getByText("Ben now has the role Trainee host.")).toBeVisible();

  await ben.reload();
  const people = ben.getByRole("region", { name: "2 people here" });
  await expect(people.getByRole("listitem").filter({ hasText: "Ana" })).toContainText("Keeper");
  await expect(people.getByRole("listitem").filter({ hasText: "Ben" })).toContainText(
    "Trainee host",
  );
  await expect(ben.getByRole("region", { name: "Roles" })).toHaveCount(0);
  await check(ben);
  await ben.getByRole("link", { name: "Open a room" }).click();
  await giveAge(ben, 30);
  await ben.getByRole("button", { name: "Open a room" }).click();
  await expect(ben.getByText(/^It's in Day Larks/)).toBeVisible();

  // What was done is in the log, in words.
  await ana.getByRole("link", { name: "Audit log" }).click();
  await expect(ana.getByText("Made a role in one of the spaces")).toBeVisible();
  await check(ana);
});
