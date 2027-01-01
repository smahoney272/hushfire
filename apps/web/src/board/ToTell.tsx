import type { NarratorSeat } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useRef } from "react";
import { useTranslation } from "react-i18next";
import type { BoardTools } from "./NarratorBoard";
import type { Due } from "./telling";

interface ToTellProps {
  due: Due[];
  seats: NarratorSeat[];
  tools: BoardTools;
  onDone: (due: Due) => void;
}

/**
 * What players have just been told, for the Narrator to give them. At a real table that's a
 * gesture or a card. Online their phones have it already, and the Narrator sees what they read.
 */
export function ToTell({ due, seats, tools, onDone }: ToTellProps) {
  const { t } = useTranslation();
  const { where, wording, seatName, show } = tools;
  const heading = useRef<HTMLHeadingElement>(null);
  const items = due.flatMap((d) => {
    const entry = seats.find((s) => s.seat === d.seat)?.told[d.item];
    return entry ? [{ ...d, entry }] : [];
  });
  if (items.length === 0) return null;
  // Whoever pressed Done carries on from here, or from the top of Now once the list is gone.
  const finish = (d: Due) => {
    onDone(d);
    const next = items.length > 1 ? heading.current : document.getElementById("board-now");
    next?.focus();
  };
  return (
    <section className="board__tell hf-paper" aria-labelledby="board-tell">
      <h3 id="board-tell" ref={heading} tabIndex={-1} className="hf-subheading">
        {t("board.tell.title")}
      </h3>
      <ul className="board__tell-list">
        {items.map(({ seat, item, entry }) => {
          const name = seatName(seat);
          const told = wording.told(seat, entry.told);
          const players = where(seat, item);
          return (
            <li key={`${seat}-${item}`}>
              <p className="hf-label">{name}</p>
              {players === "here" ? (
                <p className="hf-body-lg">{wording.gesture(seat, entry.told)}</p>
              ) : null}
              <p>
                {t(`board.tell.${players}`, { name, told })}
                {entry.correct ? null : <strong> {t("board.tell.untrue")}</strong>}
              </p>
              <div className="board__buttons">
                {players === "here" ? (
                  <Button onClick={() => show({ kind: "told", seat, items: [item] })}>
                    {t("board.tell.show", { name })}
                  </Button>
                ) : null}
                <Button
                  onClick={() => finish({ seat, item })}
                  aria-label={t("board.tell.doneLabel", { name })}
                >
                  {t("board.tell.done")}
                </Button>
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
