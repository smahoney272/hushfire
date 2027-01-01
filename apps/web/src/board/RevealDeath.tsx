import type { FactValue } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

/**
 * Whether an ability hid this seat's death from the table: its `hidden-death` fact holds a record
 * until the death is revealed (ADR 0040).
 */
export function deathHidden(facts: FactValue[]): boolean {
  const value = facts.find((f) => f.fact === "hidden-death")?.value;
  return value !== undefined && value !== "nothing";
}

/**
 * Whether this player has died and nobody's been told, once the night that could still tell them is over
 * (ADR 0185). The table sees them alive until the Narrator says so.
 */
export function deathUntold(alive: boolean, seenAlive: boolean, night: boolean): boolean {
  return !alive && seenAlive && !night;
}

interface RevealDeathProps {
  /** The player's name. */
  name: string;
  /** Tells the table, once the Narrator has confirmed. */
  onReveal: () => void;
}

/**
 * Tells the table of a death that was kept from it. Everyone learns it at once, so the Narrator confirms
 * first, and going back a step is the only way to take it back.
 */
export function RevealDeath({ name, onReveal }: RevealDeathProps) {
  const { t } = useTranslation();
  const [asking, setAsking] = useState(false);
  const [asked, setAsked] = useState(false);
  const here = useRef<HTMLDivElement>(null);
  const heading = useId();
  // Focus follows the question: onto its answer, and back to the button if the Narrator keeps
  // the death hidden.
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
          <p id={heading}>{t("board.fix.revealSure", { name })}</p>
          <Button
            onClick={() => {
              ask(false);
              onReveal();
            }}
          >
            {t("board.fix.revealYes")}
          </Button>
          <Button onClick={() => ask(false)}>{t("board.fix.revealNo")}</Button>
        </div>
      ) : (
        <Button onClick={() => ask(true)}>{t("board.fix.reveal", { name })}</Button>
      )}
    </div>
  );
}
