import { useLayoutEffect, useRef, type RefObject } from "react";
import { useTranslation } from "react-i18next";
import { useMoment } from "../../settings/useMoment";
import "./door.css";

/** What became of whoever knocked: they came in, or they went away. */
export type Answered = "in" | "away";

const out = "cubic-bezier(0.2, 0.8, 0.2, 1)";
/** When each rap lands, in milliseconds. */
const raps = [0, 210, 520] as const;

/** A paper door with the light of the room behind it. It's told in words beside it. */
function Drawing({
  door,
  waiting,
  answered,
}: {
  door: RefObject<HTMLDivElement | null>;
  waiting: boolean;
  answered?: Answered;
}) {
  const { t } = useTranslation();
  return (
    <div className="door" ref={door} aria-hidden="true" data-answered={answered}>
      <div className="door__frame">
        <svg className="door__visitor" viewBox="0 0 58 84">
          <circle cx="29" cy="18" r="15" />
          <path d="M4 84C4 52 14 38 29 38S54 52 54 84Z" />
        </svg>
        <div className="door__leaf" />
        {raps.map((at) => (
          <i key={at} className="door__rap" />
        ))}
        {waiting ? <span className="door__tag">{t("side.wait")}</span> : null}
      </div>
      <div className="door__sill" />
    </div>
  );
}

/** The door someone is knocking at. Three raps shake it, and a tag hangs on it once they're asked to wait. */
export function Door({ waiting }: { waiting: boolean }) {
  const door = useRef<HTMLDivElement>(null);
  const play = useMoment();
  const was = useRef<boolean>(undefined);
  useLayoutEffect(() => {
    const first = was.current === undefined;
    const tagged = waiting && was.current === false;
    was.current = waiting;
    if (!first && !tagged) return undefined;
    return play((move) => {
      if (tagged) {
        move(
          door.current?.querySelector(".door__tag"),
          { transform: ["rotate(24deg)", "rotate(-14deg)", "rotate(7deg)", "none"] },
          { duration: 800, easing: "ease-out" },
        );
        return;
      }
      const rings = door.current?.querySelectorAll(".door__rap");
      raps.forEach((delay, n) => {
        move(
          door.current?.querySelector(".door__leaf"),
          { transform: ["none", "translateX(-3px) rotate(-0.8deg)", "translateX(1px)", "none"] },
          { duration: 170, delay, fill: "none" },
          null,
        );
        move(
          rings?.[n],
          { opacity: [0.9, 0], transform: ["scale(0.3)", "scale(2)"] },
          { duration: 420, delay, easing: out, fill: "none" },
          null,
        );
      });
      move(
        door.current?.querySelector(".door__sill"),
        { opacity: [0, 1], scale: ["0.2 1", "1 1"] },
        { duration: 500 },
      );
    });
  }, [play, waiting]);
  return <Drawing door={door} waiting={waiting} />;
}

/** The door just after an answer: it swings open, or the light under it goes out. Then it's gone. */
export function AnsweredDoor({ how, onDone }: { how: Answered; onDone: () => void }) {
  const door = useRef<HTMLDivElement>(null);
  const play = useMoment();
  const done = useRef(onDone);
  useLayoutEffect(() => {
    done.current = onDone;
  });
  useLayoutEffect(
    () =>
      play(
        (move) => {
          if (how === "in") {
            move(
              door.current?.querySelector(".door__leaf"),
              { transform: ["none", "rotateY(-86deg)", "rotateY(-78deg)"] },
              { duration: 800, easing: out },
              null,
            );
            move(
              door.current,
              { opacity: [1, 0] },
              { duration: 300, delay: 1000 },
              { opacity: [1, 0] },
            );
          } else {
            move(door.current, { opacity: [1, 0] }, { duration: 500 }, { opacity: [1, 0] });
          }
        },
        () => done.current(),
      ),
    [how, play],
  );
  return <Drawing door={door} waiting={false} answered={how} />;
}
