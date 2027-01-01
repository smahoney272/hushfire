import type { FactValue, Prompt, SeatId } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useList } from "../shared/formats";

/** The label of the prompt each seat is offered to choose a Narrator (ADR 0041). */
export const ASK_NARRATOR = "ask-narrator";
/** The label of the Narrator's offer to swap the two, once a game. */
export const SWAP_NARRATORS = "swap-narrators";

const NARRATORS = ["narrator-1", "narrator-2"] as const;

/** Whom a seat asks, from its true facts, if the game plays two Narrators. */
export function asks(facts: FactValue[]): string | undefined {
  const value = facts.find((f) => f.fact === "asks")?.value;
  return value !== undefined && value !== "nothing" && "name" in value ? value.name : undefined;
}

/** Whether what the seat's abilities learn is false: it asks the lying Narrator. */
export function liedTo(facts: FactValue[]): boolean {
  const value = facts.find((f) => f.fact === "lied-to")?.value;
  return value !== undefined && value !== "nothing" && "yes-no" in value && value["yes-no"];
}

/** One seat in the rule: whom it asks, and whether that Narrator lies to it. */
export interface NarratorSeat {
  seat: SeatId;
  /** The player's name. */
  name: string;
  /** `narrator-1` or `narrator-2`. */
  asks: string;
  liedTo: boolean;
  /** The seat's prompt, which the Narrator answers for them. */
  prompt: Prompt;
}

interface NarratorsProps {
  seats: NarratorSeat[];
  /** Which of the two this person is, where two people play them. */
  you?: string | undefined;
  /** The Narrator's offer to swap the two, while the swap isn't spent. */
  swap?: Prompt | undefined;
  /** Words `narrator-1` or `narrator-2`, as the game names them. */
  narratorName: (narrator: string) => string;
  /** Has a seat ask the other Narrator, as its player said at the table. */
  onSwitch: (seat: NarratorSeat, narrator: string) => void;
  /** Swaps the two, once the Narrator has confirmed. */
  onSwap: (swap: Prompt) => void;
}

/**
 * Two Narrators, one who lies (ADR 0041): whom each player asks, and whether that one lies to
 * them, in words. The Narrator changes a player's choice as they say it at the table, and swaps the
 * two once a game, after confirming.
 */
export function Narrators({ seats, you, swap, narratorName, onSwitch, onSwap }: NarratorsProps) {
  const { t } = useTranslation();
  const list = useList();
  const yours = seats.filter((s) => s.asks === you).map((s) => s.name);
  const other = (narrator: string) => NARRATORS.find((n) => n !== narrator) ?? NARRATORS[0];
  return (
    <div className="board__narrators">
      {you === undefined ? null : (
        <p>
          <strong>
            {t("board.narrators.askYou", { count: yours.length, names: list(yours) })}
          </strong>
        </p>
      )}
      <ul className="board__narrator-seats">
        {seats.map((s) => (
          <li key={s.seat}>
            <span>
              {t(s.liedTo ? "board.narrators.liedTo" : "board.narrators.toldTruth", {
                name: s.name,
                narrator: narratorName(s.asks),
              })}
            </span>
            <Button onClick={() => onSwitch(s, other(s.asks))}>
              {t("board.narrators.switch", {
                name: s.name,
                narrator: narratorName(other(s.asks)),
              })}
            </Button>
          </li>
        ))}
      </ul>
      {swap ? <Swap onSwap={() => onSwap(swap)} /> : <p>{t("board.narrators.swapped")}</p>}
    </div>
  );
}

/** The swap, once a game: the Narrator confirms first, and focus follows the question. */
function Swap({ onSwap }: { onSwap: () => void }) {
  const { t } = useTranslation();
  const [asking, setAsking] = useState(false);
  const [asked, setAsked] = useState(false);
  const here = useRef<HTMLDivElement>(null);
  const heading = useId();
  useEffect(() => {
    if (asked) here.current?.querySelector("button")?.focus();
  }, [asking, asked]);
  const ask = (next: boolean) => {
    setAsking(next);
    setAsked(true);
  };
  return (
    <div ref={here} className="board__reveal">
      {asking ? (
        <div role="group" aria-labelledby={heading}>
          <p id={heading}>{t("board.narrators.swapSure")}</p>
          <Button
            onClick={() => {
              ask(false);
              onSwap();
            }}
          >
            {t("board.narrators.swapYes")}
          </Button>
          <Button onClick={() => ask(false)}>{t("board.narrators.swapNo")}</Button>
        </div>
      ) : (
        <Button onClick={() => ask(true)}>{t("board.narrators.swap")}</Button>
      )}
    </div>
  );
}
