import { expect, test } from "@playwright/test";

test("a whole visit works from the keyboard alone", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(page.getByRole("link", { name: "Skip to main content" })).toBeFocused();
  await page.keyboard.press("Enter");
  // From the main region, the first action is a game in person, then the sample table.
  await page.keyboard.press("Tab");
  await expect(page.getByRole("link", { name: "Run a game in person" })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(page.getByRole("link", { name: "See a sample table" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { level: 1, name: "Sample table" })).toBeFocused();

  // Tab to the List toggle and press it.
  const list = page.getByRole("button", { name: "List" });
  for (let i = 0; i < 10 && !(await list.evaluate((el) => el === document.activeElement)); i++) {
    await page.keyboard.press("Tab");
  }
  await expect(list).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(list).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Nearby" })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: /^Sam/ })).toBeFocused();
});

test("focus is always visible", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  const outline = await page.evaluate(() => {
    const style = getComputedStyle(document.activeElement as Element);
    return { width: style.outlineWidth, style: style.outlineStyle };
  });
  expect(outline).toEqual({ width: "3px", style: "solid" });
});

test("reduced motion stops the fire flickering", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await expect(page.locator("html")).toHaveAttribute("data-motion", "calm");
  const animation = await page
    .locator(".home__fire svg")
    .evaluate((el) => getComputedStyle(el).animationDuration);
  expect(animation).toBe("0s");
});

test("settings persist across a reload", async ({ page }) => {
  await page.goto("/settings");
  await page.getByRole("radio", { name: "Day" }).check();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "day");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "day");
  await expect(page.getByRole("radio", { name: "Day" })).toBeChecked();
});

test("is installable: a manifest from instance config and a service worker", async ({ page }) => {
  await page.goto("/");
  const href = await page.locator('link[rel="manifest"]').getAttribute("href");
  expect(href).toBeTruthy();
  const manifest = (await (await page.request.get(href ?? "")).json()) as Record<string, unknown>;
  expect(manifest).toMatchObject({
    name: "Hushfire",
    short_name: "Hushfire",
    display: "standalone",
  });
  expect(manifest.icons).toEqual(
    expect.arrayContaining([expect.objectContaining({ purpose: "maskable" })]),
  );
  const registered = await page.evaluate(async () => {
    const reg = await navigator.serviceWorker.ready;
    return Boolean(reg.active);
  });
  expect(registered).toBe(true);
});

test("a link to it previews in chat apps, from instance config", async ({ request }) => {
  // Chat apps read an invite link's page as it's served, without running it. Every page says
  // what the instance is, and none says anything about a room.
  const html = await (await request.get("/online/example-room")).text();
  const content = (key: string) =>
    new RegExp(`<meta (?:property|name)="${key}" content="([^"]*)"`).exec(html)?.[1];
  expect(content("og:title")).toBe("Hushfire");
  expect(content("og:description")).toBe("Social deduction games, online or around a real table.");
  expect(content("og:url")).toBe("http://localhost:8080/");
  expect(content("twitter:card")).toBe("summary");
});

test("works offline once installed", async ({ page, context }) => {
  await page.goto("/");
  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.reload();
  await context.setOffline(true);
  await page.goto("/table/sample");
  await expect(page.getByRole("heading", { level: 1, name: "Sample table" })).toBeVisible();
  await context.setOffline(false);
});
