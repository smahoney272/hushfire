import { AnnouncerProvider } from "@hushfire/ui";
import { act, render } from "@testing-library/react";
import { createMemoryHistory } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { I18nextProvider } from "react-i18next";
import { AccountProvider } from "../account/AccountProvider";
import { App } from "../App";
import { createI18n } from "../i18n";

/** Renders the whole app at a path, with in-memory history. */
export async function renderAt(path: string) {
  const history = createMemoryHistory({ initialEntries: [path] });
  const result = render(<App history={history} />);
  // The router resolves its first match asynchronously.
  await result.findByRole("main");
  return { ...result, history };
}

/** Replaces matchMedia so that the listed queries match. */
export function mockMedia(matching: string[]) {
  const listeners = new Map<string, Set<() => void>>();
  window.matchMedia = (query: string) =>
    ({
      matches: matching.includes(query),
      media: query,
      onchange: null,
      addEventListener: (_: string, fn: () => void) => {
        const set = listeners.get(query) ?? new Set();
        set.add(fn);
        listeners.set(query, set);
      },
      removeEventListener: (_: string, fn: () => void) => listeners.get(query)?.delete(fn),
      dispatchEvent: () => false,
    }) as unknown as MediaQueryList;
  return {
    /** Changes which queries match and notifies listeners. */
    set(next: string[]) {
      matching.splice(0, matching.length, ...next);
      // The listeners update React state, as the browser's would, so React is told to expect it.
      act(() => {
        for (const set of listeners.values()) for (const fn of set) fn();
      });
    },
  };
}

/**
 * Renders one screen with what the app puts around every screen, but no router, for an instance
 * in this language.
 */
export function renderInApp(screen: ReactNode, language = "en") {
  return render(
    <I18nextProvider i18n={createI18n("Lantern Club", language)}>
      <AnnouncerProvider>
        <AccountProvider>
          <main>{screen}</main>
        </AccountProvider>
      </AnnouncerProvider>
    </I18nextProvider>,
  );
}
