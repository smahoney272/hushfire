import AxeBuilder from "@axe-core/playwright";
import { expect, type Page } from "@playwright/test";

/** Accessibility, reflow and target size, for whatever the page shows now. */
export async function check(page: Page) {
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"])
    .analyze();
  expect(results.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join()}`)).toEqual(
    [],
  );
  const problems = await page.evaluate(() => {
    const { scrollWidth, clientWidth } = document.documentElement;
    const small = [
      ...document.querySelectorAll(
        "main a, main button, main input, main select, main summary, dialog button",
      ),
    ]
      .filter((el) => el.checkVisibility())
      .filter((el) => {
        // A tick box or radio button is pressed by its label.
        const ticked = el.matches("[type=checkbox], [type=radio]");
        const { width, height } = ((ticked && el.closest("label")) || el).getBoundingClientRect();
        return width < 44 || height < 44;
      })
      .map((el) => el.textContent);
    return { sideways: scrollWidth > clientWidth, small };
  });
  expect(problems).toEqual({ sideways: false, small: [] });
}
