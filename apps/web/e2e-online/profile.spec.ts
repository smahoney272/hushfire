import { expect } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person, signUp } from "./people";
import { test } from "./test";

test("a profile goes with someone into a room, which keeps the picture they came in with", async ({
  browser,
}) => {
  const ana = await person(browser, "/sign-in");
  await signUp(ana);
  await ana.goto("/account/profile");
  await ana.setViewportSize({ width: 320, height: 800 });
  await ana.getByLabel("Your name", { exact: true }).fill("Ana");
  await ana.getByLabel(/^Your pronouns/).fill("she/her");
  await ana.getByRole("radio", { name: "Snail" }).check();
  await check(ana);
  await ana.getByRole("button", { name: "Save" }).click();
  await expect(ana.getByText("Your profile is saved.").first()).toBeVisible();

  // It's kept, and a room starts with it.
  await ana.goto("/online");
  await giveAge(ana, 30);
  await expect(ana.getByLabel("Your name", { exact: true })).toHaveValue("Ana");
  await expect(ana.getByLabel(/^Your pronouns/)).toHaveValue("she/her");
  await ana.getByRole("button", { name: "Open a room" }).click();
  const link = await ana.getByLabel("Invite link").inputValue();

  const cy = await person(browser, "/sign-in");
  await signUp(cy);
  await cy.goto("/account/profile");
  await cy.getByLabel("Your name", { exact: true }).fill("Cy");
  await cy.getByRole("radio", { name: "Owl" }).check();
  await cy.getByRole("button", { name: "Save" }).click();
  await expect(cy.getByText("Your profile is saved.").first()).toBeVisible();
  await cy.goto(link);
  await giveAge(cy, 30);
  await expect(cy.getByLabel("Your name", { exact: true })).toHaveValue("Cy");
  await cy.getByRole("button", { name: "Join" }).click();
  const theirs = ana.getByRole("listitem").filter({ hasText: "Cy" });
  await expect(theirs.locator('[data-picture="owl"]')).toBeVisible();
  await check(ana);

  // A new one is for the next room, not this one.
  const other = await cy.context().newPage();
  await other.goto("/account/profile");
  await other.getByRole("radio", { name: "Teapot" }).check();
  await other.getByRole("button", { name: "Save" }).click();
  await expect(other.getByText("Your profile is saved.").first()).toBeVisible();
  await ana.reload();
  await expect(theirs.locator('[data-picture="owl"]')).toBeVisible();
});
