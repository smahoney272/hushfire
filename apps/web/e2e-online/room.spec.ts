import { expect, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { born, giveAge, person } from "./people";
import { choose, deal, join, openRoom, roles, seated } from "./table";
import { test } from "./test";

const onwards = (narrator: Page) =>
  narrator.getByRole("button", { name: /Send them back|End the night/ }).click();

test("six browsers play a whole game, and play again", async ({ browser }) => {
  const { narrator, players } = await seated(browser);
  const [ana, ben, cai, dee, eli] = players as [Page, Page, Page, Page, Page];
  await deal(narrator, players);

  await expect(narrator.getByText("Awake as the Protector: Cai.")).toBeVisible();
  // A room's seats are its people's: they join by its link, so there's no seating someone by name.
  await expect(narrator.getByText("Seat someone new")).toHaveCount(0);
  await choose(cai, /^Choose/, "Ben");
  await expect(narrator.getByText("Everyone has answered.").first()).toBeVisible();
  await onwards(narrator);
  await expect(narrator.getByText("Awake as the Werewolf: Ana.")).toBeVisible();
  await choose(ana, /^Choose/, "Eli");
  await onwards(narrator);
  await expect(narrator.getByText("Awake as the Seer: Ben.")).toBeVisible();
  await choose(ben, /^Choose/, "Ana");
  await expect(eli.getByText("You're dead.")).toBeHidden();
  await onwards(narrator);

  await expect(eli.getByText("You're dead.")).toBeVisible();
  await expect(ana.getByRole("timer")).toBeVisible();
  // Only the Seer learned about Ana. The word itself is in the story everyone reads, so look for
  // the two in one sentence: across sentences, a seat reading "Ana, Alive" and the story's "Who
  // is a werewolf?" would match without anything being told.
  const about = /Ana\b[^.?!]*werewol/i;
  await expect(ben.getByText(about).first()).toBeVisible();
  for (const page of [cai, dee, eli]) {
    await expect(page.getByText(about)).toHaveCount(0);
    await expect(page.getByText("You are the Werewolf")).toHaveCount(0);
  }
  // The Narrator sees what Ben learned as soon as it's released. No player sees that list.
  const tell = narrator.getByRole("region", { name: "What to tell" });
  await expect(
    tell.getByText("Ben's phone shows: You learned which side Ana is on: The werewolves."),
  ).toBeVisible();
  for (const page of players) {
    await expect(page.getByRole("region", { name: "What to tell" })).toHaveCount(0);
    await expect(page.getByText(/phone shows|Nod: yes/)).toHaveCount(0);
  }

  await narrator.getByRole("button", { name: /End the discussion/ }).click();
  for (const page of [ben, cai, dee]) await choose(page, "Who should be voted out?", "Ana");
  await choose(ana, "Who should be voted out?", "Ben");
  for (const page of [narrator, ...players]) {
    await expect(page.getByRole("heading", { level: 1, name: /won\./ })).toBeVisible();
  }

  // Nobody sees how it really went until the Narrator says so. Then everyone does.
  const went = (page: Page) => page.getByRole("region", { name: "How it really went" });
  await expect(went(eli)).toHaveCount(0);
  await narrator.getByRole("button", { name: "Show everyone how it went" }).click();
  for (const page of [narrator, ...players]) {
    await expect(went(page).getByRole("listitem").filter({ hasText: /^Ana/ })).toContainText(
      "Werewolf",
    );
    await expect(went(page)).toContainText("Died.");
  }
  // Everyone here is a guest, so they're told why their thanks can't be kept.
  await eli.getByLabel("Whom would you like to thank?").selectOption("Cai");
  await eli.getByRole("checkbox", { name: "Being a good sport" }).check();
  await eli.getByRole("button", { name: "Send thanks" }).click();
  await expect(eli.getByText(/only an account can thank someone/)).toBeVisible();
  await expect(narrator.getByRole("region", { name: "Thank someone" })).toBeVisible();
  await check(eli);
  await check(narrator);

  await narrator.getByRole("button", { name: "Play again" }).click();
  for (const page of players) {
    await expect(page.getByRole("heading", { level: 1, name: "The lobby" })).toBeFocused();
  }
  await narrator.getByRole("button", { name: "Close this room" }).click();
  await narrator.getByRole("button", { name: "Close and delete it" }).click();
  await expect(eli.getByText("The room is closed")).toBeVisible();
});

test("one person fills the seats with simulated players, who play their part", async ({
  browser,
}) => {
  const { narrator } = await openRoom(browser);
  await expect(narrator.getByRole("heading", { name: "Try it alone" })).toBeVisible();
  await check(narrator);
  await narrator.getByRole("button", { name: "Add 5 simulated players" }).click();
  await expect(narrator.getByRole("heading", { name: "5 players" })).toBeVisible();
  await expect(narrator.getByRole("listitem").filter({ hasText: /\(sim\)/ })).toHaveCount(5);
  await narrator.getByRole("button", { name: "Start the game" }).click();
  await expect(narrator.getByRole("heading", { level: 1, name: "Setting up" })).toBeVisible();
  await narrator.getByText("Choose roles by hand").click();
  const sims = ["Ash", "Bea", "Cy", "Dot", "Eve"];
  for (const [i, role] of roles.entries()) {
    const ask = narrator.getByRole("group", { name: `Choose ${sims[i]} (sim)'s role` });
    await ask.getByRole("button", { name: role }).click();
    await ask.getByRole("button", { name: "Confirm" }).click();
    await expect(ask.getByRole("button", { name: "Confirm" })).toBeDisabled();
  }
  await narrator.getByRole("button", { name: "Show everyone their role" }).click();
  // Night falls once every simulated player has read their role. Each takes up to six seconds.
  await expect(narrator.getByRole("heading", { level: 1, name: "Night" })).toBeVisible({
    timeout: 20_000,
  });

  // The Narrator puts the seer first, then lets roles choose at the same time tomorrow.
  await narrator.getByText("Change what's left of tonight").click();
  await narrator.getByRole("button", { name: "Move earlier: Seer" }).click();
  await expect(narrator.getByText(/changed tonight's order/).first()).toBeVisible();
  // It shows as on once the server has said so.
  await narrator.getByLabel("Speed up nights").click();
  await expect(narrator.getByLabel("Speed up nights")).toBeChecked();
  await expect(narrator.getByText(/choose at the same time/).first()).toBeVisible();
  await check(narrator);
});

test("a secret choice is made by keyboard, and nobody else learns it before the reveal", async ({
  browser,
}) => {
  const { narrator, players } = await seated(browser);
  const [ana, ben, cai] = players;
  if (!ana || !ben || !cai) throw new Error("three players");
  await narrator.getByRole("button", { name: "Start the game" }).click();
  await expect(narrator.getByRole("heading", { level: 1, name: "Setting up" })).toBeVisible();
  await narrator.getByText("Secret choices", { exact: true }).click();
  await choose(narrator, "Start a secret choice: what kind?", "Live or die");
  const who = narrator.getByRole("group", { name: "Who chooses to live or die?" });
  await who.getByRole("button", { name: "Ana", exact: true }).click();
  await who.getByRole("button", { name: "Ben", exact: true }).click();
  await who.getByRole("button", { name: "Confirm" }).click();

  // Ana answers on her own screen, by keyboard.
  const question = "Do you choose to live or to die?";
  const ask = ana.getByRole("group", { name: question });
  await ask.getByRole("button", { name: "Die", exact: true }).focus();
  await ana.keyboard.press("Enter");
  await ask.getByRole("button", { name: "Confirm" }).focus();
  await ana.keyboard.press("Enter");
  // A line of the story, which is also read out to a screen reader.
  const line = (page: Page, text: string) => page.getByRole("listitem").filter({ hasText: text });
  await expect(line(ana, "Ana chose: Die")).toBeVisible();
  await check(ana);

  // Ben is still asked, and neither he nor Cai learns that Ana has chosen, or what.
  await expect(ben.getByRole("group", { name: question })).toBeVisible();
  await expect(cai.getByRole("group", { name: question })).toHaveCount(0);
  for (const page of [ben, cai]) await expect(page.getByText(/Ana chose/)).toHaveCount(0);
  await expect(narrator.getByText("Still to choose: Ben")).toBeVisible();

  await narrator.getByRole("button", { name: "Close the choice and reveal it" }).click();
  for (const page of [ana, ben, cai]) {
    await expect(line(page, "The secret choice is closed.")).toBeVisible();
    await expect(page.getByRole("group", { name: question })).toHaveCount(0);
  }
  for (const page of [ben, cai]) await expect(page.getByText(/Ana chose/)).toHaveCount(0);
  await expect(line(narrator, "Not everyone chose to live.")).toBeVisible();
  await check(ben);
});

test("the Narrator pauses the game, and carries on by keyboard", async ({ browser }) => {
  const { narrator, players } = await seated(browser);
  const [ana] = players;
  if (!ana) throw new Error("a player");
  await narrator.getByRole("button", { name: "Start the game" }).click();
  await narrator.getByRole("button", { name: "Pause the game" }).click();
  for (const page of [narrator, ana]) {
    await expect(page.getByText("The game is paused.", { exact: true }).first()).toBeVisible();
  }
  await expect(ana.getByText(/The Narrator carries on when everyone's ready/)).toBeVisible();
  await check(ana);
  await check(narrator);
  await narrator.getByRole("button", { name: "Carry on" }).focus();
  await narrator.keyboard.press("Enter");
  await expect(ana.getByText(/Timers have stopped/)).toHaveCount(0);
  await expect(narrator.getByRole("button", { name: "Pause the game" })).toBeVisible();
});

test("a countdown to point is shown to everyone, and the server reveals it when time runs out", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  const { narrator, players } = await seated(browser);
  const [ana, ben, cai] = players;
  if (!ana || !ben || !cai) throw new Error("three players");
  await narrator.getByRole("button", { name: "Start the game" }).click();
  await expect(narrator.getByRole("heading", { level: 1, name: "Setting up" })).toBeVisible();
  await narrator.getByText("Secret choices", { exact: true }).click();
  await choose(
    narrator,
    "Start a secret choice: what kind?",
    "Everyone points before a countdown runs out",
  );
  const who = narrator.getByRole("group", { name: "Who points on the countdown?" });
  for (const name of ["Ana", "Ben", "Cai"]) {
    await who.getByRole("button", { name, exact: true }).click();
  }
  await who.getByRole("button", { name: "Confirm" }).click();

  // Everyone sees the countdown, named for what it's for.
  for (const page of [narrator, ana, ben, cai]) {
    await expect(page.getByText("Countdown to point")).toBeVisible();
    await expect(page.getByRole("timer")).toHaveText(/^0:[012]\d$/);
  }
  await check(cai);

  // Its bar moves smoothly only at full motion: asking for less motion makes it step instead.
  const moves = (page: Page) =>
    page
      .locator(".board__timer-bar > span")
      .evaluate((bar) => getComputedStyle(bar).transitionProperty);
  expect(await moves(ben)).toContain("inline-size");
  await cai.emulateMedia({ reducedMotion: "reduce" });
  await expect.poll(() => moves(cai)).not.toContain("inline-size");

  // Ana points by keyboard, and nobody else learns where.
  const question = "Point at someone before the countdown runs out";
  const ask = ana.getByRole("group", { name: question });
  await ask.getByRole("button", { name: "Cai", exact: true }).focus();
  await ana.keyboard.press("Enter");
  await ask.getByRole("button", { name: "Confirm" }).focus();
  await ana.keyboard.press("Enter");
  const line = (page: Page, text: string) => page.getByRole("listitem").filter({ hasText: text });
  await expect(line(ana, "Ana chose: Cai")).toBeVisible();
  for (const page of [ben, cai]) await expect(page.getByText(/Ana chose/)).toHaveCount(0);

  // Nobody closes it: the server does when time runs out, and everyone sees the pointing.
  for (const page of [narrator, ana, ben, cai]) {
    await expect(line(page, "Who pointed where:")).toBeVisible({ timeout: 60_000 });
    await expect(page.getByText("Countdown to point")).toHaveCount(0);
    await expect(page.getByRole("group", { name: question })).toHaveCount(0);
  }
  await check(ben);
});

test("a player who reloads or loses the internet comes back to the game", async ({ browser }) => {
  const { narrator, players } = await seated(browser);
  const [ana, ben] = players as [Page, Page];
  await deal(narrator, players);
  await ana.reload();
  await expect(ana.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  await expect(ana.getByText("You are the Werewolf.").first()).toBeVisible();

  // Playwright's offline mode leaves open WebSockets alone, so the page drops its own.
  await ben.context().setOffline(true);
  await ben.reload().catch(() => undefined);
  await onwards(narrator);
  await ben.context().setOffline(false);
  await ben.reload();
  await expect(ben.getByText("Step 2 of")).toBeVisible();
});

test("someone who joins during a game watches until the Narrator seats them", async ({
  browser,
}) => {
  const { narrator, link, players } = await seated(browser);
  const [ana] = players as [Page];
  await deal(narrator, players);

  const gus = await person(browser, link);
  await giveAge(gus, 30);
  await gus.getByLabel("Your name").fill("Gus");
  await gus.getByRole("button", { name: "Join" }).click();
  await expect(gus.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  await expect(
    gus.getByText("You're watching the game. The Narrator will give you a seat."),
  ).toBeVisible();
  await check(gus);

  const waiting = narrator.getByRole("region", { name: "Waiting for a seat" });
  // They sit last, unless the Narrator says otherwise.
  const where = waiting.getByLabel("Where Gus sits");
  await expect(where.locator("option:checked")).toHaveText("After Eli");
  await check(narrator);
  await waiting.getByRole("button", { name: "Seat Gus" }).click();
  await expect(waiting).toHaveCount(0);
  await expect(gus.getByText("You're watching the game.")).toHaveCount(0);
  await expect(ana.getByText("Gus", { exact: true }).first()).toBeVisible();

  // Taken out of the game, Gus watches again, and can be seated again.
  await narrator
    .getByRole("region", { name: "Players" })
    .getByRole("button", { name: "Gus" })
    .click();
  await narrator.getByText("Correct something").click();
  await narrator.getByRole("button", { name: "Take Gus out of the game" }).click();
  await expect(gus.getByText("You're watching the game.")).toBeVisible();
  await expect(narrator.getByRole("button", { name: "Seat Gus" })).toBeVisible();
});

test("the Narrator gives a player's seat to someone waiting once they've gone", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  const { narrator, link, players } = await seated(browser);
  const [ana] = players as [Page];
  await narrator.getByRole("button", { name: "Start the game" }).click();
  await narrator.getByRole("button", { name: "Deal at random" }).click();
  await narrator.getByRole("button", { name: "Show everyone their role" }).click();
  const role = ana.getByText(/^You are the /).first();
  await expect(role).toBeVisible();
  const told = (await role.textContent()) ?? "";
  const gus = await person(browser, link);
  await giveAge(gus, 30);
  await gus.getByLabel("Your name").fill("Gus");
  await gus.getByRole("button", { name: "Join" }).click();
  await expect(gus.getByText("You're watching the game.")).toBeVisible();
  await ana.close();

  const where = narrator.getByLabel("Where Gus sits");
  await expect(where.getByRole("option", { name: "In Ana's seat" })).toBeAttached({
    timeout: 30_000,
  });
  await where.selectOption({ label: "In Ana's seat" });
  await check(narrator);
  await narrator.getByRole("button", { name: "Seat Gus" }).click();
  await expect(gus.getByText(told).first()).toBeVisible();
});

test("the Narrator hands the game to a player, who gives up their seat", async ({ browser }) => {
  test.setTimeout(120_000);
  const { narrator, players } = await seated(browser);
  const [ana, ben] = players as [Page, Page];
  await narrator.getByRole("button", { name: "Start the game" }).click();
  await narrator.getByRole("button", { name: "Deal at random" }).click();
  await narrator.getByRole("button", { name: "Show everyone their role" }).click();
  await expect(ana.getByText(/^You are the /).first()).toBeVisible();
  await narrator.getByLabel("Hand the game over to").selectOption({ label: "Ana" });
  await check(narrator);
  await narrator.getByRole("button", { name: "Hand over to Ana" }).click();

  const running = { level: 2, name: "Who's running the game" };
  await expect(ana.getByRole("heading", running)).toBeVisible();
  await expect(ana.getByRole("heading", { level: 1 })).toBeFocused();
  await expect(ana.getByRole("button", { name: "Close this room" })).toBeVisible();
  await check(ana);
  await expect(ben.getByText("Ana is leading the game now.")).toBeVisible();
  await expect(ben.getByRole("heading", running)).toHaveCount(0);

  // Whoever led still helps, and can stop by keyboard. Then they only watch.
  await expect(narrator.getByRole("button", { name: "Close this room" })).toHaveCount(0);
  await check(narrator);
  await narrator.getByRole("button", { name: "Stop running the game" }).focus();
  await narrator.keyboard.press("Enter");
  await expect(narrator.getByText("You're watching the game.")).toBeVisible();
  await expect(narrator.getByRole("heading", { level: 1 })).toBeFocused();
  await expect(narrator.getByRole("heading", running)).toHaveCount(0);
});

test("a room open in too many tabs closes the oldest, which can come back", async ({ browser }) => {
  const { narrator, link } = await openRoom(browser);
  const tabs: Page[] = [];
  for (let i = 0; i < 4; i += 1) {
    const tab = await narrator.context().newPage();
    await tab.goto(link);
    await expect(tab.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
    tabs.push(tab);
  }
  await expect(narrator.getByText("open in too many places")).toBeVisible();
  await (tabs[0] as Page).close();
  await narrator.getByRole("button", { name: "Try again" }).click();
  await expect(narrator.getByLabel("Invite link")).toBeVisible();
});

test("the lobby can be arranged with the keyboard", async ({ browser }) => {
  const { narrator, players } = await seated(browser);
  const down = narrator.getByRole("button", { name: "Move Ana down" });
  await down.focus();
  await narrator.keyboard.press("Enter");
  const first = narrator.getByRole("listitem").filter({ hasText: "Remove Ben" });
  await expect(first.getByRole("button", { name: "Move Ben up" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  await expect(down).toBeFocused();
  await narrator.getByRole("button", { name: "Remove Eli" }).click();
  await narrator.getByRole("button", { name: "Really remove Eli?" }).click();
  await expect(narrator.getByRole("heading", { name: "4 players" })).toBeVisible();
  await expect((players[4] as Page).getByText("You're no longer in this room.")).toBeVisible();
  await narrator.getByRole("button", { name: "Start the game" }).click();
  await expect(narrator.getByText("This game needs at least 5 players.")).toBeVisible();
});

test("someone with a wrong link or a taken name is told why", async ({ browser }) => {
  const { link } = await openRoom(browser);
  await join(browser, link, "Ana");
  const twin = await person(browser, link);
  await giveAge(twin, 30);
  await twin.getByRole("button", { name: "Join" }).click();
  await expect(twin.getByRole("alert")).toContainText("Enter a name");
  await twin.getByLabel("Your name").fill("ana");
  await twin.getByRole("button", { name: "Join" }).click();
  await expect(twin.getByRole("alert")).toContainText("already has that name");
  const lost = await person(browser, `/online/${"0".repeat(32)}`);
  await giveAge(lost, 30);
  await lost.getByLabel("Your name").fill("Ana");
  await lost.getByRole("button", { name: "Join" }).click();
  await expect(lost.getByRole("alert")).toContainText("no room here");
});

test("everyone gives their age first, and a room lets in only its audience", async ({
  browser,
}) => {
  const { narrator, link } = await openRoom(browser);
  await expect(narrator.getByText("Who it's for: Everyone 13 and over.")).toBeVisible();
  const teen = await join(browser, link, "Ana", 13);
  await expect(narrator.getByRole("heading", { name: "1 player" })).toBeVisible();
  // Nobody's age is shown to anyone.
  for (const page of [narrator, teen]) {
    await expect(page.getByRole("main")).not.toContainText(/13-15|16-17|18\+|years old/);
  }

  // Too young to play here: told plainly, without a word about age, and not again for a day.
  const child = await person(browser, link);
  await giveAge(child, 12);
  await child.getByLabel("Your name").fill("Kit");
  await child.getByRole("button", { name: "Join" }).click();
  await expect(child.getByRole("alert")).toHaveText("Sorry, you can't play here.");
  await expect(child.getByRole("main")).not.toContainText(/\bage\b|old|young|13|born/i);
  await child.goto("/online");
  await expect(child.getByRole("alert")).toHaveText("Sorry, you can't play here.");
  await expect(narrator.getByRole("heading", { name: "1 player" })).toBeVisible();

  // A room for adults turns away a 17-year-old, from that room only.
  const adults = await openRoom(browser, "Adults only, 18 and over");
  await expect(adults.narrator.getByText("Who it's for: Adults only, 18 and over.")).toBeVisible();
  const older = await person(browser, adults.link);
  await giveAge(older, 17);
  await older.getByLabel("Your name").fill("Lou");
  await older.getByRole("button", { name: "Join" }).click();
  await expect(older.getByRole("alert")).toHaveText("Sorry, you can't join this room.");
  await older.goto(link);
  await expect(older.getByRole("heading", { level: 1, name: "Before you join" })).toBeVisible();
  await join(browser, adults.link, "Mo", 18);
  await expect(adults.narrator.getByRole("heading", { name: "1 player" })).toBeVisible();
});

test("the age screen works by keyboard", async ({ browser }) => {
  const { link } = await openRoom(browser);
  const page = await person(browser, link);
  const month = page.getByLabel("Month");
  await month.focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect(month).toHaveValue("2");
  await page.keyboard.press("Tab");
  await expect(page.getByLabel("Year")).toBeFocused();
  await page.keyboard.type(born(25).year);
  await page.keyboard.press("Enter");
  // The next step starts from its heading.
  await expect(page.getByRole("heading", { level: 1, name: "Join the room" })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(page.getByLabel("Your name")).toBeFocused();
  await page.keyboard.type("Ana");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { level: 1, name: "The lobby" })).toBeFocused();
});

for (const colorScheme of ["dark", "light"] as const) {
  for (const width of [1280, 320]) {
    test(`every screen is accessible, ${colorScheme} at ${width}px`, async ({ browser }) => {
      const { narrator, link, players } = await seated(browser);
      const visitor = await person(browser, link);
      const player = players[0] as Page;
      const all = [narrator, player];
      for (const page of [...all, visitor]) {
        await page.emulateMedia({ colorScheme });
        await page.setViewportSize({ width, height: 900 });
        await check(page);
      }
      await visitor.goto("/online");
      await check(visitor);
      // The problem on the age screen, the next step with who the room is for, and a refusal.
      await visitor.getByRole("button", { name: "Continue" }).click();
      await check(visitor);
      await giveAge(visitor, 12);
      await check(visitor);
      await visitor.getByLabel("Your name").fill("Kit");
      await visitor.getByRole("button", { name: "Open a room" }).click();
      await expect(visitor.getByRole("alert")).toHaveText("Sorry, you can't play here.");
      await check(visitor);
      await visitor.goto("/");
      await check(visitor);
      await deal(narrator, players);
      for (const page of all) await check(page);
      await narrator.getByText("Answer for a player").click();
      await check(narrator);
      for (let step = 1; step <= 3; step += 1) {
        await expect(narrator.getByText(`Step ${step} of 3`)).toBeVisible();
        await onwards(narrator);
      }
      await expect(player.getByRole("timer")).toBeVisible();
      for (const page of all) await check(page);
      await narrator.getByRole("button", { name: /End the discussion/ }).click();
      await choose(player, "Who should be voted out?", "Ben");
      for (const page of all) await check(page);
    });
  }
}

test("a player reports someone without anyone else in the room knowing", async ({ browser }) => {
  const { narrator, link } = await openRoom(browser);
  const ana = await join(browser, link, "Ana");
  const ben = await join(browser, link, "Ben");
  await expect(ana.getByText("Ben", { exact: true })).toBeVisible();
  // The chat comes just after the lobby.
  for (const page of [narrator, ben]) {
    await expect(page.getByRole("heading", { name: "Chat", exact: true })).toBeVisible();
    await expect(page.getByText("Nothing yet.")).toBeVisible();
  }
  const before = [
    await narrator.locator("main").innerText(),
    await ben.locator("main").innerText(),
  ];

  await ana.getByRole("button", { name: "Report Ben" }).click();
  await expect(ana.getByRole("heading", { name: "Report someone" })).toBeFocused();
  await expect(ana.getByLabel("Who is it about?")).toHaveValue(/person/);
  await check(ana);
  await ana.getByLabel("What's wrong?").selectOption("threats");
  await expect(ana.getByText(/call your local emergency number/)).toBeVisible();
  await ana.getByLabel(/What happened/).fill("Said it twice.");
  await ana.getByRole("button", { name: "Send the report" }).click();
  await expect(ana.getByText(/Your report was received/)).toBeFocused();
  await check(ana);
  await ana.getByRole("button", { name: "Back to the room" }).click();
  await expect(ana.getByRole("button", { name: "Report Ben" })).toBeFocused();

  const after = [await narrator.locator("main").innerText(), await ben.locator("main").innerText()];
  expect(after).toEqual(before);
});
