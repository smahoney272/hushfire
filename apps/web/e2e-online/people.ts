import { expect, type Browser, type Page } from "@playwright/test";

/** Someone with their own browser, so nobody shares a key. */
export async function person(browser: Browser, url: string): Promise<Page> {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto(url);
  return page;
}

/** The month and year someone who is `age` today was born: this month, so it counts as still to come. */
export function born(age: number) {
  const today = new Date();
  return { month: String(today.getUTCMonth() + 1), year: String(today.getUTCFullYear() - age - 1) };
}

/** Answers the age screen as someone who is `age`. */
export async function giveAge(page: Page, age: number) {
  const { month, year } = born(age);
  await page.getByLabel("Month").selectOption(month);
  await page.getByLabel("Year").fill(year);
  await page.getByRole("button", { name: "Continue" }).click();
}

/**
 * A device with a passkey store, through Chromium's virtual authenticator: it keeps passkeys the
 * browser can find by itself, and says the person unlocked it.
 */
export async function withPasskeys(page: Page) {
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("WebAuthn.enable");
  await cdp.send("WebAuthn.addVirtualAuthenticator", {
    options: {
      protocol: "ctap2",
      transport: "internal",
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  });
}

/** Makes an account with a passkey for someone who is `age`, and returns its id. */
export async function signUp(page: Page, age = 30): Promise<string> {
  await withPasskeys(page);
  await page.goto("/sign-in");
  await page.getByRole("button", { name: "Make an account with a passkey" }).click();
  await giveAge(page, age);
  await page.getByRole("button", { name: "Make the passkey" }).click();
  await page.getByRole("button", { name: "I've saved them" }).click();
  const answer = await page.request.get("/api/account");
  await expect(answer).toBeOK();
  return ((await answer.json()) as { id: string }).id;
}
