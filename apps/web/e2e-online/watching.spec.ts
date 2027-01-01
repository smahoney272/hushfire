import { expect, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person } from "./people";
import { deal, seated } from "./table";
import { test } from "./test";

const watching = (page: Page) => page.getByRole("region", { name: "People watching" });

test("someone watches from their own link, sees no secrets, and is sent away", async ({
  browser,
}) => {
  const { narrator, link: invite, players } = await seated(browser);
  const ana = players[0] as Page;
  await expect(watching(ana)).toHaveCount(0);
  await narrator.getByRole("button", { name: "Let people watch" }).press("Enter");
  const link = await narrator.getByLabel("Watch link").inputValue();
  expect(link).not.toContain(invite.split("/").at(-1));
  await expect(watching(ana)).toContainText("Nobody is watching now.");

  const wim = await person(browser, link);
  await giveAge(wim, 30);
  await wim.getByLabel("Your name").fill("Wim");
  await check(wim);
  await wim.getByRole("button", { name: "Watch", exact: true }).click();
  await expect(wim.getByRole("heading", { level: 1, name: "The lobby" })).toBeFocused();
  await expect(wim.getByText(/^You're watching this room/)).toBeVisible();
  await expect(watching(ana)).toContainText("1 person is watching now.");
  await expect(watching(narrator)).toContainText("Wim");
  await expect(ana.getByText("Wim")).toHaveCount(0);
  await expect(narrator.getByRole("heading", { name: "5 players" })).toBeVisible();

  await deal(narrator, players);
  await expect(wim.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  await expect(wim.getByText(/^You are the/)).toHaveCount(0);
  await expect(wim.getByText("Read your role")).toHaveCount(0);
  await expect(wim.getByText(/so you can read this but not write/)).toBeVisible();
  await check(wim);
  await check(narrator);

  // The overlay for a stream shows the table from another program, with nothing behind it.
  await wim.getByText("Put this game on a stream").click();
  const overlay = await person(browser, await wim.getByLabel("Overlay link").inputValue());
  const seats = overlay.getByRole("list", { name: "Everyone's seats" }).getByRole("listitem");
  await expect(seats).toHaveCount(5);
  await expect(seats.first()).toBeVisible();
  await expect(overlay.getByRole("region", { name: "The day or night" })).toContainText("Night");
  await expect(overlay.getByRole("button")).toHaveCount(0);
  const behind = () => getComputedStyle(document.body).backgroundColor;
  expect(await overlay.evaluate(behind)).toBe("rgba(0, 0, 0, 0)");
  await check(overlay);

  // The page works again from the same device, and stops when nobody can watch.
  await wim.reload();
  await expect(wim.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  await watching(narrator).getByRole("button", { name: "Stop people watching" }).press("Enter");
  await watching(narrator)
    .getByRole("button", { name: /^Really stop/ })
    .press("Enter");
  await expect(wim.getByRole("alert")).toHaveText("Nobody can watch this room now.");
  await expect(overlay.getByRole("list", { name: "Everyone's seats" })).toHaveCount(0);
  await expect(watching(ana)).toHaveCount(0);
});
