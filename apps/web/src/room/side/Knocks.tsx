import type { SeatId } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SideAsk, SideRoom } from "../generated/protocol";
import { AnsweredDoor, Door, type Answered } from "./Door";

interface KnocksProps {
  room: SideRoom;
  seatName: (seat: SeatId) => string;
  go: (ask: SideAsk) => void;
}

/** Whoever is knocking at the side room this person is in, and what they can say to them. */
export function Knocks({ room: { seats, knocks = [] }, seatName, go }: KnocksProps) {
  const { t } = useTranslation();
  const [answered, setAnswered] = useState<{ seat: SeatId; how: Answered }[]>([]);
  const waiting = JSON.stringify(knocks.map(({ seat }) => seat));
  const before = useRef<SeatId[]>([]);
  const inside = useRef(seats);
  useLayoutEffect(() => {
    inside.current = seats;
  });
  // Their door stays a moment after they've gone in, or gone.
  useLayoutEffect(() => {
    const now = JSON.parse(waiting) as SeatId[];
    const gone = before.current.filter((seat) => !now.includes(seat));
    before.current = now;
    if (gone.length === 0) return;
    setAnswered((some) => [
      ...some.filter(({ seat }) => !gone.includes(seat)),
      ...gone.map((seat) => ({
        seat,
        how: inside.current.includes(seat) ? ("in" as const) : ("away" as const),
      })),
    ]);
  }, [waiting]);
  return (
    <>
      {knocks.map(({ seat, waiting }) => {
        const name = seatName(seat);
        return (
          <div
            key={seat}
            className="side__knock"
            role="group"
            aria-label={t("side.knocking", { name })}
          >
            <Door waiting={waiting} />
            <div className="side__visitor">
              <p>{t(waiting ? "side.stillKnocking" : "side.knocking", { name })}</p>
              <div className="board__buttons">
                <Button
                  variant="primary"
                  onClick={() => go({ answer: { seat, answer: "let-in" } })}
                >
                  {t("side.letIn", { name })}
                </Button>
                {waiting ? null : (
                  <Button onClick={() => go({ answer: { seat, answer: "wait" } })}>
                    {t("side.wait")}
                  </Button>
                )}
                <Button onClick={() => go({ answer: { seat, answer: "turn-away" } })}>
                  {t("side.turnAway")}
                </Button>
              </div>
            </div>
          </div>
        );
      })}
      {answered.map(({ seat, how }) => (
        <AnsweredDoor
          key={`${seat}-${how}`}
          how={how}
          onDone={() => setAnswered((some) => some.filter((each) => each.seat !== seat))}
        />
      ))}
    </>
  );
}
