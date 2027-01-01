import { expect, type Browser } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person } from "./people";
import { test } from "./test";

const names = ["Ana", "Ben", "Cai", "Dee", "Eli"];
const roles = ["Werewolf", "Seer", "Protector", "Hunter", "Villager"];

/** A board running an in-person game, with a room open for phones. */
async function board(browser: Browser) {
  const page = await person(browser, "/in-person");
  await page.getByLabel("Who's playing?").fill(names.join("\n"));
  await page.getByRole("button", { name: "Start the game" }).click();
  const phones = page.getByRole("region", { name: "Players' phones" });
  await phones.getByRole("button", { name: "Let players use their phones" }).click();
  await giveAge(page, 40);
  await expect(phones.getByText("Phones can reach the game.")).toBeVisible();
  const link = await page.getByLabel("Invite link").inputValue();
  const code = (await phones.locator(".phones__code").textContent()) ?? "";
  return { page, phones, link, code };
}

async function join(browser: Browser, link: string, name: string) {
  const page = await person(browser, link);
  await giveAge(page, 30);
  await page.getByLabel("Your name").fill(name);
  await page.getByRole("button", { name: "Join" }).click();
  return page;
}

test("a phone plays its seat of a game run on the board, and the game survives losing the board", async ({
  browser,
}) => {
  const narrator = await board(browser);
  const ana = await join(browser, narrator.link, "Ana");

  // The board gives Ana her seat: it's the one with her name.
  const phones = narrator.phones;
  await expect(phones.getByLabel("Ana's seat")).toHaveValue("0");
  await check(narrator.page);
  await phones.getByRole("button", { name: "Give Ana this seat" }).click();
  await expect(phones.getByText("Ana has Ana's seat")).toBeVisible();
  await expect(ana.getByRole("heading", { level: 1, name: "Setting up" })).toBeVisible();

  // Roles are dealt on the board. Ana sees only her own, and reads it on her phone.
  const page = narrator.page;
  await page.getByText("Choose roles by hand").click();
  for (const [i, role] of roles.entries()) {
    const ask = page.getByRole("group", { name: `Choose ${names[i]}'s role` });
    await ask.getByRole("button", { name: role }).click();
    await ask.getByRole("button", { name: "Confirm" }).click();
  }
  await page.getByRole("button", { name: "Show everyone their role" }).click();
  await expect(ana.getByText("You are the Werewolf.").first()).toBeVisible();
  await expect(ana.getByText(/You are the (Seer|Protector|Hunter|Villager)/)).toHaveCount(0);
  await check(ana);

  // The Narrator would rather show roles by hand, so they leave Ana's phone, and then come back.
  const roleUse = phones.getByRole("checkbox", { name: "Seeing their role" });
  await roleUse.uncheck();
  await expect(ana.getByText("The Narrator does this in person: showing roles.")).toBeVisible();
  // Its last announcement stays outside the page, where only she could come across it again.
  await expect(ana.getByRole("main").getByText(/You are the/)).toHaveCount(0);
  await expect(ana.getByRole("button", { name: "Read your role" })).toHaveCount(0);
  await check(ana);
  await roleUse.check();
  await expect(ana.getByText("You are the Werewolf.").first()).toBeVisible();
  await phones.getByRole("checkbox", { name: "Nominating and voting" }).uncheck();
  await expect(ana.getByText(/in person: nominations and votes/)).toBeVisible();

  // The backup goes a moment after the last step, and the board is lost only once it has gone.
  const backup = page.waitForResponse(
    (response) => response.request().method() === "PUT" && response.url().endsWith("/backup"),
  );
  await ana.getByRole("button", { name: "Read your role" }).click();
  await expect(ana.getByRole("button", { name: "Read your role" })).toHaveCount(0);
  expect((await backup).ok()).toBe(true);
  await expect(narrator.phones.getByText("The game is backed up.")).toBeVisible();

  // The board is lost. Ana is told to ask the Narrator.
  await page.context().close();
  await expect(
    ana.getByText("The Narrator's device has lost its connection.", { exact: false }),
  ).toBeVisible();

  // Another device carries on from the backup, and Ana is back with it.
  const again = await person(browser, "/in-person");
  const form = again.getByRole("form", { name: "Carry on a game from another device" });
  await form.getByLabel("The game's link").fill(narrator.link);
  await form.getByLabel("Backup code").fill(narrator.code.toLowerCase());
  await form.getByRole("button", { name: "Carry on the game" }).click();
  await expect(
    again.getByRole("region", { name: "Players' phones" }).getByText("Phones can reach the game."),
  ).toBeVisible();
  await expect(
    ana.getByText("The Narrator's device has lost its connection.", { exact: false }),
  ).toHaveCount(0);
  await expect(again.getByText("Ana has Ana's seat")).toBeVisible();
  await expect(again.getByRole("checkbox", { name: "Nominating and voting" })).not.toBeChecked();
  await expect(again.getByRole("checkbox", { name: "Seeing their role" })).toBeChecked();

  // It moves again while both are open, by the link alone. The device it leaves stops.
  await again.getByText("Move the game to another device").click();
  const link = await again.getByLabel("Link that moves the game").inputValue();
  await check(again);
  const third = await person(browser, link);
  await third.getByRole("button", { name: "Carry on the game" }).click();
  await expect(third.getByText("Ana has Ana's seat")).toBeVisible();
  await expect(again.getByRole("heading", { name: "This game has moved" })).toBeVisible();
  await check(again);
});
