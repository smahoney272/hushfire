import { expect, test, type Locator, type Page } from "@playwright/test";
import { check } from "./check";

const players = ["Ana", "Ben", "Cai", "Dee", "Eli"];

async function start(page: Page) {
  await page.goto("/in-person");
  await page.getByLabel("Who's playing?").fill(players.join("\n"));
  await page.getByRole("button", { name: "Start the game" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Setting up" })).toBeVisible();
}

async function toFirstNight(page: Page) {
  await page.getByRole("button", { name: "Deal at random" }).click();
  await page.getByRole("button", { name: "Show everyone their role" }).click();
  await page.getByRole("button", { name: "Everyone knows their role" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
}

test("a game runs with no internet, and survives a restart", async ({ page, context }) => {
  await page.goto("/in-person");
  await page.evaluate(() => navigator.serviceWorker.ready);
  await context.setOffline(true);
  await start(page);
  await toFirstNight(page);
  await page.reload();
  await expect(page.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  for (const name of players) {
    await expect(
      page.getByRole("region", { name: "Players" }).getByRole("button", { name }),
    ).toBeVisible();
  }
  await page.getByRole("button", { name: "Go back a step" }).click();
  await expect(page.getByText("Still to see their role")).toBeVisible();
});

test("rule changes are chosen by keyboard before a game, and listed in it", async ({ page }) => {
  await page.goto("/in-person");
  const ballots = page.getByRole("checkbox", { name: "Secret ballots" });
  await ballots.focus();
  await page.keyboard.press("Space");
  await expect(ballots).toBeChecked();
  await check(page);
  await page.getByLabel("Who's playing?").fill(players.join("\n"));
  await page.getByRole("button", { name: "Start the game" }).click();
  await page.getByText("Rule changes in this game").click();
  await expect(page.getByText(/never who cast them/)).toBeVisible();
  await check(page);
});

test("a setup is changed by keyboard before a game, and its role sheet follows", async ({
  page,
}) => {
  await page.goto("/in-person");
  await page.getByText("Change the setup").focus();
  await page.keyboard.press("Enter");
  await page.getByRole("checkbox", { name: "Seer" }).focus();
  await page.keyboard.press("Space");
  await page.getByLabel("With this many players").selectOption("7");
  await page.getByLabel("The werewolves", { exact: true }).selectOption("1");
  await expect(page.getByText("With 7 players, the numbers add up to 6.")).toBeVisible();
  await check(page);
  await page.getByLabel("The village", { exact: true }).selectOption("6");
  await expect(page.getByText("This can be played.")).toBeVisible();
  await page.getByLabel("Who's playing?").fill(players.join("\n"));
  await page.getByRole("button", { name: "Start the game" }).click();
  await page.getByText("What's changed in this setup").click();
  await expect(page.getByText("Left out: Seer")).toBeVisible();
  await check(page);
  await page.getByRole("link", { name: "Open the role sheet" }).click();
  await expect(page.getByRole("heading", { level: 1, name: /Role sheet/ })).toBeVisible();
  await expect(page.getByText("Protector", { exact: true }).first()).toBeVisible();
  await expect(page.getByText("Seer", { exact: true })).toHaveCount(0);
  await check(page);
});

test("a setup is kept on this device, and used again after a restart", async ({ page }) => {
  await page.goto("/in-person");
  await page.getByText("Change the setup").click();
  await page.getByRole("checkbox", { name: "Seer" }).uncheck();
  await page.getByText("Setups you've kept").click();
  await page.getByLabel("Name for the setup").fill("No seer");
  await page.getByLabel("Name for the setup").press("Enter");
  await expect(page.getByRole("heading", { name: "On this device" })).toBeVisible();
  await check(page);
  await page.reload();
  await page.getByText("Setups you've kept").click();
  await page.getByRole("button", { name: "Use this: No seer" }).click();
  await page.getByText("Change the setup (changed)").click();
  await expect(page.getByRole("checkbox", { name: "Seer" })).not.toBeChecked();
  await expect(page.getByText("This can be played.")).toBeVisible();
  await check(page);
});

test("the Narrator silences a player, and the board says so", async ({ page }) => {
  await page.goto("/in-person");
  await page.getByLabel("Who's playing?").fill(players.join("\n"));
  await page.getByRole("button", { name: "Start the game" }).click();
  await page.getByRole("button", { name: /^Cai/ }).first().click();
  await page.getByText("Correct something").click();
  await page.getByRole("checkbox", { name: "Silenced" }).click();
  await expect(page.getByRole("checkbox", { name: "Silenced" })).toBeChecked();
  await expect(page.getByRole("button", { name: /^Cai.*Silenced/ }).first()).toBeVisible();
  await check(page);
});

test("the Narrator notes what someone would rather be dealt", async ({ page }) => {
  await page.goto("/in-person");
  await page.getByLabel("Who's playing?").fill(players.join("\n"));
  await page.getByText("Has anyone asked for something?").click();
  // Everything, so whatever Cai is dealt goes against it.
  const cai = page.getByRole("group", { name: "Cai" });
  await cai.getByRole("checkbox", { name: "Rather not: The village" }).click();
  await cai.getByRole("checkbox", { name: "Rather not: The werewolves" }).click();
  await check(page);
  await page.getByRole("button", { name: "Start the game" }).click();
  await page.getByRole("button", { name: "Deal at random" }).click();
  await expect(page.getByText(/Cai would rather not have the role/)).toBeVisible();
  await check(page);
});

/** Puts a game in IndexedDB, as if it had been kept there. */
const putGame = (page: Page, text: unknown) =>
  page.evaluate(
    (text) =>
      new Promise<void>((resolve, reject) => {
        const opening = indexedDB.open("hushfire");
        opening.onerror = () => reject(opening.error ?? new Error("IndexedDB failed"));
        opening.onsuccess = () => {
          const db = opening.result;
          const writing = db.transaction("in-person", "readwrite");
          writing.objectStore("in-person").put(text, "game");
          writing.oncomplete = () => {
            db.close();
            resolve();
          };
          writing.onerror = () => reject(writing.error ?? new Error("IndexedDB failed"));
        };
      }),
    text,
  );

/** The game this device keeps, read straight from IndexedDB. */
const keptGame = (page: Page) =>
  page.evaluate(
    () =>
      new Promise<unknown>((resolve, reject) => {
        const opening = indexedDB.open("hushfire");
        opening.onerror = () => reject(opening.error ?? new Error("IndexedDB failed"));
        opening.onsuccess = () => {
          const db = opening.result;
          if (!db.objectStoreNames.contains("in-person")) {
            db.close();
            resolve(undefined);
            return;
          }
          const read = db.transaction("in-person").objectStore("in-person").get("game");
          read.onsuccess = () => {
            db.close();
            resolve(read.result);
          };
          read.onerror = () => reject(read.error ?? new Error("IndexedDB failed"));
        };
      }),
  );

test("the game is kept in IndexedDB, and one kept the old way moves there", async ({ page }) => {
  // Each step is in localStorage at once, and comes out once IndexedDB has it.
  const ahead = () => page.evaluate(() => localStorage.getItem("hushfire.in-person.v1"));
  await start(page);
  await expect.poll(ahead).toBeNull();
  const before = await keptGame(page);
  await toFirstNight(page);
  await expect.poll(ahead).toBeNull();
  const kept = await keptGame(page);
  expect(typeof kept).toBe("string");
  expect(kept).not.toBe(before);

  // A page closed before IndexedDB had the last step: the step left in localStorage wins.
  await putGame(page, before);
  await page.evaluate(
    (text) => localStorage.setItem("hushfire.in-person.v1", text as string),
    kept,
  );
  await page.reload();
  await expect(page.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  await expect.poll(ahead).toBeNull();
  expect(await keptGame(page)).toBe(kept);

  // A game kept before there was IndexedDB moves there the first time the board opens.
  await page.evaluate(
    (text) =>
      new Promise<void>((resolve, reject) => {
        localStorage.setItem("hushfire.in-person.v1", text as string);
        const deleting = indexedDB.deleteDatabase("hushfire");
        deleting.onsuccess = () => resolve();
        deleting.onerror = () => reject(deleting.error ?? new Error("IndexedDB failed"));
      }),
    kept,
  );
  await page.reload();
  await expect(page.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  await expect.poll(ahead).toBeNull();
  expect(await keptGame(page)).toBe(kept);
});

test("a card covers the whole screen, and Escape puts it away", async ({ page }) => {
  await start(page);
  await page.getByRole("button", { name: "Deal at random" }).click();
  await page.getByRole("button", { name: "Show everyone their role" }).click();
  await page.getByRole("button", { name: "Pass this device round" }).press("Enter");
  const card = page.getByRole("dialog", { name: "For Ana" });
  await expect(card).toBeVisible();
  await expect(card.getByRole("button", { name: "Show it" })).toBeFocused();
  const size = page.viewportSize();
  expect(await card.boundingBox()).toMatchObject({ x: 0, y: 0, ...size });
  await check(page);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog").getByText(/You are the/)).toBeVisible();
  await expect(page.getByRole("button", { name: "Got it, hide it" })).toBeFocused();
  await check(page);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "For Ben" })).toBeVisible();
  await expect(page.getByRole("dialog").getByText(/You are the/)).toBeHidden();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toBeHidden();
});

test("going back a step takes back a whole correction", async ({ page }) => {
  await start(page);
  await toFirstNight(page);
  const all = page.getByRole("region", { name: "Players" });
  await all.getByRole("button", { name: "Ben" }).click();
  await page.getByText("Correct something").click();
  await page.getByRole("button", { name: "Mark Ben as dead" }).click();
  await expect(page.getByRole("button", { name: "Mark Ben as alive" })).toBeVisible();
  await page.getByRole("button", { name: "Go back a step" }).click();
  await expect(page.getByRole("button", { name: "Mark Ben as dead" })).toBeVisible();
  await expect(page.getByText("Dead, not announced yet")).toBeHidden();
});

test("the rest can't be dealt around roles that don't fit together", async ({ page }) => {
  await start(page);
  const deal = page.getByRole("button", { name: "Deal at random" });
  await expect(deal).toBeVisible();
  await page.getByText("Choose roles by hand").click();
  for (const name of ["Ana", "Ben"]) {
    const choice = page.getByRole("group", { name: `Choose ${name}'s role` });
    await choice.getByRole("button", { name: "Seer" }).click();
    await choice.getByRole("button", { name: "Confirm" }).click();
  }
  await expect(page.getByText("The roles you've chosen don't fit together")).toBeVisible();
  await expect(deal).toBeHidden();
  await check(page);
});

/** Opens a correction to Ben, on the first night. */
async function correctBen(page: Page) {
  await page.getByRole("region", { name: "Players" }).getByRole("button", { name: "Ben" }).click();
  await page.getByText("Correct something").click();
}

/** Tells Ben something, whatever the deal, so the board has something to pass on. */
async function tellBen(page: Page) {
  await page.getByRole("button", { name: "Tell them" }).click();
  await expect(page.getByRole("region", { name: "What to tell" })).toBeVisible();
  await page.getByText("Board settings").click();
}

// One game, checked in three tests, because each check takes seconds and a busy computer doubles
// that. Each plays up to its part with everything opened on the way still open.
for (const colorScheme of ["dark", "light"] as const) {
  for (const width of [1280, 320]) {
    test.describe(`the board is accessible, ${colorScheme} at ${width}px`, () => {
      test.beforeEach(async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await page.setViewportSize({ width, height: 900 });
        await start(page);
      });

      test("setting up, and correcting someone at night", async ({ page }) => {
        await check(page);
        await toFirstNight(page);
        await correctBen(page);
        await check(page);
      });

      test("with something to tell and its settings open", async ({ page }) => {
        await toFirstNight(page);
        await correctBen(page);
        await tellBen(page);
        await check(page);
      });

      test("by day, during the discussion and after it", async ({ page }) => {
        await toFirstNight(page);
        await correctBen(page);
        await tellBen(page);
        for (let i = 0; i < 3; i += 1) {
          await page.getByRole("button", { name: /Send them back|End the night/ }).click();
        }
        await expect(page.getByRole("timer")).toBeVisible();
        await check(page);
        await page.getByRole("button", { name: /End the discussion/ }).click();
        await expect(page.getByText("For Ana")).toBeVisible();
        await check(page);
      });
    });
  }
}

test("the Narrator records a claim and a verdict by keyboard", async ({ page }) => {
  await start(page);
  await toFirstNight(page);
  await page.getByText("Claims, madness and secrets", { exact: true }).click();
  const press = async (button: string, group: string) => {
    await page.getByRole("group", { name: group }).getByRole("button", { name: button }).focus();
    await page.keyboard.press("Enter");
  };
  await press("Dee", "Record a claim: who made it?");
  await press("Confirm", "Record a claim: who made it?");
  const role = page.getByRole("group", { name: "What did Dee claim to be?" });
  await role.getByRole("button").first().focus();
  await page.keyboard.press("Enter");
  await press("Confirm", "What did Dee claim to be?");
  const story = page.getByRole("region", { name: "The story so far" });
  await expect(story.getByText(/^Dee claimed to be the /)).toBeVisible();

  await press("Cai", "Judge a statement: whose?");
  await press("Confirm", "Judge a statement: whose?");
  await press("Yes", "Was Cai's statement true?");
  await check(page);
  await page.getByRole("region", { name: "Players" }).getByRole("button", { name: /^Cai/ }).click();
  await expect(page.getByText(/^Said something true on day/)).toBeVisible();
  await check(page);
});

test("the Narrator writes a note by keyboard, and it stays after a restart", async ({ page }) => {
  await start(page);
  await toFirstNight(page);
  await page.getByText("Notes", { exact: true }).click();
  const box = page.getByRole("textbox", { name: "Write a note" });
  await box.focus();
  await page.keyboard.type("Ben looked up too soon");
  await expect(page.getByText("22 of 500 characters")).toBeVisible();
  await check(page);
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  const story = page.getByRole("region", { name: "The story so far" });
  await expect(story.getByText("Note: Ben looked up too soon")).toBeVisible();
  await page.reload();
  await expect(story.getByText("Note: Ben looked up too soon")).toBeVisible();
});

test("the Narrator changes how long the discussion has", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await start(page);
  await page.getByText("Timers", { exact: true }).click();
  const discussion = page.getByRole("group", { name: "Discussion" });
  await discussion.getByLabel("When time runs out").selectOption("Wait for you");
  await discussion.getByLabel("Seconds").fill("10");
  await discussion.getByRole("button", { name: "Save Discussion" }).click();
  await expect(discussion.getByRole("alert")).toHaveText("From 30 to 3,600 seconds");
  await discussion.getByLabel("Seconds").fill("600");
  await discussion.getByRole("button", { name: "Save Discussion" }).click();
  await expect(discussion.getByText("This was changed during this game.")).toBeVisible();
  await check(page);
  await page.reload();
  await page.getByText("Timers", { exact: true }).click();
  await expect(discussion.getByLabel("Seconds")).toHaveValue("600");
});

test("the table shows in a second window, which follows the board offline", async ({
  page,
  context,
}) => {
  await start(page);
  const opened = context.waitForEvent("page");
  await page.getByRole("link", { name: "Open it in a new window" }).click();
  const display = await opened;
  await expect(display.getByRole("heading", { level: 1, name: "Setting up" })).toBeVisible();
  await check(display);
  await context.setOffline(true);
  await toFirstNight(page);
  await expect(display.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  for (const name of players) await expect(display.getByText(name).first()).toBeVisible();
  await check(display);
  // It can be opened again at any point, and nobody plays from it.
  await context.setOffline(false);
  await display.reload();
  await expect(display.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  await expect(display.getByRole("button", { name: "Go back a step" })).toHaveCount(0);
  await page.reload();
  await page.getByRole("button", { name: "Go back a step" }).click();
  await expect(display.getByRole("heading", { level: 1, name: "Setting up" })).toBeVisible();
  await page.close();
  await expect(display.getByText(/^Waiting for the Narrator's board/)).toBeVisible();
});

test("night falls on the table display, and any press skips it", async ({ page, context }) => {
  await start(page);
  const opened = context.waitForEvent("page");
  await page.getByRole("link", { name: "Open it in a new window" }).click();
  const display = await opened;
  await expect(display.getByRole("heading", { level: 1, name: "Setting up" })).toBeVisible();
  // Held still partway, so it's there to be seen.
  await display.evaluate(() => {
    type Animate = (this: Element, ...how: Parameters<Element["animate"]>) => Animation;
    const animate: Animate = Reflect.get<Element, "animate">(Element.prototype, "animate");
    Element.prototype.animate = function (...how) {
      const animation = animate.apply(this, how);
      animation.pause();
      animation.currentTime = 1000;
      return animation;
    };
  });
  await toFirstNight(page);
  const falling = display.locator(".night-falls");
  await expect(falling).toBeVisible();
  await expect(falling).toHaveText("Night falls");
  await test.info().attach("night falls", {
    body: await display.screenshot(),
    contentType: "image/png",
  });
  await display.keyboard.press("Escape");
  await expect(falling).toHaveCount(0);
  await expect(display.getByRole("heading", { level: 1, name: "Night" })).toBeVisible();
  // The Narrator has the night to get on with, so nothing covers the board.
  await expect(page.locator(".night-falls")).toHaveCount(0);
  await check(display);
});

test("the Narrator drags a player to where they sit", async ({ page }) => {
  await start(page);
  const seats = page.getByRole("region", { name: "Players" });
  await seats.getByRole("button", { name: "Circle" }).click();
  const circle = seats.getByRole("list", { name: /circle/i });
  const order = async () => {
    const all = await circle.getByRole("listitem").allTextContents();
    return all.map((text) => players.find((name) => text.includes(name)));
  };
  expect(await order()).toEqual(players);
  const middleOf = async (name: string) => {
    const box = await circle.getByRole("button", { name }).boundingBox();
    return { x: (box?.x ?? 0) + (box?.width ?? 0) / 2, y: (box?.y ?? 0) + (box?.height ?? 0) / 2 };
  };
  await circle.getByRole("button", { name: "Ben" }).scrollIntoViewIfNeeded();
  const [ben, cai, dee] = [await middleOf("Ben"), await middleOf("Cai"), await middleOf("Dee")];
  await page.mouse.move(ben.x, ben.y);
  await page.mouse.down();
  await page.mouse.move((cai.x + dee.x) / 2, (cai.y + dee.y) / 2, { steps: 5 });
  await page.mouse.up();
  await expect.poll(order).toEqual(["Ana", "Cai", "Ben", "Dee", "Eli"]);
  // Dragging someone doesn't choose them, and a press still does.
  const moved = circle.getByRole("button", { name: "Ben" });
  await expect(moved).toHaveAttribute("aria-pressed", "false");
  await check(page);
  await moved.click();
  await expect(moved).toHaveAttribute("aria-pressed", "true");
});

test("the Narrator puts a marker on a player, moves it and takes it off", async ({ page }) => {
  await start(page);
  const seats = page.getByRole("region", { name: "Players" });
  await seats.getByRole("button", { name: "Circle" }).click();
  const circle = seats.getByRole("list", { name: /circle/i });
  const seat = (name: string) => circle.getByRole("button", { name });
  const drag = async (from: Locator, to: Locator) => {
    await from.scrollIntoViewIfNeeded();
    const middle = async (of: Locator) => {
      const box = await of.boundingBox();
      return [
        (box?.x ?? 0) + (box?.width ?? 0) / 2,
        (box?.y ?? 0) + (box?.height ?? 0) / 2,
      ] as const;
    };
    const [start, end] = [await middle(from), await middle(to)];
    await page.mouse.move(...start);
    await page.mouse.down();
    await page.mouse.move(...end, { steps: 5 });
    await page.mouse.up();
  };
  const tray = seats.locator(".marker-tray .marker", { hasText: "Silenced" });
  const token = circle.locator(".marker", { hasText: "Silenced" });
  await drag(tray, seat("Ben"));
  await expect(seat("Ben")).toHaveAccessibleName(/silenced/i);
  await expect(token).toHaveCount(1);
  await check(page);
  await drag(token, seat("Dee"));
  await expect(seat("Dee")).toHaveAccessibleName(/silenced/i);
  await expect(seat("Ben")).not.toHaveAccessibleName(/silenced/i);
  // Let go away from everyone, it comes off.
  await drag(token, seats.locator(".circle__fire"));
  await expect(token).toHaveCount(0);
  await expect(seat("Dee")).not.toHaveAccessibleName(/silenced/i);
});
