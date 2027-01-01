import { expect, test } from "@playwright/test";

// ADR 0005: key screens as someone with each colour-vision deficiency sees them, to look at in the report before a
// release. Only Chromium can draw them. That the colours stay apart is tested in packages/ui.
const deficiencies = ["protanopia", "deuteranopia", "tritanopia"] as const;
const themes = [
  { name: "night", colorScheme: "dark" },
  { name: "day", colorScheme: "light" },
] as const;

for (const { name, colorScheme } of themes) {
  test(`key screens in ${name} for each colour-vision deficiency`, async ({
    page,
    browserName,
  }) => {
    test.skip(browserName !== "chromium", "Only Chromium simulates these");
    await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
    const session = await page.context().newCDPSession(page);
    for (const route of ["/", "/table/sample", "/roles/werewolf"]) {
      await page.goto(route);
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      const seen = [await page.screenshot()];
      for (const type of deficiencies) {
        await session.send("Emulation.setEmulatedVisionDeficiency", { type });
        const body = await page.screenshot();
        seen.push(body);
        await test.info().attach(`${route} ${type}`, { body, contentType: "image/png" });
      }
      await session.send("Emulation.setEmulatedVisionDeficiency", { type: "none" });
      // Each was drawn its own way.
      expect(new Set(seen.map((image) => image.toString("base64"))).size, route).toBe(4);
    }
  });
}
