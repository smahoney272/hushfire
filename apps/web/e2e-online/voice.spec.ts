import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { expect, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { deal, seated } from "./table";
import { test } from "./test";

// Everyone's microphone is Chromium's pretend one, which beeps about once a second.
test.use({
  permissions: ["microphone"],
  launchOptions: {
    ...(process.env.PW_CHROMIUM_PATH ? { executablePath: process.env.PW_CHROMIUM_PATH } : {}),
    args: ["--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream"],
  },
});

declare global {
  interface Window {
    /** One for every track that has reached the page, to measure how loud it is. */
    meters: AnalyserNode[];
  }
}

const voice = (page: Page) => page.getByRole("region", { name: "Voice", exact: true });
const yours = (page: Page) => page.getByRole("region", { name: "Your voice" });

/** Joins the room's voice, with a meter on every track that arrives. */
async function joinVoice(page: Page) {
  await page.evaluate(() => {
    window.meters = [];
    const sound = new AudioContext();
    window.RTCPeerConnection = class extends RTCPeerConnection {
      constructor(configuration?: RTCConfiguration) {
        super(configuration);
        this.addEventListener("track", ({ track }) => {
          const meter = sound.createAnalyser();
          sound.createMediaStreamSource(new MediaStream([track])).connect(meter);
          window.meters.push(meter);
        });
      }
    };
  });
  await voice(page).getByRole("button", { name: "Join voice" }).click();
  await expect(yours(page)).toBeVisible({ timeout: 20_000 });
}

/** Whether any sound reaches a page over a few beeps. */
const hears = (page: Page) =>
  page.evaluate(async () => {
    let loudest = 0;
    const until = Date.now() + 3000;
    while (Date.now() < until) {
      for (const meter of window.meters) {
        const wave = new Float32Array(meter.fftSize);
        meter.getFloatTimeDomainData(wave);
        loudest = Math.max(loudest, ...wave);
      }
      await new Promise((done) => setTimeout(done, 30));
    }
    return loudest > 0.01;
  });

test("the square is heard by everyone, and the pack by whoever is in it", async ({ browser }) => {
  test.slow();
  const { narrator, players } = await seated(browser);
  const [ana, ben, cai] = players as [Page, Page, Page];

  // What the room tells Ben, to come into voice with an app of their own later.
  const passes: { url: string; token: string }[] = [];
  ben.on("websocket", (socket) => {
    if (!socket.url().includes("/rooms/")) return;
    socket.on("framereceived", ({ payload }) => {
      const said = JSON.parse(String(payload)) as { "voice-pass"?: (typeof passes)[0] };
      if (said["voice-pass"]) passes.push(said["voice-pass"]);
    });
  });
  await ben.reload();

  for (const page of [narrator, ana, ben]) await joinVoice(page);
  await expect(voice(cai).getByRole("list", { name: "In voice now" })).toHaveText(/Nia.*Ana.*Ben/);
  for (const page of [narrator, ana, ben]) {
    await expect(yours(page)).toContainText("You're talking to the whole table.");
    await expect.poll(() => hears(page), { timeout: 30_000 }).toBe(true);
  }
  await voice(ana).locator("summary").click();
  await check(ana);
  await check(narrator);

  // Nobody hears a microphone that's off.
  for (const page of [narrator, ana]) {
    await yours(page).getByRole("button", { name: "Turn microphone off" }).press("Enter");
  }
  await expect.poll(() => hears(ben), { timeout: 30_000 }).toBe(false);
  for (const page of [narrator, ana]) {
    await yours(page).getByRole("button", { name: "Turn microphone on" }).press("Enter");
  }

  await deal(narrator, players);
  await expect(yours(ben)).toContainText("Nobody can hear you now.");
  await yours(narrator).getByLabel("Talk in").selectOption("The pack");
  for (const page of [narrator, ana]) {
    await expect(yours(page)).toContainText("You're talking in The pack.");
    await expect.poll(() => hears(page), { timeout: 30_000 }).toBe(true);
  }
  // Ben's app isn't told that anyone is talking, and nothing reaches it.
  await expect.poll(() => hears(ben), { timeout: 30_000 }).toBe(false);
  await expect(voice(ben)).not.toContainText("talking");

  // An app that asks for everything, with Ben's own pass, is given nothing private.
  await voice(ben).getByRole("button", { name: "Leave voice" }).click();
  passes.length = 0;
  await voice(ben).getByRole("button", { name: "Join voice" }).click();
  await expect.poll(() => passes.length).toBe(1);
  // The page's own policy lets no such script in, but an app of his own wouldn't ask it.
  const client = createRequire(import.meta.url).resolve("livekit-client");
  await ben.evaluate(readFileSync(client, "utf8"));
  const got = await ben.evaluate(async ([pass]) => {
    if (!pass) throw new Error("no pass");
    const { Room } = (window as unknown as { LivekitClient: typeof import("livekit-client") })
      .LivekitClient;
    const room = new Room();
    await room.connect(pass.url, pass.token, { autoSubscribe: true });
    await new Promise((done) => setTimeout(done, 5000));
    const tracks = [...room.remoteParticipants.values()].flatMap((person) =>
      [...person.trackPublications.values()].map(
        ({ trackName, isSubscribed }) => `${person.identity} ${trackName} ${isSubscribed}`,
      ),
    );
    return tracks.sort();
  }, passes);
  // The Narrator is 0 and Ana is 1. Their tracks for the square stay his to have, so that losing them can't tell him
  // that they're somewhere private, and nothing is on them now.
  expect(got).toEqual(["0 private false", "0 square true", "1 private false", "1 square true"]);
  expect(await hears(ben)).toBe(false);

  // Leaving voice is seen by everyone.
  await voice(ana).getByRole("button", { name: "Leave voice" }).press("Enter");
  await expect(voice(cai).getByRole("list", { name: "In voice now" })).not.toContainText("Ana");
});
