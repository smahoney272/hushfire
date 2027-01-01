import { axeViolations } from "@hushfire/ui/testing";
import { expect, it } from "vitest";
import { screen } from "@testing-library/react";
import { createWording } from "../game/wording";
import { renderInApp } from "../test/render";
import { ReadySoFar } from "./ReadySoFar";

const table = { status: "playing" as const, seats: [], roles: [], deadlines: [] };
const wording = createWording((seat) => ["Ana", "Ben", "Cai"][seat] ?? "", "werewolf");

it("counts who is ready, and names them only where the game does", async () => {
  const { rerender } = renderInApp(
    <main>
      <ReadySoFar table={{ ...table, ready: { ready: 2, needed: 3 } }} wording={wording} />
    </main>,
  );
  expect(screen.getByText("2 of 3 ready to vote")).toBeVisible();
  rerender(
    <main>
      <ReadySoFar
        table={{ ...table, ready: { ready: 2, needed: 3, seats: [0, 2] } }}
        wording={wording}
      />
    </main>,
  );
  expect(screen.getByText(/Ready so far: Ana and Cai/)).toBeVisible();
  expect(await axeViolations(document.body)).toEqual([]);
});
