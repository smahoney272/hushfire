import { expect, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { deal, join, openRoom, seated } from "./table";
import { test } from "./test";

const chat = (page: Page) => page.getByRole("region", { name: "Chat", exact: true });

/** Writes in a channel, by keyboard, after opening it. */
async function write(page: Page, channel: string, words: string) {
  await openChannel(page, channel);
  await page.getByLabel(`Write in ${channel}`).fill(words);
  await page.keyboard.press("Enter");
  await expect(page.getByLabel(`Write in ${channel}`)).toHaveValue("");
}
const openChannel = (page: Page, channel: string) =>
  chat(page)
    .getByRole("group", { name: "Channels" })
    .getByRole("button", { name: new RegExp(`^${channel}`) })
    .click();

test("a werewolf's words reach the Narrator and nobody else", async ({ browser }) => {
  const { narrator, players } = await seated(browser);
  const [ana, ben, cai] = players as [Page, Page, Page];
  await write(ben, "The room", "Evening all");
  for (const page of [narrator, ana, cai]) {
    await expect(chat(page).getByText("Evening all", { exact: true })).toBeVisible();
  }
  await deal(narrator, players);

  // Everyone sees the square, and only the werewolf and the Narrator that there's a pack to write to.
  await expect(chat(ben).getByRole("button", { name: /^Village square/ })).toBeVisible();
  await expect(chat(ben).getByRole("button", { name: /^The pack/ })).toHaveCount(0);
  await write(ana, "The pack", "Eli tonight");
  await openChannel(narrator, "The pack");
  await expect(chat(narrator).getByText("Eli tonight", { exact: true })).toBeVisible();
  await chat(ana).getByLabel("Claim a role").selectOption("Seer");
  await write(ana, "The pack", "I'll say this tomorrow");
  await expect(chat(ana).getByLabel("Claim a role")).toHaveValue("");
  await expect(chat(narrator).getByText("Claims to be: Seer.", { exact: true })).toBeVisible();
  await expect(chat(narrator).getByLabel("Claim a role")).toHaveCount(0);

  // The Narrator turns the pack's channel off, and only the werewolf sees it go.
  await chat(narrator).getByRole("button", { name: "Turn off The pack" }).press("Enter");
  await expect(chat(ana).getByRole("button", { name: /^The pack/ })).toHaveCount(0);
  await check(narrator);
  await chat(narrator).getByRole("button", { name: "Turn on The pack" }).press("Enter");
  await openChannel(ana, "The pack");
  await expect(chat(ana).getByText("Eli tonight", { exact: true })).toBeVisible();

  // The line to the Narrator is each player's own.
  await write(ben, "You and the Narrator", "Can I look at myself?");
  await openChannel(narrator, "Ben, in private");
  await expect(chat(narrator).getByText("Can I look at myself?", { exact: true })).toBeVisible();
  await expect(chat(cai).getByRole("button", { name: /^You and the Narrator/ })).toBeVisible();
  for (const page of [ben, cai]) await expect(page.getByText("Eli tonight")).toHaveCount(0);
  for (const page of [ben, cai]) await expect(page.getByText(/^Claims to be/)).toHaveCount(0);
  await expect(cai.getByText("Can I look at myself?")).toHaveCount(0);
  for (const page of [narrator, ana]) await check(page);
});

test("the Narrator takes a message down and mutes, and a player reports", async ({ browser }) => {
  const { narrator, link } = await openRoom(browser);
  const ana = await join(browser, link, "Ana");
  const ben = await join(browser, link, "Ben");
  await write(ben, "The room", "Something nasty");
  await expect(chat(ana).getByText("Something nasty", { exact: true })).toBeVisible();

  // A slip can be put right, and everyone sees that it was changed.
  await chat(ben).getByText("More").click();
  await chat(ben).getByRole("button", { name: "Change it" }).click();
  await chat(ben).getByLabel("Change your message").fill("Something nastier");
  await check(ben);
  await ben.keyboard.press("Enter");
  await expect(chat(ben).getByText("More")).toBeFocused();
  await expect(chat(ana).getByText("Something nastier", { exact: true })).toBeVisible();
  await expect(chat(ana).getByText(/edited/)).toBeVisible();

  // A reaction says who gave it, and whoever else agrees joins it with one press.
  await chat(ana).getByText("More").click();
  await chat(ana).getByRole("button", { name: "Disagree", exact: true }).press("Enter");
  await chat(narrator).getByRole("button", { name: "1 Disagree: Ana" }).press("Enter");
  await expect(chat(ben).getByRole("button", { name: "2 Disagree: Nia and Ana" })).toBeVisible();
  await check(ana);
  await chat(ana).getByText("More").click();

  await chat(ana).getByText("More").click();
  await chat(ana).getByRole("button", { name: "Report it" }).click();
  await expect(ana.getByRole("heading", { name: "Report a message" })).toBeFocused();
  await check(ana);
  await ana.getByLabel("What's wrong?").selectOption("abuse");
  await ana.getByRole("button", { name: "Send the report" }).click();
  await expect(ana.getByText(/Your report was received/)).toBeFocused();
  await ana.getByRole("button", { name: "Back to the room" }).click();

  await chat(narrator).getByText("More").click();
  await chat(narrator).getByRole("button", { name: "Mute Ben" }).click();
  await expect(chat(ben).getByText(/^The Narrator has muted you/)).toBeVisible();
  await expect(chat(ben).getByRole("textbox")).toHaveCount(0);
  await chat(narrator).getByRole("button", { name: "Take it down" }).click();
  for (const page of [ana, ben]) {
    await expect(chat(page).getByText("Taken down by the Narrator.")).toBeVisible();
    await expect(chat(page).getByText("Something nastier")).toHaveCount(0);
  }
  await check(ben);
});

test("the Narrator slows the chat down, and everyone else waits", async ({ browser }) => {
  const { narrator, link } = await openRoom(browser);
  const ana = await join(browser, link, "Ana");
  await expect(chat(ana).getByText("Rules for the chat")).toHaveCount(0);
  await chat(narrator).getByText("Rules for the chat").click();
  await chat(narrator).getByLabel("Slow mode").selectOption("One message every 60 seconds");
  await expect(chat(narrator).getByText(/because people under 18 can join/)).toBeVisible();
  await check(narrator);
  await chat(narrator).getByRole("button", { name: "Save the chat's rules" }).click();
  for (const page of [narrator, ana]) {
    await expect(chat(page).getByText(/^Slow mode is on: one message every 60/)).toBeVisible();
  }
  await write(ana, "The room", "One");
  await ana.getByLabel("Write in The room").fill("Two");
  await ana.keyboard.press("Enter");
  await expect(chat(ana).getByRole("alert")).toHaveText(/^Slow mode is on/);
  await check(ana);
  for (const words of ["Take", "your time"]) await write(narrator, "The room", words);
});

test("someone is mentioned by keyboard, and sees that they are", async ({ browser }) => {
  const { narrator, link } = await openRoom(browser);
  const ana = await join(browser, link, "Ana");
  const ben = await join(browser, link, "Ben");
  await ana.getByLabel("Write in The room").focus();
  await ana.keyboard.type("Is it @b");
  await expect(chat(ana).getByRole("button", { name: "@Ben" })).toBeVisible();
  await check(ana);
  await ana.keyboard.press("Tab");
  await ana.keyboard.press("Enter");
  await expect(ana.getByLabel("Write in The room")).toBeFocused();
  await ana.keyboard.type("or not?");
  await ana.keyboard.press("Enter");
  await expect(chat(ben).getByText("· mentions you")).toBeVisible();
  await expect(chat(narrator).getByText("@Ben", { exact: true })).toBeVisible();
  await expect(chat(narrator).getByText("· mentions you")).toHaveCount(0);
  await check(ben);
});

test("two players talk in a side room, and a third knocks", async ({ browser }) => {
  const { narrator, players } = await seated(browser);
  const [ana, ben, cai] = players as [Page, Page, Page];
  await narrator.getByRole("button", { name: "Start the game" }).click();
  const side = (page: Page) => page.getByRole("region", { name: "Side rooms", exact: true });
  await expect(side(ana)).toHaveCount(0);
  await openChannel(narrator, "Side rooms");
  await chat(narrator).getByRole("button", { name: "Turn on Side rooms" }).press("Enter");

  await side(ana).getByText("Talk privately").press("Enter");
  await side(ana).getByRole("checkbox", { name: "Ben" }).press("Space");
  await check(ana);
  await side(ana).getByRole("button", { name: "Ask them in" }).press("Enter");
  await expect(side(ben).getByText("They've asked you in.")).toBeVisible();
  await check(ben);
  await side(ben).getByRole("button", { name: "Go into side room 1" }).press("Enter");
  await expect(side(ben).getByText("You're in here.")).toBeVisible();
  await write(ana, "Side rooms", "I trust you");
  await openChannel(ben, "Side rooms");
  await expect(chat(ben).getByText("I trust you", { exact: true })).toBeVisible();
  await expect(chat(ben).getByText("With Ana", { exact: true })).toBeVisible();

  // Everyone else sees who's there, and not what they say.
  for (const page of [narrator, cai]) {
    await expect(side(page).getByText("Ana and Ben.")).toBeVisible();
    await expect(page.getByText("I trust you")).toHaveCount(0);
  }
  await side(cai).getByRole("button", { name: "Knock at side room 1" }).press("Enter");
  const knock = side(ben).getByRole("group", { name: "Cai is knocking." });
  await expect(knock).toBeVisible();
  await check(ben);
  await knock.getByRole("button", { name: "Let Cai in" }).press("Enter");
  await expect(side(cai).getByText("You're in here.")).toBeVisible();
  await check(cai);
  await check(narrator);
  await side(narrator)
    .getByRole("button", { name: /^Call everyone back/ })
    .press("Enter");
  const warning = side(cai).getByText(/^Everyone is being called back/);
  await expect(warning.first()).toBeVisible();
  await expect(side(cai).getByText("Nobody is in a side room.")).toBeVisible({ timeout: 15_000 });
  await side(narrator).getByText("Who has talked with whom").press("Enter");
  await expect(side(narrator).getByText(/Ana, Ben, and Cai, /)).toBeVisible();
  await check(narrator);
});

test("a player whispers to a neighbour, and the table sees only that", async ({ browser }) => {
  const { narrator, players } = await seated(browser);
  const [ana, ben, cai] = players as [Page, Page, Page];
  await narrator.getByRole("button", { name: "Start the game" }).click();
  await openChannel(narrator, "Whispers");
  await chat(narrator).getByRole("button", { name: "Turn on Whispers" }).press("Enter");

  await openChannel(ana, "Whispers");
  await chat(ana).getByLabel("Whisper to").selectOption("Ben");
  await check(ana);
  await write(ana, "Whispers", "I trust you");
  await openChannel(ben, "Whispers");
  await expect(chat(ben).getByText("I trust you", { exact: true })).toBeVisible();
  await expect(chat(ben).getByText("With Ana", { exact: true })).toBeVisible();
  for (const page of [narrator, cai]) {
    await expect(chat(page).getByText("Ana is whispering to Ben.")).toBeVisible();
    await expect(page.getByText("I trust you")).toHaveCount(0);
  }
  await expect(chat(ben).getByText("Ana is whispering to Ben.")).toHaveCount(0);
  await check(narrator);
  await check(ben);
});

test("the Narrator talks to two players, and nobody else sees it", async ({ browser }) => {
  const { narrator, players } = await seated(browser);
  const [ana, ben, cai] = players as [Page, Page, Page];
  await narrator.getByRole("button", { name: "Start the game" }).click();
  await chat(narrator).getByText("Talk to several players in private").press("Enter");
  for (const name of ["Ana", "Ben"]) {
    await chat(narrator).getByRole("checkbox", { name }).press("Space");
  }
  await check(narrator);
  await chat(narrator).getByRole("button", { name: "Start a private talk" }).press("Enter");
  const talk = "Private talk: Ana and Ben";
  await write(narrator, talk, "You two know each other");
  for (const page of [ana, ben]) {
    await openChannel(page, talk);
    await expect(chat(page).getByText("You two know each other", { exact: true })).toBeVisible();
  }
  await write(ben, talk, "Hello Ana");
  await expect(chat(ana).getByText("Hello Ana", { exact: true })).toBeVisible();
  await check(ana);
  await expect(chat(cai).getByRole("button", { name: /^Private talk/ })).toHaveCount(0);
  await expect(cai.getByText("Hello Ana")).toHaveCount(0);
  await chat(narrator).getByRole("button", { name: "End this private talk" }).press("Enter");
  await expect(chat(ana).getByText(/^This private talk is over/)).toBeVisible();
  await check(narrator);
});
