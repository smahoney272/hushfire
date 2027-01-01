import { expect, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person, signUp } from "./people";
import { hire } from "./server";
import type { ConsoleSafety } from "../src/console/generated/protocol";
import { test } from "./test";

// These run before the tests that expect the usual settings, and put back what they change.
// One at a time, because two of them change the safety settings.
test.describe.configure({ mode: "default" });

/** Stops offering spaces for teenagers and empties the checklist, which a run that failed may have left. */
async function withoutTeensOnly(operator: Page) {
  const answers = await operator.evaluate(async () => {
    const post = async (path: string, body: unknown) => {
      const headers = { "content-type": "application/json" };
      return (await fetch(path, { method: "POST", headers, body: JSON.stringify(body) })).status;
    };
    const now = (await (await fetch("/api/console/safety")).json()) as ConsoleSafety;
    const audiences = now.settings.audiences.filter((one) => one !== "teens-only");
    const { version } = now;
    const settings = { ...now.settings, audiences };
    const empty = { lead: "", response_hours: null, waived: false };
    return [
      await post("/api/console/safety", { version, settings, loosen: false }),
      await post("/api/console/safeguarding", empty),
    ];
  });
  expect(answers).toEqual([204, 204]);
}

test("an operator tightens a safety setting, then agrees to loosen it", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  await hire(await signUp(page), "operator");
  await withoutTeensOnly(page);
  await page.goto("/");
  await page.getByRole("link", { name: "Console" }).click();
  const title = page.getByRole("heading", { level: 1 });
  await expect(title).toHaveText("Console");
  await expect(title).toBeFocused();
  await expect(page.getByText("Answering", { exact: true })).toHaveCount(2);
  await check(page);
  await page.getByRole("main").getByRole("link", { name: "Safety settings" }).click();
  await expect(title).toHaveText("Change safety settings");
  await expect(title).toBeFocused();
  const cameras = page.getByRole("group", { name: "Cameras" });
  const usual = cameras.getByRole("radio", { name: "Only in rooms for adults." });
  await expect(usual).toBeChecked();
  await check(page);

  // By keyboard: the next choice, then save.
  await usual.focus();
  await page.keyboard.press("ArrowDown");
  await expect(cameras.getByRole("radio", { name: "Off for everyone." })).toBeChecked();
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(title).toHaveText("Saved");
  await expect(title).toBeFocused();
  await check(page);

  await page.getByRole("button", { name: "Change more" }).click();
  await usual.check();
  await page.getByRole("button", { name: "Save" }).click();
  await expect(title).toHaveText("This loosens your safety settings");
  await expect(page.getByText("More people can be seen on camera.")).toBeVisible();
  await check(page);
  await page.getByRole("button", { name: "Loosen them" }).click();
  await expect(title).toHaveText("Saved");

  await page.getByRole("link", { name: "See the public page" }).click();
  await expect(page.getByText(/^Nothing\. This site uses/)).toBeVisible();
});

test("an operator turns games off, and nobody can choose them", async ({ page, browser }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  await hire(await signUp(page), "operator");
  await page.goto("/console");
  await page.getByRole("link", { name: "Games", exact: true }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Choose the games" })).toBeFocused();
  const tide = page.getByRole("checkbox", { name: "Low Tide" });
  const mafia = page.getByRole("checkbox", { name: "Folk Mafia: small town" });
  await expect(tide).toBeChecked();
  await expect(mafia).toBeChecked();
  await check(page);

  const choice = async () => {
    const guest = await (await browser.newContext()).newPage();
    await guest.goto("/online");
    await giveAge(guest, 30);
    await guest.getByLabel("Your name").waitFor();
    const shown = guest.getByRole("combobox", { name: "Which game?" });
    return { guest, shown };
  };
  for (const game of [tide, mafia]) {
    await game.focus();
    await page.keyboard.press("Space");
  }
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("status").filter({ hasText: "Saved." })).toBeVisible();
  await check(page);
  // With one left there's nothing to choose.
  const without = await choice();
  await expect(without.shown).toHaveCount(0);
  await without.guest.goto("/in-person");
  await expect(without.guest.getByLabel("Who's playing?")).toBeVisible();
  await expect(without.shown).toHaveCount(0);

  await tide.check();
  await mafia.check();
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("status").filter({ hasText: "Saved." })).toBeVisible();
  await expect((await choice()).shown).toBeVisible();
});

