import { SCREEN_FORMAT } from "@hushfire/engine";
import { axeViolations } from "@hushfire/ui/testing";
import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AccountView } from "../account/generated/protocol";
import { returnRoom, setReturnRoom } from "../account/returnRoom";
import { renderAt } from "../test/render";
import { rememberRoom } from "./keys";

// This instance has rooms on, and accounts by email.
vi.mock("../instance", async (original) => {
  const { instance } = await original<typeof import("../instance")>();
  return { instance: { ...instance, rooms: { ...instance.rooms, online: "invite_only" } } };
});

const room = "0123456789abcdef0123456789abcdef";
const challenge = "0b4c7e8e-2a8b-4f1a-9d55-3c1f0e2b7a10";

const account: AccountView = {
  id: "a7c1",
  age_band: "18+",
  age_asked: null,
  country: null,
  methods: [{ id: "m1", kind: "email", label: "ana@example.org", added: 0, last_used: null }],
  recovery_codes_left: 0,
  team: null,
  banned: false,
  unseen: 0,
  profile: { name: null, pronouns: null, pronouns_for: "everyone", picture: null },
  photo: null,
};
const signedOut = [401, { reason: "signed-out", tries_left: null }] as const;

/** A fake server: each route has one answer, which a test can change. */
function server(routes: Record<string, readonly [number, unknown]>) {
  const requests: { route: string; body: unknown }[] = [];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    const route = `${init?.method ?? "GET"} ${path}`;
    requests.push({ route, body: init?.body ? JSON.parse(init.body as string) : undefined });
    const [status, json] = routes[route] ?? [404, null];
    return Promise.resolve(new Response(json === null ? null : JSON.stringify(json), { status }));
  });
  const asked = (route: string) => requests.filter((r) => r.route === route).map((r) => r.body);
  return { routes, asked };
}

/** The room's WebSocket. It opens at once, and the test says what the room sends. */
class FakeSocket {
  static readonly OPEN = 1;
  static all: FakeSocket[] = [];
  readyState = 1;
  sent: unknown[] = [];
  onopen: (() => void) | null = null;
  onmessage: ((event: { data: string }) => void) | null = null;
  onclose: (() => void) | null = null;
  constructor() {
    FakeSocket.all.push(this);
    queueMicrotask(() => this.onopen?.());
  }
  send(text: string) {
    this.sent.push(JSON.parse(text));
  }
  close() {
    this.readyState = 3;
  }
}

const person = (id: number, name: string) => ({ id, name, connected: true });
const lobby = {
  lobby: {
    you: 1,
    narrator: person(0, "Nia"),
    players: [person(1, "Ana")],
    least: 5,
    most: 15,
    game: "werewolf",
    audience: "mixed",
  },
};

/** The room lets this device in, to its lobby. */
async function letIn() {
  await waitFor(() => expect(FakeSocket.all.at(-1)?.sent).toHaveLength(2));
  act(() => FakeSocket.all.at(-1)?.onmessage?.({ data: JSON.stringify(lobby) }));
  await screen.findByRole("heading", { level: 1, name: "The lobby" });
}

const place = () => screen.findByRole("region", { name: "Keep your place" });

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
  FakeSocket.all = [];
  vi.stubGlobal("WebSocket", FakeSocket);
});
afterEach(() => vi.unstubAllGlobals());

