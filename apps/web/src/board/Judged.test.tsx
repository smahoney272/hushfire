import type { Prompt } from "@hushfire/engine";
import { Button, PromptControl } from "@hushfire/ui";
import { render, screen } from "@testing-library/react";
import axe from "axe-core";
import { describe, expect, it } from "vitest";
import { Judged, judgedAbility } from "./Judged";

const prompt = (label: string, kind: Prompt["kind"]): Prompt => ({
  id: "decide-1-2",
  label,
  standing: "asked",
  kind,
  wording: {
    key: "night-decide-judge",
    details: { ability: { name: "read-the-bones" }, holder: { seat: 0 } },
  },
  canChange: false,
});

describe("a judged ability on the Narrator's board", () => {
  it("is a decision the Narrator acknowledges, naming the ability", () => {
    expect(judgedAbility(prompt("decide", "acknowledge"))).toBe("read-the-bones");
    expect(judgedAbility(prompt("close-slot", "acknowledge"))).toBeUndefined();
    expect(judgedAbility(prompt("decide", "yes-no"))).toBeUndefined();
  });

  it("is also a text box for the Narrator's note, naming the ability", () => {
    expect(judgedAbility(prompt("decide", { write: { most: 500 } }))).toBe("read-the-bones");
    expect(judgedAbility(prompt("note", { write: { most: 500 } }))).toBeUndefined();
  });

  it("shows the ability's words above the button that says it's done", async () => {
    // The board sits in the app's main landmark.
    render(
      <main>
        <Judged words="Each night, read a player's fortune in the bones.">
          <Button>Read the bones for Ana: done</Button>
        </Judged>
      </main>,
    );
    const words = screen.getByText("Each night, read a player's fortune in the bones.");
    const button = screen.getByRole("button", { name: "Read the bones for Ana: done" });
    expect(words.compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false } },
    });
    expect(results.violations).toEqual([]);
  });

  it("shows the ability's words above the box for the note, which can be left", async () => {
    const note: Prompt = {
      ...prompt("decide", { write: { most: 500 } }),
      pass: { key: "judge-done", details: {} },
    };
    const words: Record<string, string> = {
      "night-decide-judge": "Read the bones for Ana: your note of what you did",
      "judge-done": "Done, without a note",
    };
    const sent: unknown[] = [];
    render(
      <main>
        <Judged words="Each night, read a player's fortune in the bones.">
          <PromptControl
            prompt={note}
            say={(text) => words[text.key] ?? text.key}
            seatName={(seat) => `Seat ${seat}`}
            words={{
              yes: "Yes",
              no: "No",
              confirm: "Confirm",
              pick: () => "",
              together: () => "",
              characters: (count, most) => `${count} of ${most} characters`,
              unavailable: "(no longer kept)",
            }}
            onAnswer={(answer) => sent.push(answer)}
          />
        </Judged>
      </main>,
    );
    const ability = screen.getByText("Each night, read a player's fortune in the bones.");
    const box = screen.getByRole("textbox", {
      name: "Read the bones for Ana: your note of what you did",
    });
    expect(ability.compareDocumentPosition(box) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    screen.getByRole("button", { name: "Done, without a note" }).click();
    expect(sent).toEqual(["pass"]);
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false } },
    });
    expect(results.violations).toEqual([]);
  });
});
