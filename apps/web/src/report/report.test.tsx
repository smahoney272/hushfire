import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { renderAt } from "../test/render";

afterEach(() => vi.unstubAllGlobals());

const answerWith = (status: number, body?: unknown) => {
  const fetched = vi.fn((path: string) =>
    Promise.resolve(
      path === "/api/reports"
        ? new Response(body ? JSON.stringify(body) : null, { status })
        : new Response(null, { status: 404 }),
    ),
  );
  vi.stubGlobal("fetch", fetched);
  return () => fetched.mock.calls.filter(([path]) => path === "/api/reports");
};

const send = () => userEvent.click(screen.getByRole("button", { name: "Send the report" }));

describe("the web form for reports", () => {
  it("is reached from every page, and sends what was written", async () => {
    const sent = answerWith(201, { report: "r1" });
    const { container } = await renderAt("/");
    await userEvent.click(screen.getByRole("link", { name: "Report a problem" }));
    await screen.findByRole("heading", { level: 1, name: "Report a problem" });
    expect(await axeViolations(container)).toEqual([]);

    await send();
    expect(screen.getByRole("alert")).toHaveTextContent("Choose what's wrong.");
    const category = screen.getByLabelText("What's wrong?");
    expect(category).toBeInvalid();
    await userEvent.selectOptions(category, "intimate-images");
    expect(screen.getByText(/call your local emergency number/)).toBeVisible();
    await send();
    expect(screen.getByRole("alert")).toHaveTextContent("Say what happened.");
    expect(screen.getByLabelText("What happened?")).toBeInvalid();
    expect(await axeViolations(container)).toEqual([]);
    expect(sent()).toEqual([]);

    await userEvent.type(screen.getByLabelText("What happened?"), " A picture of me. ");
    await userEvent.type(screen.getByLabelText(/How can we reach you/), "me@example.org");
    await send();
    const done = await screen.findByText(/Your report was received/);
    expect(done).toHaveFocus();
    expect(screen.getByRole("link", { name: /your report/ })).toHaveAttribute("href", "/report/r1");
    expect(sent()).toEqual([
      [
        "/api/reports",
        expect.objectContaining({
          body: JSON.stringify({
            category: "intimate-images",
            words: "A picture of me.",
            contact: "me@example.org",
          }),
        }),
      ],
    ]);
  });

  it.each([
    [429, { reason: "too-many" }, /several reports/],
    [502, undefined, /didn't send/],
  ])("keeps what was written when it's refused with %i", async (status, body, why) => {
    answerWith(status, body);
    await renderAt("/report");
    await userEvent.selectOptions(screen.getByLabelText("What's wrong?"), "spam");
    await userEvent.type(screen.getByLabelText("What happened?"), "Adverts.");
    await send();
    expect(await screen.findByRole("alert")).toHaveTextContent(why);
    expect(screen.getByLabelText("What happened?")).toHaveValue("Adverts.");
  });

  it("is about a pack when someone comes from one of its games", async () => {
    const sent = answerWith(201, { report: "r1" });
    const { container } = await renderAt("/report?pack=sha256%3Aabc");
    expect(screen.getByText(/^This is about the game pack/)).toBeVisible();
    expect(screen.queryByLabelText(/Where/)).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.selectOptions(screen.getByLabelText("What's wrong?"), "content-policy");
    await userEvent.type(screen.getByLabelText("What happened?"), "It's copied.");
    await send();
    await screen.findByText(/Your report was received/);
    const body = { category: "content-policy", words: "It's copied.", pack: "sha256:abc" };
    expect(sent()).toEqual([
      ["/api/reports", expect.objectContaining({ body: JSON.stringify(body) })],
    ]);
  });
});
