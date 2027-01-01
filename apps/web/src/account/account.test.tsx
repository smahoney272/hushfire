import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import { renderAt } from "../test/render";
import { readLink } from "./api";
import type { AccountView, SessionView } from "./generated/protocol";

const CHALLENGE = "0b4c7e8e-2a8b-4f1a-9d55-3c1f0e2b7a10";

const account = (methods = 1): AccountView => ({
  id: "a7c1",
  age_band: "18+",
  age_asked: null,
  country: null,
  methods: [
    { id: "m1", kind: "email", label: "ada@example.org", added: 0, last_used: null },
    ...(methods > 1
      ? [{ id: "m2", kind: "email", label: "ada@work.example", added: 1, last_used: null }]
      : []),
  ],
  recovery_codes_left: 0,
  team: null,
  banned: false,
  unseen: 0,
  profile: { name: null, pronouns: null, pronouns_for: "everyone", picture: null },
  photo: null,
});

const sessions: SessionView[] = [
  {
    id: "s1",
    device: "computer",
    place: null,
    created: 0,
    last_used: 1_700_000_000,
    current: true,
  },
  {
    id: "s2",
    device: "phone",
    place: "Leeds, United Kingdom",
    created: 0,
    last_used: 1_700_000_000,
    current: false,
  },
];

type Reply = [number, unknown] | (() => [number, unknown]);

/**
 * A fake server: each route answers from a queue, or with its last answer once the queue is
 * down to one. Every request is recorded.
 */
