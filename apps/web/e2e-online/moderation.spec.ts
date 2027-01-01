import { readFile } from "node:fs/promises";
import { expect, type Browser, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person, signUp } from "./people";
import { hire } from "./server";
import { test } from "./test";

async function enter(browser: Browser, url: string, name: string, go: string): Promise<Page> {
  const page = await person(browser, url);
  await giveAge(page, 30);
  await page.getByLabel("Your name").fill(name);
  await page.getByRole("button", { name: go }).click();
  await expect(page.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
  return page;
}

test("a report is claimed and acted on, the person is told why, and their appeal is heard", async ({
  browser,
}) => {
  const mo = await person(browser, "/sign-in");
  await hire(await signUp(mo), "operator");

  const nia = await enter(browser, "/online", "Nia", "Open a room");
  const link = await nia.getByLabel("Invite link").inputValue();
  const ana = await enter(browser, link, "Ana", "Join");
  const ben = await enter(browser, link, "Ben", "Join");

  await ana.getByRole("button", { name: "Report Ben" }).click();
  await ana.getByLabel("What's wrong?").selectOption("abuse");
  const said = `He shouted at me. ${crypto.randomUUID()}`;
  await ana.getByLabel(/What happened/).fill(said);
  await ana.getByRole("button", { name: "Send the report" }).click();
  const report = await ana.getByRole("link", { name: /your report/ }).getAttribute("href");
  await ana.getByRole("button", { name: "Back to the room" }).click();

  // The report's id is its case's. Other tests' reports may be waiting too.
  const id = report?.split("/").at(-1) ?? "";
  await mo.goto("/moderation");
  await check(mo);
  await mo.locator(`a[href="/moderation/${id}"]`).click();
  await expect(mo.getByText(said)).toBeVisible();
  await expect(mo.getByText("About: Ben")).toBeVisible();
  await mo.getByRole("button", { name: "Claim the case" }).click();
  await expect(mo.getByRole("heading", { name: "What to do" })).toBeFocused();
  await mo.setViewportSize({ width: 320, height: 800 });
  await check(mo);

  // A warning is on Ben's screen at once, and on nobody else's.
  const act = async (kind: string, reason: string) => {
    await mo.getByLabel("What will you do?").selectOption(kind);
    await mo.getByLabel("Why?", { exact: true }).fill(reason);
    await mo.getByRole("button", { name: "Do it" }).click();
    // In the case's history, so the server has done it. The box they typed it in has the words too.
    await expect(mo.getByRole("blockquote").filter({ hasText: reason })).toBeVisible();
  };
  await act("warning", "Please stop shouting.");
  await expect(ben.getByText("Please stop shouting.")).toBeVisible();
  await check(ben);
  for (const page of [nia, ana]) {
    await expect(page.getByText("Please stop shouting.")).toHaveCount(0);
  }
  await ben.getByRole("button", { name: "I've read this" }).click();
  await expect(ben.getByText("Please stop shouting.")).toHaveCount(0);

  await act("remove-from-game", "You were warned.");
  await expect(ben.getByText("A moderator has taken you out of this room.")).toBeVisible();
  await expect(ben.getByText("You were warned.")).toBeVisible();
  await check(ben);
  await expect(nia.getByRole("heading", { name: "1 player" })).toBeVisible();

  // Ben appeals from the link, with no account.
  const decision = await ben.getByRole("link", { name: /appeal/ }).getAttribute("href");
  await ben.goto(decision ?? "");
  await ben.getByLabel("Why was it wrong?").fill("I was in character.");
  await check(ben);
  await ben.getByRole("button", { name: "Send the appeal" }).click();
  await expect(ben.getByText(/You appealed on/)).toBeVisible();

  await mo.getByLabel(/should the people who reported it/).fill("Thank you. We've dealt with it.");
  await mo.getByRole("button", { name: "Close the case" }).click();
  await expect(mo.getByText("It's closed.", { exact: true })).toBeVisible();
  await ana.goto(report ?? "");
  await expect(ana.getByText("Thank you. We've dealt with it.")).toBeVisible();
  await check(ana);
});

test("an adult reported for child safety is held, told so, and freed when the case closes", async ({
  browser,
}) => {
  const mo = await person(browser, "/sign-in");
  await hire(await signUp(mo), "operator");
  const ben = await person(browser, "/sign-in");
  await signUp(ben);

  const nia = await enter(browser, "/online", "Nia", "Open a room");
  await ben.goto(await nia.getByLabel("Invite link").inputValue());
  await giveAge(ben, 30);
  await ben.getByLabel("Your name").fill("Ben");
  await ben.getByRole("button", { name: "Join" }).click();
  await expect(ben.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();

  await nia.getByRole("button", { name: "Report Ben" }).click();
  await nia.getByLabel("What's wrong?").selectOption("child-safety");
  await nia.getByLabel(/What happened/).fill("Ben asked me where I live.");
  await nia.getByRole("button", { name: "Send the report" }).click();
  const report = await nia.getByRole("link", { name: /your report/ }).getAttribute("href");

  // Ben can stay in the room, and reads why on their account's page.
  await expect(ben.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
  const held = "You can't contact people under 18 for now";
  await expect(ben.getByText(held)).toHaveCount(0);
  await ben.goto("/account");
  await expect(ben.getByText(held)).toBeVisible();
  await expect(ben.getByText("An automatic check did this.")).toBeVisible();
  await ben.setViewportSize({ width: 320, height: 800 });
  await check(ben);

  await mo.goto(`/moderation/${report?.split("/").at(-1) ?? ""}`);
  await expect(mo.getByText(/Until this case is closed, they can't send/)).toBeVisible();
  await mo.getByRole("button", { name: "Claim the case" }).click();
  await mo.getByLabel(/should the people who reported it/).fill("Thank you. We looked into it.");
  await mo.getByRole("button", { name: "Close the case" }).click();
  await expect(mo.getByText("It's closed.", { exact: true })).toBeVisible();
  await expect(mo.getByText(/Until this case is closed, they can't send/)).toHaveCount(0);
  await check(mo);

  await ben.reload();
  await expect(ben.getByText(/It was ended on/)).toBeVisible();
});

test("the Narrator locks the room, and nobody else can join", async ({ browser }) => {
  const nia = await enter(browser, "/online", "Nia", "Open a room");
  const link = await nia.getByLabel("Invite link").inputValue();
  const ana = await enter(browser, link, "Ana", "Join");
  await nia.getByRole("button", { name: "Lock the room" }).click();
  await expect(ana.getByText("The room is locked. Nobody else can join.")).toBeVisible();
  await check(nia);

  const ben = await person(browser, link);
  await giveAge(ben, 30);
  await ben.getByLabel("Your name").fill("Ben");
  await ben.getByRole("button", { name: "Join" }).click();
  await expect(ben.getByRole("alert")).toContainText("This room is locked");
  await nia.getByRole("button", { name: "Unlock the room" }).click();
  await expect(ana.getByText("The room is locked. Nobody else can join.")).toHaveCount(0);
  await ben.getByRole("button", { name: "Join" }).click();
  await expect(ben.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
});

test("an operator hands a case over, and finds it again once it's closed", async ({ browser }) => {
  const mo = await person(browser, "/sign-in");
  await hire(await signUp(mo), "operator");
  const ben = await person(browser, "/sign-in");
  await signUp(ben);
  const nia = await enter(browser, "/online", "Nia", "Open a room");
  const link = await nia.getByLabel("Invite link").inputValue();
  const ana = await enter(browser, link, "Ana", "Join");
  await ben.goto(link);
  await giveAge(ben, 30);
  await ben.getByLabel("Your name").fill("Ben");
  await ben.getByRole("button", { name: "Join" }).click();
  await expect(ben.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();

  await ana.getByRole("button", { name: "Report Ben" }).click();
  await ana.getByLabel("What's wrong?").selectOption("child-safety");
  await ana.getByLabel(/What happened/).fill("He asked where I live.");
  await ana.getByRole("button", { name: "Send the report" }).click();
  const report = await ana.getByRole("link", { name: /your report/ }).getAttribute("href");
  const id = report?.split("/").at(-1) ?? "";

  await mo.goto(`/moderation/${id}`);
  await mo.getByRole("button", { name: "Claim the case" }).click();
  await mo.setViewportSize({ width: 320, height: 800 });
  await mo.getByText("Report it to the police or someone else outside").click();
  await check(mo);
  await mo.getByLabel("Why do you need the evidence?").fill("For the police.");
  const downloading = mo.waitForEvent("download");
  await mo.getByRole("button", { name: "Download the evidence" }).click();
  const file = await downloading;
  expect(file.suggestedFilename()).toBe(`case-${id}.json`);
  const saved = JSON.parse(await readFile(await file.path(), "utf8")) as {
    account: { now: { sign_in_methods: { kind: string }[] } };
    reports: { words: string }[];
  };
  expect(saved.reports[0]?.words).toBe("He asked where I live.");
  expect(saved.account.now.sign_in_methods[0]?.kind).toBe("passkey");

  await mo.getByLabel(/Their reference number/).fill("CAD 12");
  await mo.getByRole("button", { name: "Record it" }).click();
  await expect(mo.getByText("Reference: CAD 12")).toBeVisible();
  await check(mo);
  await mo.getByLabel(/should the people who reported it/).fill("Thank you.");
  await mo.getByRole("button", { name: "Close the case" }).click();
  await expect(mo.getByText("It's closed.", { exact: true })).toBeVisible();

  await mo.goto("/moderation");
  await expect(mo.getByRole("heading", { name: /closed cases? on hold/ })).toBeVisible();
  await check(mo);
  await mo.locator(`a[href="/moderation/${id}"]`).click();
  await expect(mo.getByText("Reference: CAD 12")).toBeVisible();
});

/** Ana's space, with Nia, Ben and Cy in its room, and someone from the instance's team. */
async function spaceWithRoom(browser: Browser) {
  const op = await person(browser, "/sign-in");
  await hire(await signUp(op), "operator");
  const ana = await person(browser, "/sign-in");
  await signUp(ana);
  await ana.goto("/spaces");
  await ana.getByLabel("The space's name").fill("Night Owls");
  await ana.getByLabel("What you're called here").fill("Ana");
  await ana.getByRole("button", { name: "Make it" }).click();
  await ana.getByRole("button", { name: "Make a link" }).click();
  const link = await ana.getByLabel("Invite link").inputValue();
  const join = async (name: string) => {
    const page = await person(browser, "/sign-in");
    await signUp(page);
    await page.goto(link);
    await page.getByLabel("What you're called here").fill(name);
    await page.getByRole("button", { name: "Join" }).click();
    await expect(page.getByRole("heading", { level: 1, name: "Night Owls" })).toBeVisible();
    return page;
  };
  const nia = await join("Nia");
  const ben = await join("Ben");
  const cy = await join("Cy");
  await ana.reload();
  await ana.getByText("Change Nia").click();
  const nias = ana.getByRole("group", { name: "What Nia can do" });
  await nias.getByRole("checkbox", { name: /^Narrator/ }).click();
  await expect(ana.getByText("Nia now has the role Narrator.")).toBeVisible();

  await nia.reload();
  await expect(nia.getByRole("heading", { name: "Reports and appeals" })).toHaveCount(0);
  await nia.getByRole("link", { name: "Open a room" }).click();
  await giveAge(nia, 30);
  await nia.getByRole("button", { name: "Open a room" }).click();
  const room = await nia.getByLabel("Invite link").inputValue();
  for (const [page, name] of [
    [ben, "Ben"],
    [cy, "Cy"],
  ] as const) {
    await page.goto(room);
    await giveAge(page, 30);
    await page.getByLabel("Your name").fill(name);
    await page.getByRole("button", { name: "Join" }).click();
    await expect(page.getByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
  }
  return { op, ana, nia, ben, cy, link };
}

test("a space's owner deals with a report from its room, and passes another up", async ({
  browser,
}) => {
  const { op, ana, nia, ben } = await spaceWithRoom(browser);
  const report = async (from: Page, whom: string, said: string) => {
    await from.getByRole("button", { name: `Report ${whom}` }).click();
    await from.getByLabel("What's wrong?").selectOption("abuse");
    await from.getByLabel(/What happened/).fill(said);
    await from.getByRole("button", { name: "Send the report" }).click();
    const kept = await from.getByRole("link", { name: /your report/ }).getAttribute("href");
    await from.getByRole("button", { name: "Back to the room" }).click();
    return `a[href="/moderation/${kept?.split("/").at(-1) ?? ""}"]`;
  };
  const first = await report(nia, "Ben", "He shouted at me.");
  const second = await report(ben, "Cy", "They shouted back.");

  await ana.setViewportSize({ width: 320, height: 800 });
  await ana.reload();
  await expect(ana.getByText("2 cases and appeals are waiting.")).toBeVisible();
  await check(ana);
  await ana.getByRole("link", { name: "See what's waiting" }).click();
  await expect(ana.getByRole("heading", { name: "2 cases" })).toBeVisible();
  await check(ana);
  await ana.locator(first).click();
  await ana.getByRole("button", { name: "Claim the case" }).click();
  await ana.getByLabel("What will you do?").selectOption("warning");
  await ana.getByLabel("Why?", { exact: true }).fill("Please stop shouting.");
  await ana.getByRole("button", { name: "Do it" }).click();
  await expect(ben.getByText("Please stop shouting.")).toBeVisible();
  await expect(ben.getByText("Where it counts: Night Owls")).toBeVisible();
  await check(ana);

  // The other's too much for the space, so it's the instance's.
  await ana.getByRole("link", { name: "All cases in Night Owls" }).click();
  await ana.locator(second).click();
  await ana.getByRole("button", { name: "Claim the case" }).click();
  await ana.getByText("Pass the case up").click();
  await check(ana);
  await ana.getByLabel("What should they know?").fill("I'm Cy's friend.");
  await ana.getByRole("button", { name: "Pass it up" }).click();
  await expect(ana.getByRole("heading", { name: "1 case" })).toBeVisible();
  await expect(ana.locator(second)).toHaveCount(0);

  await op.goto("/moderation");
  await check(op);
  await expect(op.locator(first)).toBeVisible();
  await op.locator(second).click();
  await expect(op.getByRole("blockquote").filter({ hasText: "I'm Cy's friend." })).toBeVisible();
});

test("a space's owner bans someone, and the instance's team hears the appeal", async ({
  browser,
}) => {
  const { op, ana, ben, link } = await spaceWithRoom(browser);
  await ana.setViewportSize({ width: 320, height: 800 });
  await ana.reload();
  // Ben's banned from the space, and out of its room at once.
  await ana.getByText("Ban Ben", { exact: true }).click();
  await check(ana);
  await ana.getByLabel("Why?", { exact: true }).fill("You were warned.");
  await ana.getByRole("button", { name: "Ban Ben now" }).click();
  await expect(ana.getByText("Ben is banned.")).toBeVisible();
  await expect(ben.getByText("You were banned", { exact: true })).toBeVisible();
  await expect(ben.getByText("You were warned.")).toBeVisible();
  const decision = await ben.getByRole("link", { name: /appeal/ }).getAttribute("href");
  await ben.goto(link);
  await ben.getByRole("link", { name: "Go to it" }).click();
  await expect(ben.getByText(/You're banned from here/)).toBeVisible();

  // It's in the space's own log, for its owner.
  await ana.getByRole("link", { name: "Audit log" }).click();
  await expect(ana.getByRole("listitem").filter({ hasText: "You were warned." })).toContainText(
    "Ana (Admin)",
  );
  await check(ana);

  // Nobody else moderates it, so the instance's team hears the appeal.
  await ben.goto(decision ?? "");
  await ben.getByLabel("Why was it wrong?").fill("We were both joking.");
  await ben.getByRole("button", { name: "Send the appeal" }).click();
  await expect(ben.getByText(/The people who run this site will decide/)).toBeVisible();
  await check(ben);
  await op.goto("/moderation");
  const appeal = op.getByRole("listitem").filter({ hasText: "We were both joking." });
  await appeal.getByRole("radio", { name: "Undo it" }).check();
  await appeal.getByLabel("Why?").fill("Cy says so too.");
  await appeal.getByRole("button", { name: "Decide the appeal" }).click();
  await expect(appeal).toHaveCount(0);
  await ben.goto("/spaces");
  await ben.getByRole("link", { name: "Night Owls" }).click();
  await expect(ben.getByRole("heading", { level: 1, name: "Night Owls" })).toBeVisible();
});
