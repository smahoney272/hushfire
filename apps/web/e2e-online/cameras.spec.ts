import { expect, type Page } from "@playwright/test";
import { check } from "../e2e/check";
import { giveRoles, seated, start } from "./table";
import { test } from "./test";

// Everyone's camera is Chromium's pretend one, which shows a clock.
test.use({
  permissions: ["microphone", "camera"],
  launchOptions: {
    ...(process.env.PW_CHROMIUM_PATH ? { executablePath: process.env.PW_CHROMIUM_PATH } : {}),
    args: ["--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream"],
  },
});

const voice = (page: Page) => page.getByRole("region", { name: "Voice", exact: true });
const cameras = (page: Page) => page.getByRole("region", { name: "Cameras" });
const press = (page: Page, name: string) =>
  cameras(page).getByRole("button", { name, exact: true }).press("Enter");

/** How wide each picture is that's playing on a page. */
const playing = (page: Page) =>
  cameras(page)
    .locator("video")
    .evaluateAll((all) => all.map((one) => (one as HTMLVideoElement).videoWidth));

test("a camera is seen by the table in the day, and by nobody at night", async ({ browser }) => {
  test.slow();
  const { narrator, players } = await seated(browser, "adults-only");
  const [ana, ben] = players as [Page, Page];
  for (const page of [narrator, ana, ben]) {
    await voice(page).getByRole("button", { name: "Join voice" }).click();
    await expect(page.getByRole("region", { name: "Your voice" })).toBeVisible({ timeout: 20_000 });
  }
  await expect(cameras(ana)).toHaveCount(0);
  // It's ticked once the server says so.
  const allowed = voice(narrator).getByLabel("People can have their cameras on");
  await allowed.click();
  await expect(allowed).toBeChecked();
  await press(ana, "Turn camera on");
  for (const page of [narrator, ana, ben]) {
    await expect
      .poll(async () => (await playing(page))[0] ?? 0, { timeout: 30_000 })
      .toBeGreaterThan(0);
  }
  await expect(cameras(narrator).getByRole("list")).toContainText("Ana");

  // A small picture is sent once the app knows how small it's shown, and a larger one to someone who wants her larger.
  const whole = 640;
  await expect.poll(async () => (await playing(ben))[0], { timeout: 30_000 }).toBeLessThan(whole);
  await press(ben, "Make larger: Ana");
  await expect.poll(async () => (await playing(ben))[0], { timeout: 30_000 }).toBe(whole);
  await check(ben);
  await press(ben, "Hide Ana's camera for you");
  await expect(cameras(ben).locator("video")).toHaveCount(0);
  await press(ben, "Show Ana's camera again");
  await expect(cameras(ben).locator("video")).toHaveCount(1, { timeout: 30_000 });

  // Blurring needs nothing from anywhere but the instance.
  const asked = new Set<string>();
  ana.on("request", (request) => asked.add(new URL(request.url()).host));
  await cameras(ana).getByLabel("Blur what's behind me").click();
  const drawn = () =>
    cameras(ana)
      .locator("video")
      .evaluateAll((all) =>
        all.some((one) => {
          const { srcObject, videoWidth } = one as HTMLVideoElement;
          const [track] = (srcObject as MediaStream | null)?.getVideoTracks() ?? [];
          return track instanceof CanvasCaptureMediaStreamTrack && videoWidth > 0;
        }),
      );
  await expect.poll(drawn, { timeout: 60_000 }).toBe(true);
  await expect
    .poll(async () => (await playing(ben))[0] ?? 0, { timeout: 60_000 })
    .toBeGreaterThan(0);
  await expect(cameras(ana).getByRole("alert")).toHaveCount(0);
  expect([...asked].filter((host) => !/^(localhost|127\.0\.0\.1)(:|$)/.test(host))).toEqual([]);

  // Once they're round the table, she's in her seat as well, unless whoever is looking doesn't want that.
  await start(narrator, players);
  const inSeat = ben.locator(".hf-seat__token video");
  const inSeats = cameras(ben).getByLabel("Show cameras in people's seats too");
  await inSeats.setChecked(true);
  await expect(inSeat).toHaveCount(1);
  await expect
    .poll(() => inSeat.evaluate((one) => (one as HTMLVideoElement).videoWidth), { timeout: 30_000 })
    .toBeGreaterThan(0);
  await check(ben);
  await inSeats.setChecked(false);
  await expect(inSeat).toHaveCount(0);
  await inSeats.setChecked(true);

  // At night it's off, on her own screen as well.
  await giveRoles(narrator, players);
  await expect(inSeat).toHaveCount(0);
  for (const page of [narrator, ana, ben]) {
    await expect(cameras(page).getByText(/^Cameras are asleep/)).toBeVisible();
    await expect(cameras(page).locator("video")).toHaveCount(0);
  }
  await check(ana);
});
