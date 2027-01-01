import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { NameReview } from "./NameReview";

afterEach(() => vi.unstubAllGlobals());

const answerWith = (status: number, body: unknown) => {
  const fetched = vi.fn(() => Promise.resolve(Response.json(body, { status })));
  vi.stubGlobal("fetch", fetched);
  return fetched;
};

it("asks for what was refused to be allowed, and gives a link to the answer", async () => {
  const fetched = answerWith(201, { report: "r9" });
  const { container } = renderInApp(<NameReview part="pronouns" text="xe/xem" />);
  await userEvent.click(screen.getByText("Ask a moderator to allow it"));
  expect(screen.getByText(/“xe\/xem”/)).toBeVisible();
  await userEvent.type(screen.getByLabelText(/Why is it fine/), " They're mine. ");
  expect(await axeViolations(container)).toEqual([]);
  await userEvent.click(screen.getByRole("button", { name: "Ask" }));
  // The app asks who is signed in too.
  const asked = fetched.mock.calls.filter((call: unknown[]) => call[0] !== "/api/account");
  expect(asked).toEqual([
    [
      "/api/names/reviews",
      expect.objectContaining({
        body: JSON.stringify({ part: "pronouns", text: "xe/xem", words: "They're mine." }),
      }),
    ],
  ]);
  expect(screen.getByText(/A moderator can see it now/)).toHaveFocus();
  expect(screen.getByRole("link", { name: /your report/ })).toHaveAttribute("href", "/report/r9");
  expect(await axeViolations(container)).toEqual([]);
});

it("says why it couldn't ask", async () => {
  answerWith(429, { reason: "too-many" });
  renderInApp(<NameReview part="name" text="Ana" />);
  await userEvent.click(screen.getByText("Ask a moderator to allow it"));
  await userEvent.click(screen.getByRole("button", { name: "Ask" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Wait a while");
});