test("an operator adds an auditor, who reads the log", async ({ page, browser }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  const auditor = await (await browser.newContext()).newPage();
  const account = await signUp(auditor);
  await hire(await signUp(page), "operator");
  await page.goto("/console");
  await page.getByRole("link", { name: "Your team" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Your team" })).toBeFocused();
  await page.getByLabel("Their email address or account id").fill(account);
  await page.getByRole("radio", { name: /^Auditor/ }).check();
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page.getByRole("status").filter({ hasText: "is an auditor now." })).toBeVisible();
  await check(page);

  await auditor.setViewportSize({ width: 320, height: 800 });
  await auditor.goto("/");
  await auditor.getByRole("link", { name: "Audit log" }).click();
  await expect(auditor.getByRole("heading", { level: 1, name: "Audit log" })).toBeFocused();
  await expect(auditor.getByRole("heading", { name: "Changed the team" }).first()).toBeVisible();
  await expect(auditor.getByText("role: auditor").first()).toBeVisible();
  await check(auditor);

  const theirs = page.getByRole("listitem").filter({ hasText: account });
  await theirs.getByRole("button", { name: /^Remove/ }).click();
  await expect(theirs).toHaveCount(0);
  await auditor.reload();
  await expect(auditor.getByRole("alert")).toContainText("Only an operator or an auditor");
});

test("an operator tells everyone something, and warns them of a restart", async ({
  page,
  browser,
}) => {
  await page.setViewportSize({ width: 320, height: 800 });
  await hire(await signUp(page), "operator");
  await page.goto("/console");
  await page.getByRole("link", { name: "Tell everyone" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Tell everyone" })).toBeFocused();
  await page.getByLabel("What to say").fill("Games night is on Friday.");
  await page.getByRole("button", { name: "Post it" }).press("Enter");
  await expect(page.getByRole("status").filter({ hasText: "Posted." })).toBeVisible();
  await page.getByRole("button", { name: "Warn everyone" }).press("Enter");
  await expect(page.getByRole("button", { name: "Call it off" })).toBeVisible();
  await check(page);

  const guest = await (await browser.newContext()).newPage();
  await guest.setViewportSize({ width: 320, height: 800 });
  await guest.goto("/online");
  const words = guest.getByText("Games night is on Friday.").and(guest.locator("p"));
  const restart = guest.getByText(/restarts in 10 minutes/).and(guest.locator("p"));
  await expect(words).toBeVisible();
  await expect(restart).toBeVisible();
  await check(guest);
  await guest.getByRole("button", { name: "Hide this announcement" }).press("Enter");
  await expect(words).toHaveCount(0);
  await expect(restart).toBeVisible();

  await page.getByRole("button", { name: "Call it off" }).click();
  await expect(page.getByText("None is planned.")).toBeVisible();
  await page.getByRole("button", { name: "Remove it" }).click();
  await expect(page.getByText("There isn't one.")).toBeVisible();
  await guest.reload();
  await expect(guest.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(restart).toHaveCount(0);
});

test("teenagers get a space of their own, once an operator has what it takes", async ({
  page,
  browser,
}) => {
  await page.setViewportSize({ width: 320, height: 800 });
  const op = await signUp(page);
  await hire(op, "operator");
  await withoutTeensOnly(page);
  await page.goto("/console");
  await page.getByRole("link", { name: "Safeguarding" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Safeguarding" })).toBeFocused();
  await expect(page.getByText("You can't offer them yet.")).toBeVisible();
  await check(page);
  await page.getByLabel("Who answers for young people's safety").fill("Sam Reed");
  await page.getByLabel("Hours to look at an urgent report").fill("12");
  await page.getByRole("button", { name: "Save the checklist" }).press("Enter");
  await expect(page.getByRole("status").filter({ hasText: "Saved." })).toBeVisible();
  const vet = async (account: string) => {
    await page.getByLabel("Their email address or account id").fill(account);
    await page.getByLabel("When the check was done").fill("2026-01-31");
    await page.getByRole("button", { name: "Record it" }).click();
    await expect(page.getByRole("listitem").filter({ hasText: account })).toBeVisible();
  };
  await vet(op);
  await expect(page.getByText(/^Everything's in place/)).toBeVisible();
  await check(page);

  await page.goto("/console/safety");
  await page.getByRole("checkbox", { name: /^Teenagers only/ }).check();
  await page.getByRole("button", { name: "Save" }).click();
  await check(page);
  await page.getByRole("button", { name: "Loosen them" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Saved" })).toBeVisible();
  await page.getByRole("link", { name: "See the public page" }).click();
  await expect(page.getByText(/Sam Reed/)).toBeVisible();
  await check(page);

  await page.goto("/spaces");
  await page.getByLabel("The space's name").fill("Young Owls");
  await page.getByLabel("What you're called here").fill("Olu");
  await page.getByRole("radio", { name: "Teens only, 13 to 17" }).check();
  await page.getByRole("button", { name: "Make it" }).click();
  await page.getByRole("button", { name: "Make a link" }).click();
  const link = await page.getByLabel("Invite link").inputValue();
  const space = page.url();

  const join = async (name: string, age: number) => {
    const someone = await person(browser, "/sign-in");
    const account = await signUp(someone, age);
    await someone.setViewportSize({ width: 320, height: 800 });
    await someone.goto(link);
    await someone.getByLabel("What you're called here").fill(name);
    await someone.getByRole("button", { name: "Join" }).click();
    return { someone, account };
  };
  const tia = await join("Tia", 15);
  await expect(tia.someone.getByRole("heading", { level: 1, name: "Young Owls" })).toBeVisible();

  // An adult is let in once they're vetted, and have something to do there.
  const vera = await join("Vera", 30);
  await expect(vera.someone.getByRole("alert")).toContainText("Adults can only help run it");
  await page.goto("/console/safeguarding");
  await vet(vera.account);
  await vera.someone.getByRole("button", { name: "Join" }).click();
  await expect(vera.someone.getByRole("alert")).toContainText("once an owner gives you a role");
  await check(vera.someone);
  await page.goto(space);
  await expect(page.getByText(/An adult who can't come in/)).toBeVisible();
  await check(page);
  await tia.someone.reload();
  await expect(tia.someone.getByRole("heading", { name: "2 people here" })).toBeVisible();
  await page.getByText("Change Vera").click();
  const veras = page.getByRole("group", { name: "What Vera can do" });
  await veras.getByRole("checkbox", { name: /^Narrator/ }).click();
  await expect(page.getByText("Vera now has the role Narrator.")).toBeVisible();
  await vera.someone.reload();
  await expect(vera.someone.getByRole("heading", { name: "3 people here" })).toBeVisible();

  await withoutTeensOnly(page);
});
