import type { Line, Vote } from "@hushfire/engine";
import { AnnouncerProvider } from "@hushfire/ui";
import { renderHook, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { I18nextProvider } from "react-i18next";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createI18n } from "../i18n";
import { designed } from "../settings/settings";
import { SettingsProvider } from "../settings/SettingsProvider";
import { mockMedia } from "../test/render";
import { useStoryAloud, useTableWords } from "./words";

vi.mock("../game/texts", async (importOriginal) => {
  const { withFrench } = await import("../test/language");
  return withFrench(await importOriginal());
});

/** A table's words, for an instance in this language. */
function tableWords(language: string) {
  const wrapper = ({ children }: { children: ReactNode }) => (
    <I18nextProvider i18n={createI18n("Lantern Club", language)}>{children}</I18nextProvider>
  );
  return renderHook(() => useTableWords(["Ana", "Cai", "Dee"], "werewolf"), { wrapper }).result
    .current.wording;
}

describe("a table's words", () => {
  it("follow the instance's language", () => {
    const seer = { key: "announced-role", details: { seat: { seat: 1 }, role: { name: "seer" } } };
    expect(tableWords("fr").say(seer)).toBe("Cai avait le rôle : Voyante.");
    expect(tableWords("en").say(seer)).toBe("Cai was the Seer.");
  });
});

describe("a vote, read aloud", () => {
  beforeEach(() => {
    localStorage.clear();
    mockMedia([]);
  });

  const line = (key: string, details: Line["text"]["details"]): Line => ({
    text: { key, details },
    to: [],
  });
  const opened = line("vote-opened-on", { nominee: { seat: 1 } });
  const cast = (seat: number) => line("ballot-cast", { seat: { seat }, vote: { name: "yes" } });
  const votes = (ballots: number, turn?: number): Vote => ({
    nominee: 1,
    voters: [0, 1, 2, 3, 4],
    ballots: Array.from({ length: ballots }, (_, seat) => ({ seat, pick: "yes" })),
    totals: ballots > 0 ? [{ pick: "yes", votes: ballots }] : [],
    rule: "more-than-half",
    needed: 3,
    open: true,
    ...(turn !== undefined && { turn }),
  });

  /** What's read out to the player in seat 4 at each step of a vote. */
  function heard(votesSetting: string) {
    localStorage.setItem("hushfire.settings.v1", JSON.stringify({ votes: votesSetting }));
    const wrapper = ({ children }: { children: ReactNode }) => (
      <I18nextProvider i18n={createI18n("Lantern Club", "en")}>
        <SettingsProvider defaults={designed}>
          <AnnouncerProvider>{children}</AnnouncerProvider>
        </SettingsProvider>
      </I18nextProvider>
    );
    const names = ["Ana", "Cai", "Dee", "Eli", "Fay"];
    const use = ({ lines, vote }: { lines: Line[]; vote: Vote | undefined }) =>
      useStoryAloud(lines, useTableWords(names, "werewolf"), { vote, you: 4 });
    const none: { lines: Line[]; vote: Vote | undefined } = { lines: [], vote: undefined };
    const { rerender } = renderHook(use, { wrapper, initialProps: none });
    const lines = [opened];
    const said: (string | null)[] = [];
    for (let ballots = 0; ballots <= 4; ballots += 1) {
      if (ballots > 0) lines.push(cast(ballots - 1));
      rerender({ lines: [...lines], vote: votes(ballots, ballots) });
      said.push(screen.getByRole("status").textContent);
    }
    return said.filter((words, at) => words !== said[at - 1]);
  }

  it("is the key moments and a running count, unless they choose otherwise", () => {
    expect(heard("anything else")).toEqual([
      "The vote is on Cai.",
      "3 yes so far, 3 needed.",
      "It's your turn to vote.",
    ]);
  });

  it("can be only the key moments", () => {
    expect(heard("key")).toEqual(["The vote is on Cai.", "It's your turn to vote."]);
  });

  it("can be every vote", () => {
    expect(heard("every")).toEqual([
      "The vote is on Cai.",
      "Ana voted yes.",
      "Cai voted yes.",
      "Dee voted yes. 3 yes so far, 3 needed.",
      "Eli voted yes. It's your turn to vote.",
    ]);
  });
});
