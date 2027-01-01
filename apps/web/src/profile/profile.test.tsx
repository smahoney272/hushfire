import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type {
  AccountRefused,
  AccountView,
  KudosCount,
  ProfileView,
} from "../account/generated/protocol";
import { instance } from "../instance";
import { renderAt } from "../test/render";

const empty: ProfileView = { name: null, pronouns: null, pronouns_for: "everyone", picture: null };
const account = (profile: ProfileView, more: Partial<AccountView> = {}): AccountView => ({
  id: "id-ana",
  age_band: "18+",
  age_asked: null,
  country: null,
  methods: [],
  recovery_codes_left: 0,
  team: null,
  banned: false,
  unseen: 0,
  profile,
  photo: null,
  ...more,
});

let sent: ProfileView[];
let kudos: KudosCount[] = [];
/** A server with one account, which refuses its next changes for the reasons given. */
function server(profile: ProfileView, refusals: AccountRefused[] = []) {
  sent = [];
  let kept = profile;
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (path === "/api/account/profile") {
      const asked = JSON.parse(init?.body as string) as ProfileView;
      sent.push(asked);
      const reason = refusals.shift();
      if (reason) return Promise.resolve(Response.json({ reason }, { status: 400 }));
      kept = asked;
    }
    if (path === "/api/account/kudos") return Promise.resolve(Response.json(kudos));
    if (path.startsWith("/api/account/") && path !== "/api/account/profile")
      return Promise.resolve(Response.json([]));
    return Promise.resolve(Response.json(account(kept)));
  });
}

const { accounts, safety } = structuredClone(instance);
beforeEach(() => {
  instance.accounts = { ...accounts, methods: ["passkey"] };
});
afterEach(() => {
  instance.accounts = accounts;
  instance.safety = safety;
  vi.unstubAllGlobals();
});

const save = () => userEvent.click(screen.getByRole("button", { name: "Save" }));

describe("the profile page", () => {
  it("says what they were thanked for and by how many people", async () => {
    server(empty);
    const nobody = await renderAt("/account/profile");
    expect(await screen.findByText(/Nobody has yet/)).toBeVisible();
    nobody.unmount();
    kudos = [
      { kind: "great-narrator", count: 12 },
      { kind: "welcoming", count: 1 },
    ];
    const { container } = await renderAt("/account/profile");
    expect(await screen.findByText("Running the game well: 12 people")).toBeVisible();
    expect(screen.getByText("Making people welcome: 1 person")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    kudos = [];
  });

  it("saves a name, pronouns, who sees them and a picture", async () => {
    server(empty);
    const { container } = await renderAt("/account/profile");
    await userEvent.type(await screen.findByLabelText("Your name"), " Ana ");
    await userEvent.type(screen.getByLabelText(/^Your pronouns/), "she/her");
    await userEvent.click(screen.getByRole("radio", { name: "People in my spaces" }));
    expect(screen.getByRole("radio", { name: "Made from your name" })).toBeChecked();
    await userEvent.click(screen.getByRole("radio", { name: "Owl" }));
    expect(await axeViolations(container)).toEqual([]);
    await save();
    expect(sent).toEqual([
      { name: "Ana", pronouns: "she/her", pronouns_for: "spaces", picture: "owl" },
    ]);
    expect(await screen.findAllByText("Your profile is saved.")).not.toHaveLength(0);
  });

  it("starts with what's there, and can empty it", async () => {
    server({ name: "Ana", pronouns: "she/her", pronouns_for: "nobody", picture: "owl" });
    await renderAt("/account/profile");
    const name = await screen.findByLabelText("Your name");
    expect(name).toHaveValue("Ana");
    expect(screen.getByRole("radio", { name: "Owl" })).toBeChecked();
    expect(screen.getByRole("radio", { name: /^Nobody/ })).toBeChecked();
    await userEvent.clear(name);
    await userEvent.clear(screen.getByLabelText(/^Your pronouns/));
    await userEvent.click(screen.getByRole("radio", { name: "Made from your name" }));
    await save();
    expect(sent).toEqual([{ ...empty, pronouns_for: "nobody" }]);
  });

  it("points to what was refused, and lets a moderator look again", async () => {
    server({ ...empty, name: "Ana" }, ["pronouns-blocked", "bad-profile", "name-changed"]);
    await renderAt("/account/profile");
    const pronouns = await screen.findByLabelText(/^Your pronouns/);
    await userEvent.type(pronouns, "rude/word");
    await save();
    expect(await screen.findByRole("alert")).toHaveTextContent(/^Those pronouns have a word/);
    expect(pronouns).toBeInvalid();
    expect(pronouns).toHaveAccessibleDescription(/Those pronouns have a word/);
    const name = screen.getByLabelText("Your name");
    expect(name).toBeValid();
    expect(screen.getByText("Ask a moderator to allow it")).toBeInTheDocument();
    await save();
    await waitFor(() => expect(name).toBeInvalid());
    expect(pronouns).toBeInvalid();
    await save();
    expect(await screen.findByText(/A moderator had you change that name/)).toBeVisible();
    expect(screen.queryByText("Ask a moderator to allow it")).toBeNull();
  });

  it("is linked from the account page, with the picture", async () => {
    server({ ...empty, name: "Ana", picture: "owl" });
    const { container } = await renderAt("/account");
    const link = await screen.findByRole("link", { name: "Change your profile" });
    expect(link).toHaveAttribute("href", "/account/profile");
    expect(container.querySelector('[data-picture="owl"]')).toBeInTheDocument();
  });
});

/** A server that keeps photos, or refuses one for this reason. */
function photos(more: Partial<AccountView>, refusal?: AccountRefused) {
  const asked: [string, unknown][] = [];
  let now = account(empty, more);
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (path === "/api/account/photo") {
      asked.push([init?.method ?? "GET", init?.body]);
      if (refusal) return Promise.resolve(Response.json({ reason: refusal }, { status: 400 }));
      now = { ...now, photo: init?.method === "PUT" ? "p2" : null };
    }
    return Promise.resolve(Response.json(now));
  });
  return asked;
}