describe("a guest in a room", () => {
  beforeEach(() => rememberRoom({ room, key: "ana-key", name: "Ana" }));

  it("signs in without leaving the room, and keeps their place", async () => {
    const { asked } = server({
      "GET /api/account": signedOut,
      "GET /api/account/rooms": [200, []],
      "POST /api/auth/email": [202, { challenge }],
      "POST /api/auth/email/verify": [
        200,
        { outcome: "signed-in", account, deletion_cancelled: false, recovery_codes: null },
      ],
      [`POST /api/account/rooms/${room}`]: [204, null],
    });
    const { container } = await renderAt(`/online/${room}`);
    await letIn();
    const offer = within(await place());
    expect(offer.getByText(/Nobody else in the room is told/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.click(offer.getByRole("button", { name: "Sign in or make an account" }));
    const heading = await screen.findByRole("heading", { level: 1, name: "Sign in" });
    await waitFor(() => expect(heading).toHaveFocus());
    expect(screen.getByText(/the game goes on while you do this/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.type(screen.getByLabelText("Email address"), "ana@example.org");
    await userEvent.click(screen.getByRole("button", { name: "Send me a code" }));
    await userEvent.type(await screen.findByLabelText("Code from the email"), "ABCDEFGH");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));

    expect(await screen.findByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
    expect(await within(await place()).findByText(/belongs to your account/)).toBeVisible();
    expect(asked(`POST /api/account/rooms/${room}`)).toEqual([{ key: "ana-key" }]);
    // It was one connection all along, so nobody saw them go.
    expect(FakeSocket.all).toHaveLength(1);
    expect(returnRoom()).toBeUndefined();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("hears when the game needs them, and can go back without signing in", async () => {
    server({ "GET /api/account": signedOut });
    await renderAt(`/online/${room}`);
    await letIn();
    await userEvent.click(await screen.findByRole("button", { name: /Sign in or make/ }));
    const prompts = [{ id: "vote" }];
    const view = { table: { status: "playing" }, you: { seat: 0, told: [], prompts } };
    const update = { format: SCREEN_FORMAT, place: { edition: 0, step: 1 }, view };
    act(() =>
      FakeSocket.all[0]?.onmessage?.({
        data: JSON.stringify({ view: { ...update, linesBefore: 0, lines: [] } }),
      }),
    );
    expect(await screen.findByText("The game is waiting for you.")).toBeVisible();
    act(() => FakeSocket.all[0]?.onmessage?.({ data: JSON.stringify(lobby) }));
    await userEvent.click(screen.getByRole("button", { name: "Back to the room" }));
    expect(await screen.findByRole("heading", { level: 1, name: "The lobby" })).toBeVisible();
    expect(returnRoom()).toBeUndefined();
  });

  it("already signed in, is asked first, and told why when it can't be done", async () => {
    const { routes, asked } = server({
      "GET /api/account": [200, account],
      "GET /api/account/rooms": [200, []],
      [`POST /api/account/rooms/${room}`]: [409, { reason: "seat-taken", tries_left: null }],
    });
    await renderAt(`/online/${room}`);
    await letIn();
    const button = await screen.findByRole("button", { name: "Keep it with my account" });
    expect(asked(`POST /api/account/rooms/${room}`)).toEqual([]);
    await userEvent.click(button);
    expect(await screen.findByRole("alert")).toHaveTextContent("Another account already has");

    routes[`POST /api/account/rooms/${room}`] = [204, null];
    await userEvent.click(button);
    expect(await within(await place()).findByText(/belongs to your account/)).toBeVisible();
    expect(screen.getByRole("heading", { name: "Keep your place" })).toHaveFocus();
  });

  it("back from Discord's page, finds the way to the room", async () => {
    server({
      "GET /api/account": signedOut,
      "POST /api/auth/recovery": [
        200,
        { account, deletion_cancelled: false, recovery_codes: null },
      ],
    });
    setReturnRoom(room);
    await renderAt("/sign-in");
    await userEvent.click(screen.getByRole("button", { name: /with a recovery code instead/ }));
    await userEvent.type(await screen.findByLabelText("Recovery code"), "ABCD");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    const back = await screen.findByRole("link", { name: "Back to your room" });
    expect(back).toHaveAttribute("href", `/online/${room}`);
  });
});

describe("a signed-in device that never joined", () => {
  it("takes the account's place, with a ticket and no age screen", async () => {
    server({
      "GET /api/account": [200, account],
      "GET /api/account/rooms": [200, [{ room, name: "Ana" }]],
      "POST /api/auth/ticket": [200, { ticket: "one-time" }],
    });
    await renderAt(`/online/${room}`);
    await letIn();
    expect(FakeSocket.all[0]?.sent[0]).toEqual({ "enter-signed-in": { ticket: "one-time" } });
    expect(within(await place()).getByText(/belongs to your account/)).toBeVisible();
    // Nothing about the room is left on this device.
    expect(localStorage.getItem("hushfire.rooms.v1")).toBeNull();
  });

  it("is asked to join a room its account isn't in", async () => {
    server({
      "GET /api/account": [200, account],
      "GET /api/account/rooms": [200, []],
    });
    await renderAt(`/online/${room}`);
    expect(await screen.findByRole("link", { name: "Account" })).toBeVisible();
    expect(screen.getByRole("heading", { level: 1, name: "Before you join" })).toBeVisible();
    expect(FakeSocket.all).toEqual([]);
  });

  it("finds the account's rooms where rooms are opened", async () => {
    server({
      "GET /api/account": [200, account],
      "GET /api/account/rooms": [200, [{ room, name: "Ana" }]],
    });
    await renderAt("/online");
    expect(await screen.findByRole("link", { name: "Room 0123, as Ana" })).toBeVisible();
  });
});
