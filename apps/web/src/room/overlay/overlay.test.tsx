import { axeViolations } from "@hushfire/ui/testing";
import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SCREEN_FORMAT } from "@hushfire/engine";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderAt, renderInApp } from "../../test/render";
import { FakeSocket, latest } from "../../test/socket";
import type { Marks } from "../generated/protocol";
import { stays } from "./Lately";
import { OverlayLink } from "./OverlayLink";
import { partsIn } from "./parts";

const seats = [0, 1, 2].map((seat) => ({ seat, alive: seat !== 1, badges: [], revealed: [] }));
const vote = {
  nominee: 2,
  voters: [0, 2],
  ballots: [{ seat: 0, pick: "yes" }],
  totals: [{ pick: "yes", votes: 1 }],
  rule: "more-than-half",
  needed: 2,
  open: true,
};
const table = { status: "playing", phase: "day", day: 1, seats, roles: [], deadlines: [], vote };
const people = ["Ana", "Ben", "Cai"].map((name, seat) => ({ seat, name, connected: true }));

/** Plays the server to an overlay that's just been opened. */
const say = (streams = true, more: { marks?: Marks; lines?: string[] } = {}) =>
  act(() => {
    latest().open();
    latest().say({
      watching: {
        count: 1,
        you: true,
        ...(streams && { streams }),
        ...(more.marks && { marks: more.marks }),
      },
    });
    latest().say({
      room: { number: 1, people, game: "werewolf", modifiers: [], deadlines: [], now: 0 },
    });
    latest().say({
      view: {
        format: SCREEN_FORMAT,
        place: { edition: 0, step: 0 },
        view: { table },
        linesBefore: 0,
        lines: (more.lines ?? []).map((key) => ({ text: { key, details: {} }, to: [] })),
      },
    });
  });

describe("an overlay for a stream", () => {
  beforeEach(() => {
    vi.stubGlobal("WebSocket", FakeSocket);
    FakeSocket.all = [];
  });
  afterEach(() => vi.unstubAllGlobals());

  it("shows the public table by itself, with nothing behind it and nothing to press", async () => {
    const { container, unmount } = await renderAt("/watch/w1/overlay#k3y");
    expect(latest().url).toMatch(/\/rooms\/watch\/w1\/ws$/);
    say();
    expect(latest().sent[0]).toEqual({ enter: { key: "k3y" } });
    const seated = await screen.findByRole("list", { name: "Everyone's seats" });
    expect(within(seated).getByText("Ben")).toBeVisible();
    expect(screen.getByText("Vote on Cai")).toBeVisible();
    expect(screen.getByText("1 yes so far, 2 needed.")).toBeVisible();
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.queryByRole("link")).toBeNull();
    expect(container).not.toHaveTextContent("k3y");
    expect(document.documentElement).toHaveAttribute("data-overlay");
    expect(await axeViolations(container)).toEqual([]);

    act(() => latest().say({ closed: { reason: "ended" } }));
    await waitFor(() => expect(screen.queryByText("Ben")).toBeNull());
    unmount();
    expect(document.documentElement).not.toHaveAttribute("data-overlay");
  });

  it("shows nothing of a game that can't be broadcast", async () => {
    await renderAt("/watch/w1/overlay#k3y");
    say(false);
    await waitFor(() => expect(latest().sent).toHaveLength(2));
    expect(screen.queryByText("Ben")).toBeNull();
    expect(screen.queryByText("Vote on Cai")).toBeNull();
    say();
    expect(await screen.findByText("Ben")).toBeVisible();
  });

  it("shows only the parts its address names", async () => {
    await renderAt("/watch/w1/overlay?show=votes#k3y");
    say();
    expect(await screen.findByText("Vote on Cai")).toBeVisible();
    expect(screen.queryByText("Ben")).toBeNull();
    expect(partsIn(undefined)).toHaveLength(5);
    expect(partsIn("seats.nothing.phase")).toEqual(["phase", "seats"]);
  });

  it("shows what has just happened, and then takes it away", async () => {
    await renderAt("/watch/w1/overlay?show=news#k3y");
    say(true, { lines: ["all-seen"] });
    await waitFor(() => expect(latest().sent).toHaveLength(2));
    // What there was when it opened is old news.
    const news = () => screen.queryByRole("region", { name: "What has just happened" });
    expect(news()).toBeNull();
    vi.useFakeTimers();
    try {
      say(true, { lines: ["all-seen", "game-revealed"] });
      expect(within(news() as HTMLElement).getAllByText(/./, { selector: "p" })).toHaveLength(1);
      act(() => {
        vi.advanceTimersByTime(stays - 1);
      });
      expect(news()).not.toBeNull();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(news()).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("shows what whoever talks over it points out, in words as well", async () => {
    const { container } = await renderAt("/watch/w1/overlay?show=seats#k3y");
    say(true, { marks: { seats: [2], arrows: [{ from: 0, to: 2 }] } });
    const seated = await screen.findByRole("list", { name: "Everyone's seats" });
    expect(within(seated).getAllByText(/^Pointed out/)).toHaveLength(1);
    expect(container.querySelectorAll(".circle__arrows g")).toHaveLength(1);
    expect(screen.getByText("An arrow from Ana to Cai")).toBeInTheDocument();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("has an address made for whoever watches, with what they choose on it", async () => {
    const { container } = renderInApp(<OverlayLink link="w1" secret="k3y" />);
    await userEvent.click(screen.getByText("Put this game on a stream"));
    const address = () => screen.getByLabelText("Overlay link");
    const at = `${window.location.origin}/watch/w1/overlay`;
    expect(address()).toHaveValue(`${at}#k3y`);
    await userEvent.click(screen.getByLabelText("The time left"));
    await userEvent.click(screen.getByLabelText("The day or night"));
    expect(address()).toHaveValue(`${at}?show=news.votes.seats#k3y`);
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByLabelText("What has just happened"));
    await userEvent.click(screen.getByLabelText("Votes"));
    await userEvent.click(screen.getByLabelText("Everyone's seats"));
    expect(screen.queryByLabelText("Overlay link")).toBeNull();
    expect(screen.getByText("Choose at least one.")).toBeVisible();
  });
});
