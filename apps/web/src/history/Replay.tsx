import type { Moment, SeatId } from "@hushfire/engine";
import { Button, useAnnounce } from "@hushfire/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Tracks } from "../board/Tracks";
import { useToldTruth } from "../board/useToldTruth";
import { useHeading, type TableWords } from "../board/words";
import { publicStatus } from "../room/publicStatus";
import { fromProjection } from "../table/model";
import { TableViews } from "../table/TableViews";
import { knownOf, momentsFor, standingAt, type Side } from "./steps";

interface ReplayProps {
  moments: Moment[];
  /** Everyone who had a seat, those who left included. */
  seats: SeatId[];
  words: TableWords;
  game: string;
}

/** Steps through a game, seeing it as the table did, as one player did, or as it really was (ADR 0153). */
export function Replay({ moments, seats, words, game }: ReplayProps) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const id = useId();
  const title = useRef<HTMLHeadingElement>(null);
  const [side, setSide] = useState<Side>("table");
  const [moment, setMoment] = useState(0);
  const truly = useToldTruth(words);
  const { wording, seatName } = words;
  // It opens where a button was, so whoever pressed it starts here.
  useEffect(() => title.current?.focus(), []);

  const steps = momentsFor(moments, side);
  // Another side may have nothing at this moment, so it's the last thing they saw before it.
  const step = Math.max(
    0,
    steps.findLastIndex((at) => at <= moment),
  );
  const at = steps[step] ?? 0;
  const standing = standingAt(moments, at, side);

  /** What happened at a moment, as whoever's side it is knew it. */
  const happened = (which: number): string[] => {
    const now = moments[which];
    if (!now) return [];
    const to = (seat: SeatId, said: string) =>
      `${t("board.story.to", { names: seatName(seat) })} ${said}`;
    return [
      ...now.lines.map(({ text }) => wording.say(text)),
      ...now.told.flatMap(({ seat, what }) =>
        side === "truth"
          ? [to(seat, truly(seat, what))]
          : seat === side
            ? [wording.told(seat, what.told)]
            : [],
      ),
      ...(side === "truth"
        ? now.did.map(({ seat, what }) =>
            t("recap.replay.did", { name: seatName(seat), what: wording.say(what) }),
          )
        : []),
    ];
  };
  const news = happened(at);
  const quiet = t("recap.replay.quiet");
  const go = (to: number) => {
    const next = steps[to];
    if (next === undefined) return;
    setMoment(next);
    const said = happened(next);
    announce(said.length > 0 ? said.join(" ") : quiet);
  };
  const sides: [string, string][] = [
    ["table", t("recap.replay.side.table")],
    ["truth", t("recap.replay.side.truth")],
    ...seats.map((seat): [string, string] => [String(seat), seatName(seat)]),
  ];

  return (
    <section className="spaces__part" aria-labelledby={`${id}-title`}>
      <h2 ref={title} id={`${id}-title`} className="hf-heading" tabIndex={-1}>
        {t("recap.replay.title")}
      </h2>
      <div className="board__field history__narrow">
        <label htmlFor={`${id}-side`}>{t("recap.replay.side.label")}</label>
        <select
          id={`${id}-side`}
          value={String(side)}
          onChange={({ target: { value } }) =>
            setSide(value === "table" || value === "truth" ? value : Number(value))
          }
        >
          {sides.map(([value, name]) => (
            <option key={value} value={value}>
              {name}
            </option>
          ))}
        </select>
      </div>
      <div className="history__steps">
        <Button aria-disabled={step === 0} onClick={() => go(step - 1)}>
          {t("recap.replay.back")}
        </Button>
        <input
          type="range"
          min={1}
          max={steps.length}
          value={step + 1}
          aria-label={t("recap.replay.step")}
          aria-valuetext={t("recap.replay.at", { step: step + 1, of: steps.length })}
          onChange={({ target }) => setMoment(steps[Number(target.value) - 1] ?? 0)}
        />
        <Button
          variant="primary"
          aria-disabled={step === steps.length - 1}
          onClick={() => go(step + 1)}
        >
          {t("recap.replay.next")}
        </Button>
      </div>
      {standing.table ? (
        <Then
          standing={{ ...standing, table: standing.table }}
          side={side}
          words={words}
          game={game}
          count={t("recap.replay.at", { step: step + 1, of: steps.length })}
          news={news.length > 0 ? news : [quiet]}
        />
      ) : null}
    </section>
  );
}

interface ThenProps {
  standing: ReturnType<typeof standingAt> & { table: NonNullable<Moment["table"]> };
  side: Side;
  words: TableWords;
  game: string;
  count: string;
  news: string[];
}

/** The table as it was then, under what had just happened. */
function Then({ standing, side, words, game, count, news }: ThenProps) {
  const { t } = useTranslation();
  const { table, truth } = standing;
  const { wording, seatName } = words;
  const { heading, part } = useHeading(table, wording);
  const real = side === "truth" ? truth : undefined;
  // Nobody's seat is "you", whoever's side it is: whoever is looking may have had another. The seats stay put too.
  const model = fromProjection(table, {
    name: seatName,
    ...(real
      ? { alive: (seat: SeatId) => real.find((one) => one.seat === seat)?.alive ?? true }
      : {}),
    status: (seat, state) =>
      [
        ...publicStatus(t, { ...seat, alive: state !== "dead" }, state, table, words),
        ...knownOf(standing, seat.seat, side).flatMap(({ fact, value }) =>
          typeof value === "object" && "name" in value ? [wording.name(fact, value.name)] : [],
        ),
      ]
        // What the table was told may be what they knew already.
        .filter((said, i, all) => all.indexOf(said) === i)
        .join(" · "),
  });
  const living = model.seats.filter(({ state }) => state !== "dead").length;
  return (
    <>
      <p className="hf-small board__muted">{count}</p>
      <h3 className="hf-subheading">{part ? `${part}: ${heading}` : heading}</h3>
      <ul className="history__news">
        {news.map((said, i) => (
          <li key={i}>{said}</li>
        ))}
      </ul>
      <Tracks table={table} wording={wording} />
      <TableViews
        model={model}
        game={game}
        level={3}
        centre={
          <span className="circle__fire-text">
            {t("table.living", { alive: living, seats: model.seats.length })}
          </span>
        }
      />
    </>
  );
}
