import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import { renderAt, renderInApp } from "../test/render";
import type { Watching } from "./generated/protocol";
import { IntroductionForm } from "./IntroductionForm";
import { rememberRoom } from "./keys";
import { Watched } from "./Watched";

const show = (watching: Watching | undefined, leads = false) => {
  const ask = vi.fn();
  const onLeave = vi.fn();
  renderInApp(<Watched watching={watching} leads={leads} ask={ask} onLeave={onLeave} />);
  return { ask, onLeave };
};
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const wim = { id: 9, name: "Wim", connected: true };
const desk = { link: "a1b2", people: [wim, { id: 10, name: "Yas", connected: false }] };

describe("people watching a room", () => {
  it("is nothing to a player while nobody can", () => {
    show(undefined);
    expect(screen.queryByText("People watching")).toBeNull();
  });

  it("tells a player how many there are, and offers nothing", async () => {
    show({ count: 2 });
    expect(screen.getByText("2 people are watching now.")).toBeVisible();
    expect(screen.queryByRole("button")).toBeNull();
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("lets someone watching stop", async () => {
    const { onLeave } = show({ count: 1, you: true });
    await userEvent.click(button("Stop watching"));
    expect(onLeave).toHaveBeenCalledOnce();
  });

  it("is turned on by whoever leads the room, who's told first what it shows", async () => {
    const { ask } = show(undefined, true);
    expect(screen.getByText(/nobody's secrets/)).toBeVisible();
    await userEvent.click(button("Let people watch"));
    expect(ask).toHaveBeenCalledExactlyOnceWith("open");
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("shows whoever leads the link and who came, and takes two taps to send anyone away", async () => {
    const { ask } = show({ count: 1, desk }, true);
    expect(screen.getByLabelText("Watch link")).toHaveValue(`${window.location.origin}/watch/a1b2`);
    expect(screen.getByRole("list", { name: "Who came to watch" })).toHaveTextContent(
      /Wim.*Yas · /,
    );
    button("Send Wim away").focus();
    await userEvent.keyboard("{Enter}");
    expect(ask).not.toHaveBeenCalled();
    expect(button("Really send Wim away?")).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(ask).toHaveBeenLastCalledWith({ remove: { person: 9 } });
    await userEvent.click(button("Stop people watching"));
    expect(ask).toHaveBeenCalledOnce();
    await userEvent.click(button(/^Really stop/));
    expect(ask).toHaveBeenLastCalledWith("close");
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("shows someone who helps run the game who came, with nothing to do about it", () => {
    show({ count: 1, desk });
    expect(screen.getByText("Wim")).toBeVisible();
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.queryByLabelText("Watch link")).toBeNull();
  });
});

describe("coming to watch", () => {
  beforeEach(() => localStorage.clear());
  afterEach(() => vi.unstubAllGlobals());

  it("isn't offered at the link where rooms are off", async () => {
    await renderAt("/watch/a1b2");
    expect(screen.getByText(/turned off here/)).toBeInTheDocument();
  });

  it("says who's told their name, and that a player's account can't watch as well", async () => {
    const send = vi.fn().mockResolvedValue({ refused: "already-here" });
    renderInApp(<IntroductionForm go="Watch" watches send={send} onJoined={vi.fn()} />);
    expect(screen.getByLabelText("Your name")).toHaveAccessibleDescription(
      /Players are told only how many/,
    );
    await userEvent.type(screen.getByLabelText("Your name"), "Wim");
    await userEvent.click(button("Watch"));
    expect(await screen.findByRole("alert")).toHaveTextContent(/can't watch as well/);
  });

  it("is something to go back to, by the watch link", async () => {
    const { online } = instance.rooms;
    instance.rooms.online = "invite_only";
    try {
      rememberRoom({ room: "a1b2c3", key: "k", name: "Wim", watches: true });
      rememberRoom({ room: "d4e5f6", key: "k", name: "Ana" });
      await renderAt("/online");
      const link = (name: string) => screen.getByRole("link", { name });
      expect(link("Watch room a1b2, as Wim")).toHaveAttribute("href", "/watch/a1b2c3");
      expect(link("Room d4e5, as Ana")).toHaveAttribute("href", "/online/d4e5f6");
    } finally {
      instance.rooms.online = online;
    }
  });

  it("offers someone watching an overlay only for a game that can be broadcast", () => {
    const watching = { count: 1, you: true };
    const overlay = { link: "w1", secret: "k3y" };
    const show = (streams: boolean) =>
      renderInApp(
        <Watched
          watching={{ ...watching, ...(streams && { streams }) }}
          leads={false}
          ask={vi.fn()}
          onLeave={vi.fn()}
          overlay={overlay}
        />,
      );
    const { unmount } = show(false);
    expect(screen.getByText(/can't be put on a stream/)).toBeVisible();
    expect(screen.queryByText("Put this game on a stream")).toBeNull();
    unmount();
    show(true);
    expect(screen.getByText("Put this game on a stream")).toBeVisible();
  });
});
