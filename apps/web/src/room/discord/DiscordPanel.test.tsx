import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { renderInApp } from "../../test/render";
import type { DiscordTalk } from "../generated/protocol";
import { DiscordPanel } from "./DiscordPanel";

const discord = vi.fn();
const voice = vi.fn();
const place = { server: "Owls", link: "https://discord.com/channels/1/2" };
const narrators = { you: 1, rules: false, people: [] };
const [nia, ana, ben] = [
  { id: 0, name: "Nia" },
  { id: 1, name: "Ana" },
  { id: 2, name: "Ben" },
];

function show(
  talk: DiscordTalk,
  leads = false,
  state: Partial<Parameters<typeof DiscordPanel>[0]["state"]> = {},
) {
  return renderInApp(
    <DiscordPanel
      connection={{ discord, voice }}
      state={{ narrators, ...state }}
      talk={talk}
      leads={leads}
      narrator={leads}
    />,
  );
}

describe("talking on Discord", () => {
  beforeEach(() => discord.mockClear());

  it("shows players nothing until the room talks there", () => {
    show({});
    expect(screen.queryByRole("region")).toBeNull();
  });

  it("has whoever leads the room choose among the servers they manage", async () => {
    const { unmount } = show({}, true);
    await userEvent.click(screen.getByRole("button", { name: "Choose a Discord server" }));
    expect(discord).toHaveBeenLastCalledWith("servers");
    unmount();
    const servers = [{ id: "5", name: "Owls" }];
    const invite = "https://discord.com/oauth2/authorize?client_id=12";
    show({}, true, { discordServers: { servers, invite } });
    expect(screen.getByRole("link", { name: /Add our bot/ })).toHaveAttribute("href", invite);
    await userEvent.click(screen.getByRole("button", { name: "Talk on Owls" }));
    expect(discord).toHaveBeenLastCalledWith({ use: { server: "5", players_only: false } });
    expect(screen.getByText("Making the channels on Owls…")).toBeVisible();
    await userEvent.click(screen.getByRole("checkbox", { name: /Only people the bot moves/ }));
    await userEvent.click(screen.getByRole("button", { name: "Talk on Owls" }));
    expect(discord).toHaveBeenLastCalledWith({ use: { server: "5", players_only: true } });
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("says when Discord didn't answer, and when they manage no server with the bot", () => {
    const invite = "https://discord.com/x";
    const { unmount } = show({}, true, { discordServers: { servers: null, invite } });
    expect(screen.getByText(/Discord didn't answer/)).toBeVisible();
    unmount();
    show({}, true, { discordServers: { servers: [], invite } });
    expect(screen.getByText(/isn't on any Discord server you manage/)).toBeVisible();
  });

  it("says where to be and who is moved, and lets each person choose", async () => {
    const { unmount } = show({ place, people: [nia, ben] });
    expect(screen.getByRole("link", { name: "Open the channel in Discord" })).toHaveAttribute(
      "href",
      place.link,
    );
    expect(screen.getByText("The bot moves Nia and Ben.")).toBeVisible();
    // What others see is said before they choose.
    const join = screen.getByRole("button", { name: "Have the bot move me" });
    expect(join).toHaveAccessibleDescription(/sees your Discord name/);
    await userEvent.click(join);
    expect(discord).toHaveBeenLastCalledWith("join");
    expect(screen.queryByRole("button", { name: "Stop using Discord" })).toBeNull();
    expect(await axeViolations(document.body)).toEqual([]);
    unmount();
    show({ place: { ...place, night: true }, people: [ana], failing: true }, true);
    expect(screen.getByText(/nobody can talk/)).toBeVisible();
    expect(screen.getByRole("alert")).toHaveTextContent(/move yourself/);
    await userEvent.click(screen.getByRole("button", { name: "Stop moving me" }));
    expect(discord).toHaveBeenLastCalledWith("leave");
    await userEvent.click(screen.getByRole("button", { name: "Stop using Discord" }));
    expect(discord).toHaveBeenLastCalledWith("stop");
  });

  it("lets whoever runs the game keep someone from talking, and says that others see it", async () => {
    const limits = [{ person: 2, name: "Ben", may: "nothing" as const }];
    const { unmount } = show({ place, people: [ana, nia], limits }, true);
    await userEvent.click(screen.getByText("Who may talk"));
    const theirs = screen.getByRole("combobox", { name: /Nia/ });
    expect(theirs).toHaveAccessibleDescription(/others on Discord can see/);
    expect(screen.getByRole("combobox", { name: /Ben/ })).toHaveValue("nothing");
    expect(screen.queryByRole("combobox", { name: /Ana/ })).toBeNull();
    await userEvent.selectOptions(theirs, "listen");
    expect(voice).toHaveBeenLastCalledWith({ let: { about: { person: 0 }, may: "listen" } });
    expect(await axeViolations(document.body)).toEqual([]);
    unmount();
    show({ place, people: [ana, nia] });
    expect(screen.queryByText("Who may talk")).toBeNull();
  });

  it("says why someone can't be moved", () => {
    show({ place }, false, { discordRefused: "no-discord" });
    expect(screen.getByRole("alert")).toHaveTextContent(/Add Discord to your account/);
  });
});
