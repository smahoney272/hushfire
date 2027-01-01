import { expect, type Browser, type Page } from "@playwright/test";
import { giveAge, person } from "./people";

/** The players, in seat order. */
export const names = ["Ana", "Ben", "Cai", "Dee", "Eli"];
/** Their roles, in the same order. */
export const roles = ["Werewolf", "Seer", "Protector", "Hunter", "Villager"];

/** Opens a room as Nia, who runs the game. */
export async function openRoom(browser: Browser, audience?: string) {
  const narrator = await person(browser, "/online");
  await giveAge(narrator, 40);
  await narrator.getByLabel("Your name").fill("Nia");
  if (audience) await narrator.getByLabel("Who is the room for?").selectOption(audience);
  await narrator.getByRole("button", { name: "Open a room" }).click();
  await expect(narrator.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
  return { narrator, link: await narrator.getByLabel("Invite link").inputValue() };
}

/** Joins a room by its link. */
export async function join(browser: Browser, link: string, name: string, age = 30) {
  const page = await person(browser, link);
  await giveAge(page, age);
  await page.getByLabel("Your name").fill(name);
  await page.getByRole("button", { name: "Join" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
  return page;
}

/** A room with five players in its lobby. */
export async function seated(browser: Browser, audience?: string) {
  const { narrator, link } = await openRoom(browser, audience);
  const players: Page[] = [];
  for (const name of names) players.push(await join(browser, link, name));
  await expect(narrator.getByRole("heading", { name: "5 players" })).toBeVisible();
  return { narrator, link, players };
}

/** Starts the game, which takes everyone from the lobby to the table. */
export async function start(narrator: Page, players: Page[]) {
  await narrator.getByRole("button", { name: "Start the game" }).click();
  // The whole screen changed, so whoever is on a keyboard starts again from its heading.
  for (const page of [narrator, ...players]) {
    await expect(page.getByRole("heading", { level: 1, name: "Setting up" })).toBeFocused();
  }
}

/** Gives each player the role at the same place in `roles`, and they all read it. */
export async function deal(narrator: Page, players: Page[]) {
  await start(narrator, players);
  await giveRoles(narrator, players);
}

/** The rest of dealing, once the game has started. */
export async function giveRoles(narrator: Page, players: Page[]) {
  await narrator.getByText("Choose roles by hand").click();
  for (const [i, role] of roles.entries()) {
    const ask = narrator.getByRole("group", { name: `Choose ${names[i]}'s role` });
    await ask.getByRole("button", { name: role }).click();
    await ask.getByRole("button", { name: "Confirm" }).click();
    await expect(ask.getByRole("button", { name: "Confirm" })).toBeDisabled();
  }
  await narrator.getByRole("button", { name: "Show everyone their role" }).click();
  for (const [i, page] of players.entries()) {
    await expect(page.getByText(`You are the ${roles[i]}.`).first()).toBeVisible();
    await page.getByRole("button", { name: "Read your role" }).click();
  }
  await expect(narrator.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
}

/** Picks someone, as a player. */
export async function choose(page: Page, question: string | RegExp, name: string) {
  const ask = page.getByRole("group", { name: question });
  await ask.getByRole("button", { name, exact: true }).click();
  await ask.getByRole("button", { name: "Confirm" }).click();
  // It's locked in, or it's gone because it can't be changed.
  await expect(ask.getByRole("button", { name: "Confirm", disabled: false })).toHaveCount(0);
}
