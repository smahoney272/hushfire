import { expect, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { giveAge, person, signUp } from "./people";
import { test } from "./test";

/** A photo with something in it, as a PNG. */
async function photo(page: Page) {
  const text = await page.evaluate(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 900;
    canvas.height = 600;
    const paper = canvas.getContext("2d");
    if (!paper) throw new Error("no canvas");
    paper.fillStyle = "teal";
    paper.fillRect(0, 0, 900, 600);
    paper.fillStyle = "gold";
    paper.arc(450, 300, 200, 0, 7);
    paper.fill();
    return canvas.toDataURL("image/png");
  });
  return Buffer.from(text.slice(text.indexOf(",") + 1), "base64");
}

/** Whether a photo has been fetched and drawn. */
const isDrawn = (image: HTMLElement | SVGElement) =>
  image instanceof HTMLImageElement && image.naturalWidth === 256;

test("adults in a room see a photo someone uploaded, and nobody under 18 is told of it", async ({
  browser,
}) => {
  const ana = await person(browser, "/sign-in");
  await signUp(ana);
  await ana.goto("/account/profile");
  await ana.setViewportSize({ width: 320, height: 800 });
  await ana.getByRole("radio", { name: "Snail" }).check();
  await ana.getByRole("button", { name: "Save" }).click();
  await expect(ana.getByText("Your profile is saved.").first()).toBeVisible();
  await ana
    .getByLabel("Choose a photo")
    .setInputFiles({ name: "me.png", mimeType: "image/png", buffer: await photo(ana) });
  const mine = ana.getByRole("img", { name: "Your photo" });
  await expect(mine).toBeVisible();
  await expect.poll(() => mine.evaluate(isDrawn)).toBe(true);
  await check(ana);

  const host = await person(browser, "/online");
  await giveAge(host, 30);
  await host.getByLabel("Your name", { exact: true }).fill("Hal");
  await host.getByRole("button", { name: "Open a room" }).click();
  const link = await host.getByLabel("Invite link").inputValue();

  await ana.goto(link);
  await giveAge(ana, 30);
  await ana.getByLabel("Your name", { exact: true }).fill("Ana");
  await ana.getByRole("button", { name: "Join" }).click();
  await expect(host.getByRole("listitem").filter({ hasText: "Ana" })).toBeVisible();

  const join = async (name: string, age: number) => {
    const page = await person(browser, link);
    const heard: string[] = [];
    page.on("websocket", (socket) =>
      socket.on("framereceived", ({ payload }) => heard.push(payload.toString())),
    );
    await giveAge(page, age);
    await page.getByLabel("Your name", { exact: true }).fill(name);
    await page.getByRole("button", { name: "Join" }).click();
    await expect(page.getByRole("listitem").filter({ hasText: name })).toBeVisible();
    return { page, heard };
  };
  const cy = await join("Cy", 30);
  const tia = await join("Tia", 15);
  expect(cy.heard.join()).toContain('"photo"');
  expect(tia.heard.join()).toContain('"snail"');
  expect(tia.heard.join()).not.toContain('"photo"');
  const seen = (page: Page) =>
    page.getByRole("listitem").filter({ hasText: "Ana" }).locator(".hf-picture");
  await expect(seen(cy.page)).toHaveAttribute("data-picture", "photo");
  await expect.poll(() => seen(cy.page).evaluate(isDrawn)).toBe(true);
  await expect(seen(tia.page)).toHaveAttribute("data-picture", "snail");
  await check(cy.page);

  // Someone who wants it gone doesn't wait to leave the room.
  const other = await ana.context().newPage();
  await other.goto("/account/profile");
  await other.getByRole("button", { name: "Remove your photo" }).click();
  await expect(other.getByText("Your photo is deleted").first()).toBeAttached();
  await expect(seen(cy.page)).toHaveAttribute("data-picture", "snail");
});
