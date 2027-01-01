import type { Night } from "@hushfire/engine";
import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createWording } from "../game/wording";
import { renderInApp } from "../test/render";
import { NightCalls } from "./NightCalls";

const night = (slot: number, roles: string[], planning = false): Night => ({
  number: 1,
  slot,
  slots: 3,
  roles,
  planning,
});
const evening = [undefined, night(1, [], true), night(2, ["werewolf"]), night(3, ["seer"])];

function Table({ aloud, steps }: { aloud: boolean; steps: (Night | undefined)[] }) {
  const [at, setAt] = useState(0);
  return (
    <>
      <button onClick={() => setAt(at + 1)}>Next step</button>
      <NightCalls
        night={steps[at]}
        wording={createWording(() => "", "werewolf", "en")}
        aloud={aloud}
      />
    </>
  );
}
const next = () => userEvent.click(screen.getByRole("button", { name: "Next step" }));

const spoken: string[] = [];

describe("calling the night", () => {
  beforeEach(() => {
    spoken.length = 0;
    vi.stubGlobal(
      "SpeechSynthesisUtterance",
      class {
        lang = "";
        constructor(readonly text: string) {}
      },
    );
    vi.stubGlobal("speechSynthesis", {
      cancel: vi.fn(),
      speak: ({ text }: { text: string }) => spoken.push(text),
    });
  });
  afterEach(() => vi.unstubAllGlobals());

  it("says who closes their eyes and who opens them, by role", async () => {
    renderInApp(<Table aloud steps={[...evening, undefined]} />);
    expect(screen.queryByText("Say to the room")).toBeNull();
    await next();
    expect(screen.getByText("“Night falls. Everyone, close your eyes.”")).toBeVisible();
    await next();
    await next();
    expect(screen.getByText(/close your eyes. Seer, open your eyes/)).toBeVisible();
    expect(await axeViolations(document.body)).toEqual([]);
    await next();
    expect(screen.queryByText("Say to the room")).toBeNull();
    expect(spoken).toEqual([
      "Night falls. Everyone, close your eyes.",
      "Werewolf, open your eyes.",
      "Werewolf, close your eyes. Seer, open your eyes.",
      "Seer, close your eyes. It's morning. Everyone, open your eyes.",
    ]);
  });

  it("stays quiet unless it's asked to speak", async () => {
    renderInApp(<Table aloud={false} steps={evening} />);
    await next();
    await next();
    expect(spoken).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Say it out loud" }));
    expect(spoken).toEqual(["Werewolf, open your eyes."]);
  });

  it("says nothing when the board is opened again halfway through a night", () => {
    renderInApp(<Table aloud steps={[night(2, ["werewolf"])]} />);
    expect(spoken).toEqual([]);
    expect(screen.getByText("“Werewolf, open your eyes.”")).toBeVisible();
  });

  it("can still be read where a device can't speak", async () => {
    vi.unstubAllGlobals();
    renderInApp(<Table aloud steps={evening} />);
    await next();
    expect(screen.getByText(/^“Night falls/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Say it out loud" })).toBeNull();
  });
});
