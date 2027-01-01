import type { Answer, Detail, Line, Prompt, SeatId } from "@hushfire/engine";
import { PromptControl, type PromptWords } from "@hushfire/ui";
import { useTranslation } from "react-i18next";
import type { BoardTools } from "./NarratorBoard";
import { QuickNote } from "./QuickNote";

/** The label of the prompt to write a note about a player. */
export const NOTE_ABOUT = "note-about";

const isSeat = (value: Detail | undefined, seat: SeatId) =>
  typeof value === "object" && "seat" in value && value.seat === seat;

interface NotesAboutProps {
  seat: SeatId;
  /** The Narrator's story, which the notes are in. */
  lines: readonly Line[];
  /** Everyone at the table. */
  seats: readonly SeatId[];
  /** The prompts to write one, for every player. */
  prompts: readonly Prompt[];
  tools: BoardTools;
  words: PromptWords;
  onAnswer: (prompt: Prompt, answer: Answer) => void;
}

/** The Narrator's notes about one player, such as who they seem to suspect. Only Narrators see them. */
export function NotesAbout(props: NotesAboutProps) {
  const { seat, seats, lines, prompts, tools, words, onAnswer } = props;
  const { t } = useTranslation();
  const { wording, seatName } = tools;
  const noted = lines.filter(
    ({ text }) => text.key === "noted-about" && isSeat(text.details.about, seat),
  );
  const write = prompts.find((p) => isSeat(p.wording.details.player, seat));
  if (noted.length === 0 && !write) return null;
  return (
    <div className="board__detail">
      <h3 className="hf-subheading">{t("board.players.notes")}</h3>
      {noted.length > 0 ? (
        <ul className="board__told">
          {noted.map(({ text }, i) => (
            <li key={i}>{wording.say(text)}</li>
          ))}
        </ul>
      ) : null}
      {write ? (
        <QuickNote
          others={seats
            .filter((other) => other !== seat)
            .map((other) => ({ seat: other, name: seatName(other) }))}
          onNote={(text) => onAnswer(write, { text })}
        />
      ) : null}
      {write ? (
        <PromptControl
          key={write.id}
          prompt={write}
          say={wording.say}
          seatName={seatName}
          words={words}
          onAnswer={(given) => onAnswer(write, given)}
        />
      ) : null}
    </div>
  );
}
