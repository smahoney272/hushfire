import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach } from "vitest";

// axe-core probes canvas for icon ligatures; jsdom has none, so say so quietly.
HTMLCanvasElement.prototype.getContext = () => null;

// jsdom draws no dialogs, so these only open and close them. Playwright tests the real ones.
HTMLDialogElement.prototype.showModal = function () {
  this.open = true;
};
HTMLDialogElement.prototype.close = function () {
  this.open = false;
};

// jsdom doesn't scroll, and says so on every navigation. Playwright tests real scrolling.
window.scrollTo = () => {};
Element.prototype.scrollIntoView = () => {};

// jsdom has no matchMedia. Tests that care replace it with their own.
beforeEach(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      onchange: null,
      addEventListener: () => {},
      removeEventListener: () => {},
      dispatchEvent: () => false,
    }) as unknown as MediaQueryList;
  localStorage.clear();
});

afterEach(cleanup);
