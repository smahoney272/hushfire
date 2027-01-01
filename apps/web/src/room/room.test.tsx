import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderAt, renderInApp } from "../test/render";
import { joinRoom } from "./api";
import { IntroductionForm } from "./IntroductionForm";
import { forgetRoom, joinedRooms, rememberRoom, roomsKey } from "./keys";

beforeEach(() => localStorage.clear());
afterEach(() => vi.unstubAllGlobals());

describe("an instance with rooms off", () => {
  it("offers no way in, and says so at a room's address", async () => {
    await renderAt("/online/0123");
    expect(screen.getByText(/turned off here/)).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Online" })).toBeNull();
    expect(screen.queryByLabelText("Your name")).toBeNull();
  });
});

describe("the rooms a device is in", () => {
  const joined = (room: string) => ({ room, key: `key-${room}`, name: "Ana" });

  it("are kept newest first, once each, until they close", () => {
    for (const room of ["a", "b", "a"]) rememberRoom(joined(room));
    expect(joinedRooms().map((r) => r.room)).toEqual(["a", "b"]);
    forgetRoom("a");
    expect(joinedRooms()).toEqual([joined("b")]);
  });

  it.each(["not json", "{}", '[{"room":1},null]'])("survive damage: %s", (text) => {
    localStorage.setItem(roomsKey, text);
    expect(joinedRooms()).toEqual([]);
  });
});

describe("joining", () => {
  const answerWith = (status: number, body: unknown) => {
    const fetched = vi.fn(() => Promise.resolve(Response.json(body, { status })));
    vi.stubGlobal("fetch", fetched);
    return fetched;
  };

  const born = { year: 2001, month: 4 };

  it("sends the name and pronouns, and passes on the key", async () => {
    const fetched = answerWith(201, { room: "r", key: "k" });
    const onJoined = vi.fn();
    renderInApp(
      <IntroductionForm
        go="Join"
        send={(who) => joinRoom("r", { who, born })}
        onJoined={onJoined}
      />,
    );
    await userEvent.type(screen.getByLabelText("Your name"), " Ana ");
    await userEvent.type(screen.getByLabelText(/pronouns/), "she/her");
    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    // The app asks who is signed in too.
    const asked = fetched.mock.calls.filter((call: unknown[]) => call[0] !== "/api/account");
    expect(asked).toEqual([
      [
        "/api/rooms/r/people",
        expect.objectContaining({
          body: JSON.stringify({ who: { name: "Ana", pronouns: "she/her" }, born }),
        }),
      ],
    ]);
    expect(onJoined).toHaveBeenCalledExactlyOnceWith({ room: "r", key: "k" }, "Ana");
  });

  it.each([
    ["name-blocked", "Your name", "Bo"],
    ["impersonates", "Your name", "Bo"],
    ["pronouns-blocked", "Your pronouns, if you like", "he"],
  ])("offers a review of what the check refused: %s", async (reason, label, text) => {
    answerWith(400, { reason });
    const { container } = renderInApp(
      <IntroductionForm
        go="Join"
        send={(who) => joinRoom("r", { who, born })}
        onJoined={vi.fn()}
      />,
    );
    await userEvent.type(screen.getByLabelText("Your name"), "Bo");
    await userEvent.type(screen.getByLabelText(/pronouns/), "he");
    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await screen.findByRole("alert")).toBeVisible();
    for (const field of screen.getAllByRole("textbox")) {
      if (field === screen.getByLabelText(label)) expect(field).toBeInvalid();
      else expect(field).toBeValid();
    }
    await userEvent.click(screen.getByText("Ask a moderator to allow it"));
    expect(screen.getByText(new RegExp(`“${text}”`))).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("offers no review of a name that's only taken", async () => {
    answerWith(409, { reason: "name-taken" });
    renderInApp(
      <IntroductionForm
        go="Join"
        send={(who) => joinRoom("r", { who, born })}
        onJoined={vi.fn()}
      />,
    );
    await userEvent.type(screen.getByLabelText("Your name"), "Bo");
    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("or one like it");
    expect(screen.queryByText("Ask a moderator to allow it")).toBeNull();
  });

  it("says when a connection has reached its limit, and blames no field", async () => {
    answerWith(429, { reason: "too-many" });
    const { container } = renderInApp(
      <IntroductionForm
        go="Join"
        send={(who) => joinRoom("r", { who, born })}
        onJoined={vi.fn()}
      />,
    );
    await userEvent.type(screen.getByLabelText("Your name"), "Bo");
    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/^Too many rooms/);
    for (const field of screen.getAllByRole("textbox")) expect(field).toBeValid();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says why it was refused", async () => {
    answerWith(409, { reason: "full" });
    expect(await joinRoom("r", { who: { name: "Ana" }, born })).toEqual({ refused: "full" });
    vi.stubGlobal("fetch", () => Promise.reject(new TypeError("offline")));
    expect(await joinRoom("r", { who: { name: "Ana" }, born })).toEqual({ refused: "unavailable" });
    vi.stubGlobal("fetch", () => Promise.resolve(new Response("<html>", { status: 502 })));
    expect(await joinRoom("r", { who: { name: "Ana" }, born })).toEqual({ refused: "unavailable" });
  });
});
