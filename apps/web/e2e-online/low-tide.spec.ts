import { expect, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person } from "./people";
import { test } from "./test";

// Low Tide, the conformance script, which this instance offers after Folk Werewolf. Its
// Narrator picks what the sleepwalker believes, the wisp's bluffs and the lanternkeeper's decoy.

/** Seven roles that fit Low Tide's counts: four wardens, a wanderer, a thrall and the wisp. */
const roles = [
  "Netmender",
  "Lanternkeeper",
  "Wardwife",
  "Bog-oak",
  "Sleepwalker",
  "Mire-brewer",
  "Corpse-candle",
];

/** Picks options or seats in one of the Narrator's prompts, and confirms. */
async function pick(page: Page, question: string, choices: string[]) {
  const ask = page.getByRole("group", { name: question });
  for (const choice of choices)
    await ask.getByRole("button", { name: choice, exact: true }).click();
  await ask.getByRole("button", { name: "Confirm" }).click();
  await expect(ask.getByRole("button", { name: "Confirm" })).toBeDisabled();
}

/** Deals `roles` to `seats` by hand, then makes the Narrator's picks before the reveal. */
async function dealAndPick(page: Page, seats: string[]) {
  await expect(page.getByRole("heading", { level: 1, name: "Setting up" })).toBeVisible();
  await page.getByText("Choose roles by hand").click();
  for (const [i, role] of roles.entries()) {
    await pick(page, `Choose ${seats[i]}'s role`, [role]);
  }
  // Nothing is drawn for these until the reveal, so the Narrator can leave any of them.
  await pick(page, `Choose who ${seats[4]} will think they are`, ["Harpooner"]);
  await pick(page, "Choose 3 roles not in play to show as bluffs", [
    "Eelcatcher",
    "Reed-reader",
    "Hanger-on",
  ]);
  await pick(page, "Choose the honest player who will look guilty to the Lanternkeeper", [
    seats[3] ?? "",
  ]);
  await check(page);
  await page.getByRole("button", { name: "Show everyone their role" }).click();
}

test("Low Tide is played at a real table, with the Narrator's picks", async ({ page }) => {
  const seats = ["Ana", "Ben", "Cai", "Dee", "Eli", "Fay", "Gus"];
  await page.goto("/in-person");
  await page.getByLabel("Which game?").selectOption("Low Tide");
  await expect(page.getByLabel("Who's playing?")).toHaveAccessibleDescription(/5 to 10 players/);
  await page.getByLabel("Who's playing?").fill(seats.join("\n"));
  await page.getByRole("button", { name: "Start the game" }).click();
  await dealAndPick(page, seats);
  // The sleepwalker is given the role it believes it holds, and the wisp its bluffs.
  await page.getByRole("button", { name: "Everyone knows their role" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  await check(page);
  // The Narrator hands one ability's answers over, and only the board says so.
  await page.getByText("Who decides what players learn").click();
  const netmender = page.getByRole("combobox", { name: "Netmender" });
  await expect(netmender).toHaveValue("narrator");
  await netmender.selectOption("Any allowed answer, at random");
  await page.getByRole("button", { name: "Save who decides" }).click();
  await expect(netmender).toHaveAccessibleDescription("This was changed during this game.");
  await expect(netmender).toHaveValue("random");
  await check(page);
});

test("Low Tide is played online, with simulated players", async ({ browser }) => {
  const narrator = await person(browser, "/online");
  await giveAge(narrator, 40);
  await narrator.getByLabel("Which game?").selectOption("Low Tide");
  await narrator.getByLabel("Your name").fill("Nia");
  await narrator.getByRole("button", { name: "Open a room" }).click();
  await expect(narrator.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
  await expect(narrator.getByText("The game: Low Tide.")).toBeVisible();
  await narrator.getByRole("button", { name: "Add 5 simulated players" }).click();
  await narrator.getByRole("button", { name: "Add 1 simulated player" }).click();
  await expect(narrator.getByRole("heading", { name: "6 players" })).toBeVisible();
  await narrator.getByRole("button", { name: "Add 1 simulated player" }).click();
  await expect(narrator.getByRole("heading", { name: "7 players" })).toBeVisible();
  await narrator.getByRole("button", { name: "Start the game" }).click();
  const sims = ["Ash", "Bea", "Cy", "Dot", "Eve", "Fox", "Gil"].map((name) => `${name} (sim)`);
  await dealAndPick(narrator, sims);
  // Night falls once every simulated player has read their role. Each takes up to six seconds.
  await expect(narrator.getByRole("heading", { level: 1, name: "Night" })).toBeVisible({
    timeout: 30_000,
  });
  await check(narrator);
});
