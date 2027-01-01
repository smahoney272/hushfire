import type { Answer, Prompt, SeatId } from "@hushfire/engine";
import { PromptControl, type PromptWords } from "@hushfire/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { BoardTools } from "./NarratorBoard";

/** A prompt in one seat's own section, for the Narrator to answer for them. */
export interface SeatPrompt {
  seat: SeatId;
  prompt: Prompt;
}

interface SeatPromptsProps {
  asked: SeatPrompt[];
  tools: BoardTools;
  words: PromptWords;
  onAnswer: (to: SeatPrompt, answer: Answer) => void;
}

const keyOf = ({ seat, prompt }: SeatPrompt) => `${seat} ${prompt.id}`;

/**
 * Answers for the players, one at a time: at night as they point, or going round the circle to
 * count a vote. After each answer it moves to the next player who hasn't one.
 */
export function SeatPrompts({ asked, tools, words, onAnswer }: SeatPromptsProps) {
  const { t } = useTranslation();
  const { wording, seatName } = tools;
  const [picked, setPicked] = useState<string>();
  // A group that chooses together is asked once.
  const each = asked.filter(
    (a, i) =>
      !a.prompt.together ||
      asked.findIndex(
        (b) => b.prompt.id === a.prompt.id && a.prompt.together?.seats.includes(b.seat),
      ) === i,
  );
  const now =
    each.find((a) => keyOf(a) === picked) ?? each.find((a) => a.prompt.current === undefined);
  const who = ({ seat, prompt }: SeatPrompt) =>
    wording.list((prompt.together?.seats ?? [seat]).map(seatName));

  return (
    <div className="board__asked">
      {each.length > 1 || !now ? (
        <ul className="board__who" aria-label={t("board.asked.label")}>
          {each.map((a) => (
            <li key={keyOf(a)}>
              <button
                type="button"
                className="hf-button hf-button--secondary board__who-button"
                aria-pressed={now !== undefined && keyOf(now) === keyOf(a)}
                onClick={() => setPicked(keyOf(a))}
              >
                <span>{who(a)}</span>
                <span className="hf-small">{said(a.prompt)}</span>
              </button>
            </li>
          ))}
        </ul>
      ) : null}
      {now ? (
        <div className="hf-paper board__ask">
          <p className="hf-label">{t("board.asked.for", { name: who(now) })}</p>
          <PromptControl
            key={keyOf(now)}
            prompt={now.prompt}
            say={wording.say}
            seatName={seatName}
            words={words}
            onAnswer={(answer) => {
              onAnswer(now, answer);
              setPicked(undefined);
            }}
          />
        </div>
      ) : (
        <p>{t("board.asked.done")}</p>
      )}
    </div>
  );

  function said({ current, pass, kind }: Prompt): string {
    if (current === undefined) return t("board.asked.waiting");
    if (current === "pass") return pass ? wording.say(pass) : t("board.asked.passed");
    if (current === "acknowledge") return t("board.asked.seen");
    if ("seats" in current) return wording.list(current.seats.map(seatName));
    if ("yes-no" in current) return current["yes-no"] ? words.yes : words.no;
    // Only the Narrator is asked to write (ADR 0025), so a seat's answer is never words.
    if ("text" in current) return current.text;
    if ("written" in current) return words.unavailable;
    const choices =
      typeof kind === "object" && "choose-options" in kind ? kind["choose-options"].choices : [];
    const chosen = choices.filter((choice) => current.options.includes(choice.id));
    return wording.list(chosen.map((choice) => wording.say(choice.wording)));
  }
}
