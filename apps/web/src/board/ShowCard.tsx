import type { NarratorSeat, SeatId } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { RoleRules } from "../game/RoleRules";
import type { BoardTools } from "./NarratorBoard";

/** What to show, and to whom. */
export type Card =
  /** Everyone's role, passing the phone round to those who haven't confirmed theirs. */
  | { kind: "roles" }
  /** Some of what one player was told: positions in that list. */
  | { kind: "told"; seat: SeatId; items: number[] };

interface ShowCardProps {
  card: Card;
  seats: NarratorSeat[];
  tools: BoardTools;
  onClose: () => void;
}

/**
 * The whole screen as a card to turn towards one player. It starts covered, so nobody sees it on
 * the way. It shows what that player was told, true or not, and never the truth behind it.
 */
export function ShowCard({ card, seats, tools, onClose }: ShowCardProps) {
  const { t } = useTranslation();
  const { game, wording, seatName, act } = tools;
  const dialog = useRef<HTMLDialogElement>(null);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, []);

  const reading = seats.filter((s) => s.you.prompts.some((p) => p.label === "see-role"));
  const seat = card.kind === "roles" ? reading[0] : seats.find((s) => s.seat === card.seat);
  const finished = seat === undefined;
  useEffect(() => {
    if (finished) onClose();
  }, [finished, onClose]);
  if (!seat) return null;

  const name = seatName(seat.seat);
  const told =
    card.kind === "roles" ? seat.you.told : seat.you.told.filter((_, i) => card.items.includes(i));
  const found = told.find(
    ({ about, fact }) => fact === "role" && about !== "game" && about.seat === seat.seat,
  )?.value;
  const role = typeof found === "object" && "name" in found ? found.name : undefined;

  const done = () => {
    setOpen(false);
    const prompt = seat.you.prompts.find((p) => p.label === "see-role");
    if (card.kind === "roles" && prompt) {
      act({ answer: { prompt: prompt.id, forSeat: seat.seat, answer: "acknowledge" } });
    } else {
      onClose();
    }
  };

  return (
    <dialog
      ref={dialog}
      className="card"
      aria-labelledby="card-title"
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      {open ? (
        <>
          <h2 id="card-title" className="hf-label">
            {name}
          </h2>
          <div className="card__told">
            {told.map((item, i) => (
              <p key={i} className="hf-title">
                {wording.told(seat.seat, item)}
              </p>
            ))}
            {role !== undefined && game !== undefined ? (
              <RoleRules game={game} role={role} wording={wording} />
            ) : null}
          </div>
          <Button key={`done-${seat.seat}`} variant="primary" autoFocus onClick={done}>
            {t("board.card.done")}
          </Button>
        </>
      ) : (
        <>
          <h2 id="card-title" className="hf-title">
            {t("board.card.hand", { name })}
          </h2>
          <p className="hf-body-lg">{t("board.card.only", { name })}</p>
          <div className="board__buttons">
            <Button
              key={`open-${seat.seat}`}
              variant="primary"
              autoFocus
              onClick={() => setOpen(true)}
            >
              {t("board.card.open")}
            </Button>
            <Button onClick={onClose}>{t("board.card.back")}</Button>
          </div>
        </>
      )}
    </dialog>
  );
}