function server(routes: Record<string, Reply[]>) {
  const requests: { method: string; path: string; body: unknown }[] = [];
  const fetched = vi.fn((path: string, init?: RequestInit) => {
    const method = init?.method ?? "GET";
    const body: unknown = init?.body ? JSON.parse(init.body as string) : undefined;
    requests.push({ method, path, body });
    const queue = routes[`${method} ${path}`];
    const reply = queue && queue.length > 1 ? queue.shift() : queue?.[0];
    const [status, json] = (typeof reply === "function" ? reply() : reply) ?? [404, null];
    return Promise.resolve(
      new Response(json === null ? null : JSON.stringify(json), {
        status,
        headers: { "content-type": "application/json" },
      }),
    );
  });
  vi.stubGlobal("fetch", fetched);
  return requests;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("signing in", () => {
  it("makes an account from an email code and the age screen", async () => {
    const requests = server({
      "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]],
      "POST /api/auth/email": [[202, { challenge: CHALLENGE }]],
      "POST /api/auth/email/verify": [
        [400, { reason: "wrong-code", tries_left: 4 }],
        [200, { outcome: "new-account", signup: "f".repeat(64) }],
      ],
      "POST /api/auth/signup": [
        [201, { account: account(), deletion_cancelled: false, recovery_codes: null }],
      ],
    });
    await renderAt("/sign-in");
    const nav = screen.getByRole("navigation", { name: "Main" });
    expect(await within(nav).findByRole("link", { name: "Sign in" })).toBeInTheDocument();

    await userEvent.type(screen.getByLabelText("Email address"), "ada@example.org");
    await userEvent.click(screen.getByRole("button", { name: "Send me a code" }));
    expect(
      await screen.findByRole("heading", { level: 1, name: "Check your email" }),
    ).toHaveFocus();
    expect(screen.getByText(/We sent a code to ada@example.org/)).toBeInTheDocument();

    await userEvent.type(screen.getByLabelText("Code from the email"), "AAAA-AAAA");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("You have 4 more tries.");
    expect(screen.getByLabelText("Code from the email")).toHaveAttribute("aria-invalid", "true");

    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(
      await screen.findByRole("heading", { level: 1, name: "Make your account" }),
    ).toBeVisible();
    expect(screen.getByText(/Nobody else ever sees them/)).toBeInTheDocument();
    await userEvent.selectOptions(screen.getByLabelText("Month"), "6");
    await userEvent.type(screen.getByLabelText("Year"), "1990");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));

    expect(
      await screen.findByRole("heading", { level: 1, name: "You're signed in" }),
    ).toBeVisible();
    expect(within(nav).getByRole("link", { name: "Account" })).toBeInTheDocument();
    expect(requests.find((r) => r.path === "/api/auth/signup")?.body).toEqual({
      signup: "f".repeat(64),
      born: { year: 1990, month: 6 },
    });
  });

  it("turns away someone the age rules keep out, without saying why", async () => {
    server({
      "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]],
      "POST /api/auth/email": [[202, { challenge: CHALLENGE }]],
      "POST /api/auth/email/verify": [[200, { outcome: "new-account", signup: "e".repeat(64) }]],
      "POST /api/auth/signup": [[403, { reason: "refused", tries_left: null }]],
    });
    await renderAt("/sign-in");
    await userEvent.type(screen.getByLabelText("Email address"), "kid@example.org");
    await userEvent.click(screen.getByRole("button", { name: "Send me a code" }));
    await userEvent.type(await screen.findByLabelText("Code from the email"), "BBBBBBBB");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    await userEvent.selectOptions(await screen.findByLabelText("Month"), "1");
    await userEvent.type(screen.getByLabelText("Year"), "2020");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Sorry, you can't play here.");
  });

  it("signs in from an email's link, and clears the code from the address bar", async () => {
    const requests = server({
      "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]],
      "POST /api/auth/email/verify": [
        [
          200,
          {
            outcome: "signed-in",
            account: account(),
            deletion_cancelled: true,
            recovery_codes: null,
          },
        ],
      ],
    });
    window.history.replaceState(null, "", `/sign-in/email#${CHALLENGE}.ABCD-EFGH`);
    await renderAt("/sign-in/email");
    expect(
      await screen.findByRole("heading", { level: 1, name: "You're signed in" }),
    ).toBeVisible();
    expect(screen.getByRole("alert")).toHaveTextContent("cancelled");
    expect(requests.find((r) => r.path === "/api/auth/email/verify")?.body).toEqual({
      challenge: CHALLENGE,
      code: "ABCD-EFGH",
    });
    expect(window.location.hash).toBe("");
  });

  it("signs in with a recovery code instead", async () => {
    server({
      "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]],
      "POST /api/auth/recovery": [
        [400, { reason: "wrong-recovery-code", tries_left: null }],
        [200, { account: account(), deletion_cancelled: false, recovery_codes: null }],
      ],
    });
    await renderAt("/sign-in");
    await userEvent.click(
      screen.getByRole("button", { name: "Sign in with a recovery code instead" }),
    );
    await userEvent.type(await screen.findByLabelText("Recovery code"), "HUSH-FYRE-DEV2-ADMN");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("isn't right, or it's been used");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(
      await screen.findByRole("heading", { level: 1, name: "You're signed in" }),
    ).toBeVisible();
  });

  it("passes axe on every step it can reach without a server", async () => {
    server({ "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]] });
    const { container } = await renderAt("/sign-in");
    expect(await axeViolations(container)).toEqual([]);
  });
});

describe("the account page", () => {
  it("lists ways in and sessions, and keeps the last way in", async () => {
    const requests = server({
      "GET /api/account": [[200, account(2)]],
      "GET /api/account/sessions": [
        [200, sessions],
        [200, sessions.slice(0, 1)],
      ],
      "DELETE /api/account/methods/m2": [[200, account(1)]],
      "DELETE /api/account/sessions/s2": [[204, null]],
    });
    const { container } = await renderAt("/account");
    expect(await screen.findByText("ada@work.example")).toBeInTheDocument();
    expect(await screen.findByText(/A phone/)).toBeInTheDocument();
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.click(screen.getByRole("button", { name: "Remove ada@work.example" }));
    await waitFor(() => expect(screen.queryByText("ada@work.example")).not.toBeInTheDocument());
    expect(screen.getByText("Your only way in, so it can't be removed")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Remove/ })).not.toBeInTheDocument();

    await userEvent.click(
      screen.getByRole("button", { name: "Sign out A phone near Leeds, United Kingdom" }),
    );
    await waitFor(() => expect(screen.queryByText(/A phone/)).not.toBeInTheDocument());
    expect(
      requests.some((r) => r.method === "DELETE" && r.path === "/api/account/sessions/s2"),
    ).toBe(true);
  });

  it("shows roughly where each session was last used, where the instance can tell", async () => {
    server({
      "GET /api/account": [[200, account(1)]],
      "GET /api/account/sessions": [[200, sessions]],
    });
    await renderAt("/account");
    expect(await screen.findByText(/near Leeds, United Kingdom$/)).toBeInTheDocument();
    // The session with no place says only when.
    const items = screen.getAllByRole("listitem").map((item) => item.textContent);
    const computer = items.find((text) => text.includes("A computer"));
    expect(computer).toMatch(/Last used /);
    expect(computer).not.toMatch(/near/);
  });

  it("shows new recovery codes once", async () => {
    const codes = Array.from({ length: 10 }, (_, i) => `ABCD-EFGH-JKMN-PQR${i + 2}`);
    server({
      "GET /api/account": [
        [200, account()],
        [200, { ...account(), recovery_codes_left: 10 }],
      ],
      "GET /api/account/sessions": [[200, sessions.slice(0, 1)]],
      "POST /api/account/recovery-codes": [[200, { codes }]],
    });
    await renderAt("/account");
    await userEvent.click(await screen.findByRole("button", { name: "Make recovery codes" }));
    const region = await screen.findByRole("region", { name: "Your new recovery codes" });
    expect(within(region).getAllByRole("listitem")).toHaveLength(10);
    expect(within(region).getByRole("alert")).toHaveTextContent("won't be shown again");
  });

  it("downloads the account's data as a file, and offers it again before deleting", async () => {
    const data = { format: 1, account: { id: "a1", born: { year: 1987, month: 11 } } };
    const requests = server({
      "GET /api/account": [[200, account()]],
      "GET /api/account/sessions": [[200, []]],
      "GET /api/account/data": [
        [503, { reason: "unavailable", tries_left: null }],
        [200, data],
      ],
    });
    const files: Blob[] = [];
    const names: string[] = [];
    vi.stubGlobal(
      "URL",
      Object.assign(URL, {
        createObjectURL: (file: Blob) => `blob:${files.push(file)}`,
        revokeObjectURL: () => undefined,
      }),
    );
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (
      this: HTMLAnchorElement,
    ) {
      names.push(this.download);
    });
    const { container } = await renderAt("/account");
    const yours = within(await screen.findByRole("region", { name: "Your data" }));
    expect(yours.getByText(/anything about other people/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);

    const button = yours.getByRole("button", { name: "Download my data" });
    await userEvent.click(button);
    expect(await yours.findByRole("alert")).toHaveTextContent("Something went wrong");
    expect(files).toEqual([]);
    await userEvent.click(button);
    await waitFor(() => expect(files).toHaveLength(1));
    expect(JSON.parse(await files[0]!.text())).toEqual(data);
    expect(names[0]).toMatch(/^my-data-\d{4}-\d\d-\d\d\.json$/);
    expect(yours.queryByRole("alert")).toBeNull();

    const deletion = within(screen.getByRole("region", { name: "Delete your account" }));
    expect(deletion.queryByRole("button", { name: "Download my data" })).toBeNull();
    await userEvent.click(deletion.getByRole("button", { name: "Delete my account" }));
    await userEvent.click(deletion.getByRole("button", { name: "Download my data" }));
    await waitFor(() => expect(files).toHaveLength(2));
    // Asking for the data deletes nothing.
    expect(requests.some((r) => r.path === "/api/account/deletion")).toBe(false);
    expect(await axeViolations(container)).toEqual([]);
    click.mockRestore();
  });

  it("deletes the account after a second tap, and says how to keep it", async () => {
    const requests = server({
      "GET /api/account": [[200, account()]],
      "GET /api/account/sessions": [[200, sessions.slice(0, 1)]],
      "POST /api/account/deletion": [[200, { due: 1_700_600_000 }]],
    });
    await renderAt("/account");
    await userEvent.click(await screen.findByRole("button", { name: "Delete my account" }));
    expect(screen.getByRole("alert")).toHaveTextContent("deleted in 7 days");
    await userEvent.click(screen.getByRole("button", { name: "Keep my account" }));
    expect(requests.some((r) => r.path === "/api/account/deletion")).toBe(false);

    await userEvent.click(screen.getByRole("button", { name: "Delete my account" }));
    await userEvent.click(screen.getByRole("button", { name: /Yes, delete it/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent("sign in again before then");
    const nav = screen.getByRole("navigation", { name: "Main" });
    expect(within(nav).getByRole("link", { name: "Sign in" })).toBeInTheDocument();
  });
});

describe("correcting an age", () => {
  const born = async (month: string, year: string) => {
    const part = within(screen.getByRole("region", { name: "Your age group" }));
    await userEvent.selectOptions(part.getByLabelText("Month"), month);
    await userEvent.type(part.getByLabelText("Year"), year);
    await userEvent.click(part.getByRole("button", { name: "Continue" }));
    return part;
  };
  const signedIn = {
    "GET /api/account": [[200, account()]] as Reply[],
    "GET /api/account/sessions": [[200, sessions.slice(0, 1)]] as Reply[],
  };

  it("says what can follow and asks again before sending, and then what the account has", async () => {
    const requests = server({
      ...signedIn,
      "POST /api/account/age": [
        [200, { account: { ...account(), age_band: "16-17" }, decision: null }],
      ],
    });
    const { container } = await renderAt("/account");
    expect(await screen.findByText("Your account has you as 18 or over.")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Correct my date of birth" }));
    expect(await axeViolations(container)).toEqual([]);
    const part = await born("May", "2010");
    expect(part.getByRole("alert")).toHaveTextContent("You were born in May 2010?");
    expect(part.getByText(/a moderator has to agree first/)).toBeVisible();
    expect(requests.some((r) => r.path === "/api/account/age")).toBe(false);
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.click(part.getByRole("button", { name: "Yes, that's right" }));
    expect(await part.findByText("Your account has you as 16 or 17.")).toBeVisible();
    const sent = requests.find((r) => r.path === "/api/account/age");
    expect(sent?.body).toEqual({ year: 2010, month: 5 });
  });

  it("says that an older age waits, and why a moderator didn't agree to one", async () => {
    const young = { ...account(), age_band: "13-15" };
    server({
      ...signedIn,
      "GET /api/account": [[200, { ...young, age_asked: { refused: "Ask a parent to write." } }]],
      "POST /api/account/age": [
        [200, { account: { ...young, age_asked: { refused: null } }, decision: null }],
      ],
    });
    await renderAt("/account");
    expect(await screen.findByText("Ask a parent to write.")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Correct my date of birth" }));
    const part = await born("May", "2000");
    await userEvent.click(part.getByRole("button", { name: "Yes, that's right" }));
    expect(await part.findByText(/stays as it is until a moderator agrees/)).toBeVisible();
    expect(part.queryByText("Ask a parent to write.")).toBeNull();
  });

  it("takes someone who can't have an account to the decision, signed out", async () => {
    server({
      ...signedIn,
      "POST /api/account/age": [[200, { account: null, decision: "d1" }]],
      "GET /api/actions/d1": [[404, { reason: "not-found" }]],
    });
    await renderAt("/account");
    await userEvent.click(await screen.findByRole("button", { name: "Correct my date of birth" }));
    const part = await born("May", "2020");
    await userEvent.click(part.getByRole("button", { name: "Yes, that's right" }));
    const nav = await screen.findByRole("navigation", { name: "Main" });
    expect(await within(nav).findByRole("link", { name: "Sign in" })).toBeInTheDocument();
    await waitFor(() =>
      expect(screen.queryByRole("region", { name: "Your age group" })).toBeNull(),
    );
    localStorage.clear();
  });
});

describe("the account's country", () => {
  it("is shown to its owner where it matters, and can be put right or cleared", async () => {
    const requests = server({
      "GET /api/account": [[200, { ...account(), country: { code: "GB" } }]],
      "GET /api/account/sessions": [[200, sessions.slice(0, 1)]],
      "POST /api/account/country": [
        [200, { ...account(), country: { code: "SE" } }],
        [200, { ...account(), country: { code: null } }],
      ],
    });
    const { container } = await renderAt("/account");
    const part = within(await screen.findByRole("region", { name: "Your country" }));
    const choice = part.getByRole("combobox", { name: "Country" });
    expect(choice).toHaveDisplayValue("United Kingdom");
    expect(await axeViolations(container)).toEqual([]);
    for (const [name, country] of [
      ["Sweden", "SE"],
      ["Not given", null],
    ] as const) {
      await userEvent.selectOptions(choice, name);
      await userEvent.click(part.getByRole("button", { name: "Save my country" }));
      await waitFor(() =>
        expect(requests.filter((r) => r.method === "POST").at(-1)?.body).toEqual({ country }),
      );
    }
  });

  it("isn't mentioned where nothing keeps one", async () => {
    server({
      "GET /api/account": [[200, account()]],
      "GET /api/account/sessions": [[200, sessions.slice(0, 1)]],
    });
    await renderAt("/account");
    await screen.findByRole("region", { name: "Your age group" });
    expect(screen.queryByRole("region", { name: "Your country" })).toBeNull();
  });
});

describe("an email's link", () => {
  it("is read from the fragment, and anything else isn't", () => {
    expect(readLink(`#${CHALLENGE}.ABCD-EFGH`)).toEqual({
      challenge: CHALLENGE,
      code: "ABCD-EFGH",
    });
    expect(readLink("")).toBeUndefined();
    expect(readLink("#nonsense")).toBeUndefined();
    expect(readLink(`#${CHALLENGE}.<script>`)).toBeUndefined();
  });
});

/** A browser with passkeys: `create` and `get` answer as a device would, or as these say. */
function passkeyBrowser(answers: { create?: () => unknown; get?: () => unknown } = {}) {
  const bytes = (...values: number[]) => new Uint8Array(values).buffer;
  const credential = (response: object) => ({
    id: "AQID",
    rawId: bytes(1, 2, 3),
    type: "public-key",
    response,
    getClientExtensionResults: () => ({}),
  });
  const create = vi.fn<(options: unknown) => unknown>(
    answers.create ??
      (() =>
        credential({
          attestationObject: bytes(4),
          clientDataJSON: bytes(5),
          getTransports: () => ["internal"],
        })),
  );
  const get = vi.fn<(options: unknown) => unknown>(
    answers.get ??
      (() =>
        credential({
          authenticatorData: bytes(6),
          clientDataJSON: bytes(7),
          signature: bytes(8),
          userHandle: bytes(9),
        })),
  );
  vi.stubGlobal("PublicKeyCredential", function PublicKeyCredential() {});
  Object.defineProperty(navigator, "credentials", {
    value: {
      create: (o: unknown) => Promise.resolve(create(o)),
      get: (o: unknown) => Promise.resolve(get(o)),
    },
    configurable: true,
  });
  return { create, get };
}

const creation = {
  ceremony: "c".repeat(64),
  options: {
    publicKey: {
      rp: { id: "localhost", name: "Hushfire" },
      user: { id: "AQID", name: "Hushfire", displayName: "Hushfire" },
      challenge: "AAEC",
      pubKeyCredParams: [{ type: "public-key", alg: -7 }],
      authenticatorSelection: { residentKey: "required", userVerification: "required" },
    },
  },
};

const request = {
  ceremony: "d".repeat(64),
  options: { publicKey: { challenge: "AAEC", rpId: "localhost", userVerification: "required" } },
};

const passkeyAccount: AccountView = {
  id: "a7c1",
  age_band: "18+",
  age_asked: null,
  country: null,
  methods: [{ id: "m9", kind: "passkey", label: "My passkey", added: 0, last_used: null }],
  recovery_codes_left: 10,
  team: null,
  banned: false,
  unseen: 0,
  profile: { name: null, pronouns: null, pronouns_for: "everyone", picture: null },
  photo: null,
};

describe("passkeys", () => {
  afterEach(() => {
    Reflect.deleteProperty(navigator, "credentials");
  });

  it("signs in with a passkey, with nothing typed", async () => {
    const { get } = passkeyBrowser();
    const requests = server({
      "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]],
      "POST /api/auth/passkey": [[200, request]],
      "POST /api/auth/passkey/verify": [
        [200, { account: passkeyAccount, deletion_cancelled: false, recovery_codes: null }],
      ],
    });
    await renderAt("/sign-in");
    await userEvent.click(await screen.findByRole("button", { name: "Sign in with a passkey" }));
    expect(
      await screen.findByRole("heading", { level: 1, name: "You're signed in" }),
    ).toBeVisible();
    const asked = get.mock.calls[0]?.[0] as { publicKey: { challenge: ArrayBuffer } };
    expect([...new Uint8Array(asked.publicKey.challenge)]).toEqual([0, 1, 2]);
    expect(requests.find((r) => r.path === "/api/auth/passkey/verify")?.body).toEqual({
      ceremony: "d".repeat(64),
      credential: {
        id: "AQID",
        rawId: "AQID",
        type: "public-key",
        response: {
          authenticatorData: "Bg",
          clientDataJSON: "Bw",
          signature: "CA",
          userHandle: "CQ",
        },
        extensions: {},
      },
    });
  });

  it("says so when the passkey isn't used, and lets them try again", async () => {
    passkeyBrowser({
      get: () => {
        throw new DOMException("cancelled", "NotAllowedError");
      },
    });
    server({
      "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]],
      "POST /api/auth/passkey": [[200, request]],
    });
    await renderAt("/sign-in");
    await userEvent.click(await screen.findByRole("button", { name: "Sign in with a passkey" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The passkey wasn't used.");
    expect(screen.getByRole("button", { name: "Sign in with a passkey" })).toBeEnabled();
  });

  it("makes an account with a passkey, and shows its recovery codes once", async () => {
    const { create } = passkeyBrowser();
    const codes = Array.from({ length: 10 }, (_, i) => `CODE-${i}AAA-BBBB-CCCC`);
    const requests = server({
      "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]],
      "POST /api/auth/passkey": [[200, request]],
      "POST /api/auth/passkey/signup": [[200, creation]],
      "POST /api/auth/passkey/signup/verify": [
        [201, { account: passkeyAccount, deletion_cancelled: false, recovery_codes: codes }],
      ],
    });
    const { container } = await renderAt("/sign-in");
    await userEvent.click(
      await screen.findByRole("button", { name: "Make an account with a passkey" }),
    );
    await userEvent.selectOptions(await screen.findByLabelText("Month"), "6");
    await userEvent.type(screen.getByLabelText("Year"), "1990");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(
      await screen.findByRole("heading", { level: 1, name: "Make your passkey" }),
    ).toHaveFocus();
    const name = screen.getByLabelText("Passkey name");
    expect(name).toHaveValue("My passkey");
    await userEvent.clear(name);
    await userEvent.type(name, "Phone");
    await userEvent.click(screen.getByRole("button", { name: "Make the passkey" }));

    expect(
      await screen.findByRole("heading", { level: 1, name: "Your account is made" }),
    ).toBeVisible();
    const list = screen.getByRole("region", { name: "Your new recovery codes" });
    expect(within(list).getAllByRole("listitem")).toHaveLength(10);
    expect(await axeViolations(container)).toEqual([]);
    const asked = create.mock.calls[0]?.[0] as { publicKey: { user: { id: ArrayBuffer } } };
    expect([...new Uint8Array(asked.publicKey.user.id)]).toEqual([1, 2, 3]);
    expect(requests.find((r) => r.path === "/api/auth/passkey/signup")?.body).toEqual({
      born: { year: 1990, month: 6 },
    });
    expect(requests.find((r) => r.path === "/api/auth/passkey/signup/verify")?.body).toMatchObject({
      ceremony: "c".repeat(64),
      name: "Phone",
    });

    await userEvent.click(screen.getByRole("button", { name: "I've saved them" }));
    expect(
      await screen.findByRole("heading", { level: 1, name: "You're signed in" }),
    ).toBeVisible();
  });

  it("asks for no passkey when the connection has made too many accounts", async () => {
    const { create } = passkeyBrowser();
    server({
      "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]],
      "POST /api/auth/passkey/signup": [[429, { reason: "too-many-accounts", tries_left: null }]],
    });
    const { container } = await renderAt("/sign-in");
    await userEvent.click(
      await screen.findByRole("button", { name: "Make an account with a passkey" }),
    );
    await userEvent.selectOptions(await screen.findByLabelText("Month"), "6");
    await userEvent.type(screen.getByLabelText("Year"), "1990");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/^Too many accounts/);
    expect(create).not.toHaveBeenCalled();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says why an account wasn't made when passkeys are the only way in", async () => {
    passkeyBrowser();
    const { methods } = instance.accounts;
    instance.accounts.methods = ["passkey"];
    try {
      server({
        "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]],
        "POST /api/auth/passkey/signup": [[403, { reason: "not-open", tries_left: null }]],
      });
      await renderAt("/sign-in");
      await userEvent.click(
        await screen.findByRole("button", { name: "Make an account with a passkey" }),
      );
      await userEvent.selectOptions(await screen.findByLabelText("Month"), "6");
      await userEvent.type(screen.getByLabelText("Year"), "1990");
      await userEvent.click(screen.getByRole("button", { name: "Continue" }));
      expect(await screen.findByRole("alert")).toHaveTextContent(/isn't open yet/);
    } finally {
      instance.accounts.methods = methods;
    }
  });

  it("adds a passkey from the account page", async () => {
    passkeyBrowser();
    const withPasskey: AccountView = {
      ...account(),
      methods: [...account().methods, passkeyAccount.methods[0]!],
    };
    const requests = server({
      "GET /api/account": [[200, account()]],
      "GET /api/account/sessions": [[200, sessions]],
      "POST /api/account/methods/passkey": [[200, creation]],
      "POST /api/account/methods/passkey/verify": [[200, withPasskey]],
    });
    await renderAt("/account");
    await userEvent.click(await screen.findByRole("button", { name: "Add a passkey" }));
    await userEvent.click(await screen.findByRole("button", { name: "Make the passkey" }));
    expect(await screen.findByText("My passkey")).toBeVisible();
    expect(
      requests.find((r) => r.path === "/api/account/methods/passkey/verify")?.body,
    ).toMatchObject({ ceremony: "c".repeat(64), name: "My passkey" });
  });
});

describe("Discord", () => {
  beforeEach(() => {
    instance.accounts.methods.push("discord");
  });
  afterEach(() => {
    instance.accounts.methods.splice(instance.accounts.methods.indexOf("discord"), 1);
  });

  const discordAccount: AccountView = {
    id: "a7c1",
    age_band: "18+",
    age_asked: null,
    country: null,
    methods: [{ id: "m5", kind: "discord", label: "Nelly", added: 0, last_used: null }],
    recovery_codes_left: 10,
    team: null,
    banned: false,
    unseen: 0,
    profile: { name: null, pronouns: null, pronouns_for: "everyone", picture: null },
    photo: null,
  };

  it("asks the server where Discord's page is", async () => {
    const requests = server({
      "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]],
      "POST /api/auth/discord": [[503, { reason: "unavailable", tries_left: null }]],
    });
    await renderAt("/sign-in");
    await userEvent.click(await screen.findByRole("button", { name: "Sign in with Discord" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Something went wrong");
    expect(requests.some((r) => r.method === "POST" && r.path === "/api/auth/discord")).toBe(true);
  });

  it("makes an account when Discord sends the browser back, and clears the code", async () => {
    const codes = Array.from({ length: 10 }, (_, i) => `CODE-${i}AAA-BBBB-CCCC`);
    const requests = server({
      "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]],
      "POST /api/auth/discord/verify": [[200, { outcome: "new-account", signup: "9".repeat(64) }]],
      "POST /api/auth/signup": [
        [201, { account: discordAccount, deletion_cancelled: false, recovery_codes: codes }],
      ],
    });
    window.history.replaceState(null, "", "/sign-in/discord?code=abc&state=xyz");
    await renderAt("/sign-in/discord?code=abc&state=xyz");
    expect(
      await screen.findByRole("heading", { level: 1, name: "Make your account" }),
    ).toBeVisible();
    expect(window.location.search).toBe("");
    expect(requests.find((r) => r.path === "/api/auth/discord/verify")?.body).toEqual({
      code: "abc",
      state: "xyz",
    });
    await userEvent.selectOptions(screen.getByLabelText("Month"), "6");
    await userEvent.type(screen.getByLabelText("Year"), "1990");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(
      await screen.findByRole("heading", { level: 1, name: "Your account is made" }),
    ).toBeVisible();
  });

  it("says so when the person said no at Discord", async () => {
    server({ "GET /api/account": [[401, { reason: "signed-out", tries_left: null }]] });
    window.history.replaceState(null, "", "/sign-in/discord?error=access_denied");
    await renderAt("/sign-in/discord?error=access_denied");
    expect(await screen.findByRole("alert")).toHaveTextContent("Discord sign-in was cancelled.");
    expect(screen.getByLabelText("Email address")).not.toHaveAttribute("aria-invalid", "true");
  });

  it("adds a Discord account to the signed-in one", async () => {
    server({
      "GET /api/account": [[200, account()]],
      "POST /api/auth/discord/verify": [[200, { outcome: "added", ...discordAccount }]],
    });
    window.history.replaceState(null, "", "/sign-in/discord?code=abc&state=xyz");
    const { container } = await renderAt("/sign-in/discord?code=abc&state=xyz");
    expect(await screen.findByRole("heading", { level: 1, name: "Discord added" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });
});