const file = new File(["photo"], "me.png", { type: "image/png" });

describe("a photo of their own", () => {
  it("is sent when it's chosen, and can be removed", async () => {
    const asked = photos({});
    const { container } = await renderAt("/account/profile");
    const input = await screen.findByLabelText("Choose a photo");
    expect(input).toHaveAccessibleDescription(/nothing else in the file/);
    await userEvent.upload(input, file);
    expect(await screen.findByRole("img", { name: "Your photo" })).toHaveAttribute(
      "src",
      "/api/photos/p2",
    );
    expect(screen.getByText("Your photo is saved.")).toBeInTheDocument();
    expect(asked).toEqual([["PUT", file]]);
    expect(screen.getByLabelText("Choose another photo")).toBeInTheDocument();
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.click(screen.getByRole("button", { name: "Remove your photo" }));
    await waitFor(() => expect(screen.queryByRole("img", { name: "Your photo" })).toBeNull());
    expect(screen.getByRole("heading", { name: "A photo of your own" })).toHaveFocus();
    expect(asked[1]).toEqual(["DELETE", undefined]);
  });

  it("says why one can't be used", async () => {
    photos({}, "photo-taken-down");
    await renderAt("/account/profile");
    const input = await screen.findByLabelText("Choose a photo");
    await userEvent.upload(input, file);
    expect(await screen.findByRole("alert")).toHaveTextContent(/A moderator took that photo down/);
    expect(input).toBeInvalid();
    expect(input).toHaveAccessibleDescription(/A moderator took that photo down/);
  });

  it("isn't offered to anyone under 18, or where the instance has none", async () => {
    photos({ age_band: "16-17" });
    const { unmount } = await renderAt("/account/profile");
    await screen.findByLabelText("Your name");
    expect(screen.queryByText("A photo of your own")).toBeNull();
    unmount();

    instance.safety = { ...safety, photos: false };
    photos({});
    const later = await renderAt("/account/profile");
    await screen.findByLabelText("Your name");
    expect(screen.queryByText("A photo of your own")).toBeNull();
    later.unmount();

    // One from before it was turned off can still be removed.
    photos({ photo: "p1" });
    await renderAt("/account/profile");
    expect(await screen.findByRole("button", { name: "Remove your photo" })).toBeVisible();
    expect(screen.queryByLabelText(/^Choose/)).toBeNull();
  });
});
