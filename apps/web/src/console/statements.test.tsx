import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { StatementWords } from "../moderation/generated/protocol";
import { wordsFor } from "../moderation/words";
import { renderAt } from "../test/render";
import type { ChangingWords, MonthCount } from "./generated/protocol";

afterEach(() => {
  vi.unstubAllGlobals();
});

const reply = (body: unknown, status = 200) => Promise.resolve(Response.json(body, { status }));

describe("the words moderators start from", () => {
  /** A server that keeps an operator's words. */
  function server(saved: StatementWords[]) {
    const sent: ChangingWords[] = [];
    vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
      if (path === "/api/moderation/words?language=en") return reply(saved);
      if (path !== "/api/console/words") return reply({ reason: "signed-out" }, 401);
      const { kind, rule, words, language } = JSON.parse(init?.body as string) as ChangingWords;
      sent.push({ kind, rule, words, language });
      saved = saved.filter((one) => one.kind !== kind || one.rule !== rule);
      if (words !== null) saved.push({ kind, rule, words });
      return Promise.resolve(new Response(null, { status: 204 }));
    });
    return sent;
  }

  it("can be changed for a rule, and go back to the app's", async () => {
    const sent = server([]);
    const { container } = await renderAt("/console/words");
    const words = await screen.findByLabelText("What they're told");
    expect(words).toHaveValue(
      "You were abusive to another person here, not only in character. That isn't allowed.",
    );
    expect(words).toHaveAccessibleDescription("These are the words that come with the app.");
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.selectOptions(
      screen.getByLabelText("Under which rule?"),
      "Spam, a scam, or pretending to be someone else",
    );
    await userEvent.selectOptions(screen.getByLabelText("What's done"), "Ban the account");
    await userEvent.clear(words);
    await userEvent.type(words, "No spam.");
    await userEvent.click(screen.getByRole("button", { name: "Save these words" }));
    expect(await screen.findByText("These are your words.")).toBeVisible();
    expect(words).toHaveValue("No spam.");

    await userEvent.click(screen.getByRole("button", { name: "Go back to the app's words" }));
    expect(await screen.findByText("These are the words that come with the app.")).toBeVisible();
    expect(words).toHaveValue(
      "You sent spam, or pretended to be someone else. That isn't allowed here.",
    );
    expect(sent).toEqual([
      { language: "en", kind: "ban", rule: "spam", words: "No spam." },
      { language: "en", kind: "ban", rule: "spam", words: null },
    ]);
  });

  it("are the closest an operator chose, and otherwise the app's", () => {
    const saved: StatementWords[] = [
      { kind: null, rule: "spam", words: "No spam." },
      { kind: "ban", rule: "spam", words: "Banned for spam." },
    ];
    expect(wordsFor(saved, "ban", "spam")).toEqual({ words: "Banned for spam." });
    expect(wordsFor(saved, "warning", "spam")).toEqual({ words: "No spam." });
    expect(wordsFor(saved, "warning", "abuse")).toEqual({ key: "moderation.usual.abuse" });
    // A name is about the name, whatever the rule.
    expect(wordsFor(saved, "force-rename", "spam")).toEqual({ key: "moderation.usual.name" });
  });
});

describe("counts for a transparency report", () => {
  const counts: MonthCount[] = [
    { month: "2026-02", amount: 1, counted: "appeal", overturned: true, second: false },
    { month: "2026-02", amount: 2, counted: "report", category: "spam", acted: true },
    { month: "2026-01", amount: 3, counted: "action", kind: "ban", rule: "spam", automatic: false },
    { month: "2026-01", amount: 5, counted: "hours" },
    { month: "2026-01", amount: 1, counted: "report", category: "spam", acted: true },
  ];
  const cells = (name: string) =>
    within(screen.getByRole("table", { name }))
      .getAllByRole("row")
      .slice(1)
      .map((row) => row.textContent);

  it("are shown for a month or a whole year, and saved as a spreadsheet", async () => {
    vi.stubGlobal("fetch", (path: string) =>
      path === "/api/console/transparency" ? reply(counts) : reply({ reason: "signed-out" }, 401),
    );
    const { container } = await renderAt("/console/transparency");
    const when = await screen.findByLabelText("When");
    expect(when).toHaveDisplayValue("February 2026");
    expect(cells("Reports closed")).toEqual([
      "Spam, a scam, or pretending to be someone elseSomething was done2",
    ]);
    expect(cells("Appeals decided")).toEqual(["First appealUndone1"]);
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.selectOptions(when, "January 2026");
    expect(screen.getByText("Half of the reports were closed within 5 hours.")).toBeVisible();
    expect(cells("Things done")).toEqual([
      "Ban the account: Spam, a scam, or pretending to be someone elseBy a moderator3",
    ]);
    // Times can't be added up.
    await userEvent.selectOptions(when, "All of 2026");
    expect(cells("Reports closed")).toEqual([
      "Spam, a scam, or pretending to be someone elseSomething was done3",
    ]);
    expect(screen.queryByText(/^Half of the reports/)).toBeNull();

    let file: Blob | undefined;
    vi.spyOn(URL, "createObjectURL").mockImplementation((made) => {
      file = made as Blob;
      return "blob:file";
    });
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    await userEvent.click(screen.getByRole("button", { name: /^Download every month/ }));
    const lines = (await file!.text()).split("\r\n");
    expect(lines).toHaveLength(6);
    expect(lines[0]).toBe('"Month","Counted","What","How it went","How many"');
    expect(lines[4]).toBe('"2026-01","Hours to close half of the reports","","","5"');
  });

  it("say when there are none", async () => {
    vi.stubGlobal("fetch", (path: string) =>
      path === "/api/console/transparency" ? reply([]) : reply({ reason: "signed-out" }, 401),
    );
    await renderAt("/console/transparency");
    expect(await screen.findByText(/^No month with anything/)).toBeVisible();
  });
});
