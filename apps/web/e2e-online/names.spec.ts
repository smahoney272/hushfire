import { expect, type Browser, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person, signUp } from "./people";
import { hire } from "./server";
import { test } from "./test";

/** Someone who has said how old they are, and is asked what to call them. */
async function arrive(browser: Browser, url: string): Promise<Page> {
  const page = await person(browser, url);
  await giveAge(page, 30);
  return page;
}

async function call(page: Page, name: string, go: string) {
  await page.getByLabel("Your name").fill(name);
  await page.getByRole("button", { name: go, exact: true }).click();
}

const inLobby = (page: Page) =>
  expect(page.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();

test("a refused name is reviewed and allowed, and a moderator has someone choose another", async ({
  browser,
}) => {
  const mo = await person(browser, "/sign-in");
  await hire(await signUp(mo), "operator");
  const nia = await arrive(browser, "/online");
  await call(nia, "Nia", "Open a room");
  await inLobby(nia);
  const link = await nia.getByLabel("Invite link").inputValue();

  // Refused, so they ask. Each run asks about a name of its own.
  const ana = await arrive(browser, link);
  const surname = `Spic ${crypto.randomUUID().slice(0, 8)}`;
  await call(ana, surname, "Join");
  await expect(ana.getByRole("alert")).toContainText("a word that isn't allowed here");
  await ana.setViewportSize({ width: 320, height: 800 });
  await ana.getByText("Ask a moderator to allow it").click();
  await ana.getByLabel(/Why is it fine/).fill("It's my surname.");
  await check(ana);
  await ana.getByRole("button", { name: "Ask", exact: true }).click();
  const review = await ana.getByRole("link", { name: /your report/ }).getAttribute("href");

  await mo.goto(`/moderation/${review?.split("/").at(-1) ?? ""}`);
  await expect(mo.getByText(`“${surname}” was refused as a name`, { exact: false })).toBeVisible();
  await mo.getByRole("button", { name: "Claim the case" }).click();
  await mo.getByText("Allow it", { exact: true }).click();
  await mo.getByLabel("Why?", { exact: true }).first().fill("A real surname.");
  await check(mo);
  await mo.getByRole("button", { name: "Allow it for anyone" }).click();
  await expect(mo.getByText("It's allowed here now, for anyone.")).toBeVisible();
  await call(ana, surname, "Join");
  await inLobby(ana);

  // Being allowed doesn't stop a moderator from taking it from someone who's reported.
  await nia.getByRole("button", { name: `Report ${surname}` }).click();
  await nia.getByLabel("What's wrong?").selectOption("other");
  await nia.getByRole("button", { name: "Send the report" }).click();
  const report = await nia.getByRole("link", { name: /your report/ }).getAttribute("href");
  await nia.getByRole("button", { name: "Back to the room" }).click();
  await mo.goto(`/moderation/${report?.split("/").at(-1) ?? ""}`);
  await mo.getByRole("button", { name: "Claim the case" }).click();
  await mo.getByLabel("What will you do?").selectOption("force-rename");
  await mo.getByLabel("Why?", { exact: true }).fill("Please pick something else.");
  await mo.getByRole("button", { name: "Do it" }).click();

  // The room sees a number, and only they know why.
  await expect(ana.getByText("Please pick something else.")).toBeVisible();
  await expect(nia.getByRole("listitem").getByText("#1", { exact: true })).toBeVisible();
  await expect(nia.getByText(surname)).toHaveCount(0);
  await expect(nia.getByText("Please pick something else.")).toHaveCount(0);
  await check(ana);
  await call(ana, surname, "Use this name");
  await expect(ana.getByRole("alert")).toContainText("A moderator had you change that name");
  await call(ana, "Kit", "Use this name");
  await expect(ana.getByText("Please pick something else.")).toHaveCount(0);
  await expect(nia.getByRole("listitem").getByText("Kit", { exact: true })).toBeVisible();
  await check(nia);
  await ana.reload();
  await inLobby(ana);
  await expect(ana.getByRole("button", { name: "Use this name" })).toHaveCount(0);
});
