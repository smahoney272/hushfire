import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { useTableWords } from "../../board/words";
import { renderInApp } from "../../test/render";
import type { Saying } from "../chat/chat";
import type { Notes } from "./notes";
import { ShareNotes } from "./ShareNotes";

const noted: Notes = {
  words: "Quiet\n night",
  seats: {
    1: { words: "Voted late", mark: { of: "role", name: "seer", sure: false } },
    2: { mark: { of: "team", name: "werewolves", sure: true } },
  },
};

function Sharing({ notes, send }: { notes: Notes; send: (words: string) => Promise<Saying> }) {
  const words = useTableWords(["Ana", "Ben", "Cai"], "werewolf");
  return <ShareNotes notes={notes} seats={[0, 1, 2]} words={words} offline={false} send={send} />;
}

const start = () => userEvent.click(screen.getByRole("button", { name: "Share my notes" }));
const send = () => userEvent.click(screen.getByRole("button", { name: "Send to the room" }));

describe("sharing notes once a game is over", () => {
  it("sends nothing until they've read them over", async () => {
    const said = vi.fn(() => Promise.resolve<Saying>("sent"));
    renderInApp(<Sharing notes={noted} send={said} />);
    await start();
    const box = screen.getByLabelText("Share your notes");
    expect(box).toHaveFocus();
    expect(box).toHaveValue(
      "Quiet night\nBen: I suspected Seer. Voted late\nCai: I was certain of The werewolves",
    );
    expect(said).not.toHaveBeenCalled();
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.clear(box);
    await userEvent.type(box, "I knew it");
    await send();
    expect(said).toHaveBeenCalledExactlyOnceWith("I knew it");
    expect(screen.getByText("Your notes are in the chat.")).toHaveFocus();
  });

  it("can be thought better of", async () => {
    const said = vi.fn(() => Promise.resolve<Saying>("sent"));
    renderInApp(<Sharing notes={noted} send={said} />);
    await start();
    await userEvent.click(screen.getByRole("button", { name: "Keep them private" }));
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(said).not.toHaveBeenCalled();
  });

  it("says why it wasn't sent, and keeps the words", async () => {
    renderInApp(<Sharing notes={noted} send={() => Promise.resolve("blocked-word")} />);
    await start();
    await send();
    expect(screen.getByRole("alert")).toHaveTextContent(/a word that isn't allowed here/);
    expect(screen.getByRole("textbox")).toHaveValue(
      "Quiet night\nBen: I suspected Seer. Voted late\nCai: I was certain of The werewolves",
    );
  });

  it("asks for less when there's too much", async () => {
    const said = vi.fn(() => Promise.resolve<Saying>("sent"));
    renderInApp(<Sharing notes={{ words: "x".repeat(501), seats: {} }} send={said} />);
    await start();
    await send();
    expect(screen.getByRole("alert")).toHaveTextContent(/That's too long/);
    expect(said).not.toHaveBeenCalled();
  });

  it("isn't offered with nothing written", () => {
    renderInApp(<Sharing notes={{ words: " ", seats: { 1: {} } }} send={vi.fn()} />);
    expect(screen.queryByRole("button")).toBeNull();
  });
});
