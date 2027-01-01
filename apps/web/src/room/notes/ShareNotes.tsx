import type { SeatId } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TableWords } from "../../board/words";
import type { SayRefused } from "../generated/protocol";
import { MOST_LETTERS, MOST_LINES, type Saying } from "../chat/chat";
import type { Notes } from "./notes";

interface ShareNotesProps {
  notes: Notes;
  /** The seats, in the order they sit. */
  seats: readonly SeatId[];
  words: TableWords;
  offline: boolean;
  /** Writes in the room's own channel. */
  send: (words: string) => Promise<Saying>;
}

/** Takes someone straight to what has just appeared. It's the same function each time, so it runs once. */
const goTo = (element: HTMLElement | null) => element?.focus();

/**
 * Once a game is over, a way to show the room what this player wrote. It goes as a chat message, after they've
 * read it over, so it's checked and can be reported like any other.
 */
export function ShareNotes({ notes, seats, words, offline, send }: ShareNotesProps) {
  const { t } = useTranslation();
  const id = useId();
  const [draft, setDraft] = useState<string>();
  const [problem, setProblem] = useState<SayRefused>();
  const [state, setState] = useState<"writing" | "sending" | "sent">("writing");
  const written = lines();
  if (state === "sent")
    return (
      <p ref={goTo} tabIndex={-1} role="status">
        {t("notes.share.sent")}
      </p>
    );
  if (draft === undefined)
    return written.length === 0 ? null : (
      <div className="board__buttons">
        <Button onClick={() => setDraft(written.join(written.length > MOST_LINES ? " " : "\n"))}>
          {t("notes.share.start")}
        </Button>
      </div>
    );
  const submit = async () => {
    if (state === "sending" || offline) return;
    if (draft.trim() === "" || draft.length > MOST_LETTERS) {
      setProblem(draft.trim() === "" ? "no-words" : "too-long");
      return;
    }
    setState("sending");
    const outcome = await send(draft);
    setProblem(outcome === "sent" ? undefined : outcome);
    setState(outcome === "sent" ? "sent" : "writing");
  };
  return (
    <form
      className="board__section"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <h2 className="hf-subheading">
        <label htmlFor={`${id}-words`}>{t("notes.share.title")}</label>
      </h2>
      <p id={`${id}-help`} className="hf-small board__muted">
        {t("notes.share.help", { count: MOST_LETTERS })}
      </p>
      <textarea
        ref={goTo}
        id={`${id}-words`}
        className="notes__game"
        rows={6}
        value={draft}
        aria-invalid={problem !== undefined}
        aria-describedby={problem ? `${id}-help ${id}-problem` : `${id}-help`}
        onChange={({ target }) => setDraft(target.value)}
      />
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`chat.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary" aria-disabled={state === "sending" || offline}>
          {t("notes.share.send")}
        </Button>
        <Button onClick={() => setDraft(undefined)}>{t("notes.share.cancel")}</Button>
      </div>
    </form>
  );

  /** What they wrote, a line for the game and one for each player they wrote about. */
  function lines(): string[] {
    const game = tidy(notes.words);
    const about = seats.flatMap((seat) => {
      const { mark, words: said } = notes.seats[seat] ?? {};
      const what = mark && words.wording.name(mark.of, mark.name);
      const thought = mark && t(mark.sure ? "notes.share.sure" : "notes.share.suspected", { what });
      const all = [thought, tidy(said)].filter(Boolean).join(". ");
      return all === "" ? [] : [t("notes.share.about", { name: words.seatName(seat), said: all })];
    });
    return game === "" ? about : [game, ...about];
  }
}

const tidy = (words = "") => words.replace(/\s+/g, " ").trim();
