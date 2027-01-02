import { expect, type Browser, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person } from "./people";
import { join, names } from "./table";
import { test } from "./test";

/** A room whose games the rules run, with Ana as its host and the rest in its lobby. */
async function hosted(browser: Browser, game = "Folk Werewolf", changes: string[] = []) {
  const ana = await person(browser, "/online");
  await giveAge(ana, 40);
  await ana.getByLabel("Your name").fill("Ana");
  await ana.getByLabel("Which game?").selectOption({ label: game });
  await ana.getByRole("radio", { name: "The rules do, and I play" }).check();
  if (changes.length > 0) await ana.getByText("Game and table options").click();
  for (const name of changes) await ana.getByRole("checkbox", { name }).check();
  await check(ana);
  await ana.getByRole("button", { name: "Open a room" }).click();
  const link = await ana.getByLabel("Invite link").inputValue();
  const players = [ana];
  for (const name of names.slice(1)) players.push(await join(browser, link, name));
  await expect(ana.getByRole("heading", { name: "5 players" })).toBeVisible();
  return players as [Page, Page, Page, Page, Page];
}

test("five people play with no Narrator, pause together and change host", async ({ browser }) => {
  test.setTimeout(120_000);
  const players = await hosted(browser);
  const [ana, ben, cai, dee] = players;
  await expect(ben.getByText(/^Ana is the host/)).toBeVisible();
  await check(ana);
  await ana.getByRole("button", { name: "Start the game" }).click();
  for (const page of players) {
    await expect(page.getByText(/^You are the /).first()).toBeVisible();
    // Nobody sees more than a player, whoever opened the room.
    await expect(page.getByText("This screen shows every secret")).toHaveCount(0);
  }
  await check(ana);
  await check(ben);

  // Three of the five have to ask, and it can be done by keyboard.
  for (const page of [ben, cai, dee]) {
    await page.getByRole("button", { name: "Ask to pause" }).focus();
    await page.keyboard.press("Enter");
    if (page !== dee) await expect(ana.getByText(/it takes have asked to pause/)).toBeVisible();
  }
  for (const page of players) await expect(page.getByText("The game is paused.")).toBeVisible();
  await ana.getByRole("button", { name: "Carry on" }).click();
  await expect(ben.getByText("The game is paused.")).toHaveCount(0);

  // The host gives Cai longer to answer, and only Cai is told.
  await ana.getByText("Extra time for a player").click();
  await ana.getByLabel("Who needs extra time?").selectOption({ label: "Cai" });
  await ana.getByLabel("How long").selectOption({ label: "Twice as long" });
  await check(ana);
  await ana.getByRole("button", { name: "Set extra time" }).click();
  await expect(cai.getByText(/you have 100% longer to answer/).first()).toBeVisible();
  await check(cai);
  await expect(ben.getByText(/longer to answer/)).toHaveCount(0);

  await ana.getByLabel("Someone else to host").selectOption({ label: "Ben" });
  await ana.getByRole("button", { name: "Have Ben host" }).click();
  await expect(ben.getByRole("heading", { name: "You're hosting" })).toBeVisible();
  await expect(cai.getByText("Ben is hosting now.")).toBeVisible();
  await expect(ana.getByRole("heading", { name: "You're hosting" })).toHaveCount(0);

  for (const page of players) await page.getByRole("button", { name: "Read your role" }).click();
  await expect(cai.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  await check(cai);

  await ben.getByRole("button", { name: "End the game early" }).click();
  await ben.getByRole("button", { name: "Yes, end it" }).click();
  for (const page of players) {
    await expect(page.getByRole("heading", { level: 1, name: "The lobby" })).toBeFocused();
  }
});

test("a player chooses privately what they'd rather be dealt", async ({ browser }) => {
  const [ana, ben] = await hosted(browser, "Folk Werewolf", ["Spread teams around"]);
  await expect(ben.getByText(/^Teams are spread around here/)).toBeVisible();
  const title = "What would you rather be dealt?";
  await ben.getByText(title).focus();
  await ben.keyboard.press("Enter");
  const wolves = ben.getByRole("checkbox", { name: "Rather not: The werewolves" });
  await wolves.focus();
  await ben.keyboard.press("Space");
  await expect(wolves).toBeChecked();
  // The server sends the new lobby under them, and the focus stays where it was.
  await expect(wolves).toBeFocused();
  await check(ben);
  await ben.reload();
  await ben.getByText(title).click();
  await expect(wolves).toBeChecked();
  await ana.getByText(title).click();
  await expect(ana.getByRole("checkbox", { name: "Rather not: The werewolves" })).not.toBeChecked();
});

test("a room plays a setup its host has changed, and everyone sees what's different", async ({
  browser,
}) => {
  const ana = await person(browser, "/online");
  await giveAge(ana, 40);
  await ana.getByLabel("Your name").fill("Ana");
  await ana.getByLabel("Which game?").selectOption({ label: "Folk Werewolf" });
  await ana.getByRole("radio", { name: "The rules do, and I play" }).check();
  await ana.getByText("Game and table options").click();
  await ana.getByText("Change the setup").click();
  await ana.getByRole("checkbox", { name: "Villager" }).uncheck();
  await ana.getByRole("button", { name: "Open a room" }).click();
  await expect(ana.getByText(/can't be played as you've changed it/)).toBeVisible();
  await check(ana);
  await ana.getByRole("checkbox", { name: "Villager" }).check();
  await ana.getByRole("checkbox", { name: "Seer" }).uncheck();
  await ana.getByRole("button", { name: "Open a room" }).click();
  const link = await ana.getByLabel("Invite link").inputValue();
  const players = [ana];
  for (const name of names.slice(1)) players.push(await join(browser, link, name));
  const ben = players[1] as Page;
  await expect(ben.getByRole("region", { name: "What's changed in this setup" })).toContainText(
    "Left out: Seer",
  );
  await check(ben);
  await ana.getByRole("button", { name: "Start the game" }).click();
  await expect(ben.getByRole("link", { name: /role sheet/i })).toHaveAttribute(
    "href",
    "/roles/werewolf?without=seer",
  );
});

test("a room can play Folk Mafia with no Narrator, with a rule change everyone sees", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  const players = await hosted(browser, "Folk Mafia: small town", ["Teams only"]);
  const [ana, ben] = players;
  await expect(ben.getByRole("region", { name: "Rule changes" })).toContainText(
    "everyone learns their team, but not their role",
  );
  await check(ben);
  await ana.getByRole("button", { name: "Start the game" }).click();
  for (const page of players) await page.getByRole("button", { name: "Read your role" }).click();
  for (const page of players) {
    await expect(page.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  }
  await ben.getByText("Rule changes in this game").click();
  await expect(ben.getByText(/everyone learns their team/)).toBeVisible();
  await check(ben);
});
