import type {
  Detail,
  FactValue,
  Happened,
  Reveal as Went,
  SeatId,
  ToldTruth,
} from "@hushfire/engine";
import { factsOf } from "../game/library";
import { FactionGlyph, Mark, type FactionKind } from "@hushfire/ui";
import { useLayoutEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { usePhaseTime } from "./usePhaseTime";
import { useMoment } from "../settings/useMoment";
import { useToldTruth } from "./useToldTruth";
import type { TableWords } from "./words";
import "./moments.css";

const named = (value: Detail): string | undefined =>
  typeof value === "object" && "name" in value ? value.name : undefined;

/** The shapes of a game's sides, in its own order of teams. */
const sides: readonly FactionKind[] = ["town", "shadow", "wild"];

/**
 * Turns every token over in seat order when the game is revealed, then the fire flares. Someone who comes in
 * afterwards finds them turned.
 */
function useTurning(shown: boolean) {
  const section = useRef<HTMLElement>(null);
  const play = useMoment();
  const before = useRef(shown);
  useLayoutEffect(() => {
    const now = shown && !before.current;
    before.current = shown;
    if (!now) return undefined;
    return play((move) => {
      const easing = "cubic-bezier(0.2, 0.8, 0.2, 1)";
      const tokens = [...(section.current?.querySelectorAll(".reveal__token") ?? [])];
      tokens.forEach((token, at) => {
        const turn = { duration: 480, delay: at * 130, easing };
        const [name, side] = token.children;
        move(name, { transform: ["none", "rotateY(180deg)"] }, turn, null);
        const sideways = "rotateY(-60deg) scale(1.18)";
        move(side, { transform: ["rotateY(-180deg)", sideways, "none"] }, turn);
      });
      move(
        section.current?.querySelector(".reveal__fire"),
        { transform: ["none", "scale(1.7, 1.9)", "scale(0.92, 1.05)", "none"] },
        { duration: 800, delay: tokens.length * 130 + 350, easing },
        null,
      );
    });
  }, [play, shown]);
  return section;
}

/** Being told your own role and side, as they are, says nothing new. */
const plain = (seat: SeatId, { told, correct }: ToldTruth) =>
  correct &&
  told.about !== "game" &&
  told.about.seat === seat &&
  (told.fact === "role" || told.fact === "team");

/** How the game really went, for everyone, once it's over: who was what, and who was told what. */
export function Reveal({
  reveal,
  words,
  game,
}: {
  reveal: Went | undefined;
  words: TableWords;
  game?: string | undefined;
}) {
  const { t } = useTranslation();
  const section = useTurning(reveal !== undefined);
  const told = useToldTruth(words);
  const time = usePhaseTime(words);
  if (!reveal) return null;
  const { wording, seatName } = words;

  const teams = factsOf(game)?.teams ?? [];
  const sideOf = (known: FactValue[]) => {
    const team = known.find(({ fact }) => fact === "team");
    return sides[teams.indexOf((team && named(team.value)) ?? "")] ?? "wild";
  };
  const facts = (known: FactValue[]) =>
    known.flatMap(({ fact, value }) => {
      const name = named(value);
      return name === undefined ? [] : [wording.name(fact, name)];
    });

  const happened = (seat: SeatId, { when, what }: Happened) => {
    if (what === "returned") return t("board.reveal.returned");
    if ("told" in what) return told(seat, what.told);
    if ("became" in what) {
      const [name] = facts([what.became]);
      return t(what.became.fact === "role" ? "board.reveal.role" : "board.reveal.team", { name });
    }
    const { announced } = what.died;
    if (!announced) return t("board.reveal.diedUntold");
    return announced.phase === when.phase && announced.number === when.number
      ? t("board.reveal.died")
      : t("board.reveal.diedTold", { when: time(announced) });
  };

  return (
    <section ref={section} className="reveal" aria-labelledby="reveal">
      <div className="reveal__top">
        <span className="reveal__fire">
          <Mark size={32} />
        </span>
        <h2 id="reveal" className="hf-heading">
          {t("board.reveal.title")}
        </h2>
      </div>
      <ul className="reveal__seats">
        {reveal.seats.map(({ seat, facts: known, story, did = [] }) => {
          const worth = story.filter(
            ({ what }) => !(typeof what === "object" && "told" in what && plain(seat, what.told)),
          );
          return (
            <li key={seat} className="reveal__seat">
              <div className="reveal__who">
                {/* The words beside it say the same. */}
                <span className="reveal__token" aria-hidden="true">
                  <span className="reveal__face" data-initial={seatName(seat).slice(0, 1)} />
                  <span className="reveal__face" data-faction={sideOf(known)}>
                    <FactionGlyph faction={sideOf(known)} size={24} />
                  </span>
                </span>
                <div>
                  <h3 className="reveal__name">{seatName(seat)}</h3>
                  <p>{facts(known).join(" · ")}</p>
                </div>
              </div>
              {worth.length + did.length > 0 ? (
                <ol className="reveal__story">
                  {worth.map((item, i) => (
                    <li key={i}>
                      <span className="hf-small board__muted">{time(item.when)}</span>{" "}
                      {happened(seat, item)}
                    </li>
                  ))}
                  {did.map(({ when, what }, i) => (
                    <li key={`did-${i}`}>
                      <span className="hf-small board__muted">{time(when)}</span>{" "}
                      {wording.say(what)}
                    </li>
                  ))}
                </ol>
              ) : null}
            </li>
          );
        })}
      </ul>
      {reveal.putRight ? (
        <>
          <h3 className="hf-subheading">{t("board.reveal.putRight")}</h3>
          <ol className="reveal__story">
            {reveal.putRight.map(({ when, what }, i) => (
              <li key={i}>
                {when ? <span className="hf-small board__muted">{time(when)} </span> : null}
                {wording.say(what)}
              </li>
            ))}
          </ol>
        </>
      ) : null}
    </section>
  );
}
