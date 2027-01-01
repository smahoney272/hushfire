import type { Line, View } from "@hushfire/engine";
import { useParams, useRouterState, useSearch } from "@tanstack/react-router";
import { useEffect, useMemo, useSyncExternalStore } from "react";
import { useTranslation } from "react-i18next";
import { Countdown, type Clock } from "../../board/Countdown";
import { Reveal } from "../../board/Reveal";
import { trueNames } from "../../board/TruthNow";
import { useHeading, useTableWords, type TableWords } from "../../board/words";
import { usePacks } from "../../game/library";
import { useList } from "../../shared/formats";
import { CircleView } from "../../table/CircleView";
import { fromProjection } from "../../table/model";
import { SeatedPeople } from "../../table/seated";
import { photoOf } from "../../shared/photoOf";
import { useUpdating } from "../../shared/updating";
import { clockOf } from "../clock";
import { RoomConnection } from "../connection";
import { publicStatus } from "../publicStatus";
import type { Seated } from "../../table/seated";
import type { Marks } from "../generated/protocol";
import { Lately } from "./Lately";
import { overlayInSearch, partsIn, type OverlayPart } from "./parts";
import "../../board/board.css";
import "./overlay.css";

/**
 * What's at an overlay's address (ADR 0165): the public table on nothing at all, for a streaming program to lay over a
 * picture. It has nothing to press, and shows nothing while the room can't be watched.
 */
export function OverlayRoute() {
  const link = useParams({
    strict: false,
    select: (params: { link?: string }) => params.link ?? "",
  });
  const key = useRouterState({ select: ({ location }) => location.hash });
  const { show } = overlayInSearch(useSearch({ strict: false }));
  useEffect(() => {
    const root = document.documentElement;
    root.dataset.overlay = "";
    return () => {
      delete root.dataset.overlay;
    };
  }, []);
  return <Overlay key={`${link}#${key}`} link={link} secret={key} parts={partsIn(show)} />;
}

interface OverlayProps {
  link: string;
  secret: string;
  parts: readonly OverlayPart[];
}

function Overlay({ link, secret, parts }: OverlayProps) {
  const { t } = useTranslation();
  const connection = useMemo(() => new RoomConnection(link, { key: secret }, true), [link, secret]);
  const state = useSyncExternalStore(connection.subscribe, connection.state);
  const { game, table, watching, closed, outdated } = state;
  // Nobody's there to press anything.
  useUpdating(outdated === "screen");
  const pack = table?.room.pack;
  const { at } = usePacks(pack === undefined ? [] : [pack]);
  // The truth is only ever put on a stream late.
  const shown = watching?.shown;
  const late = shown !== undefined && "truth" in shown && shown.truth === "delayed";
  // A game with someone under 18 in it can't be broadcast, unless the safety settings let it be.
  const ready = watching?.streams && !closed && !outdated && at !== "failed" && at !== "fetching";
  return (
    <div className="overlay">
      <h1 className="hf-visually-hidden">{t("overlay.title")}</h1>
      {ready && game && table ? (
        <Shown
          view={game.view}
          lines={game.lines}
          marks={watching.marks}
          people={table.room.people}
          game={table.room.game}
          texts={game.texts}
          timer={clockOf(state)}
          parts={parts}
          truth={late ? game.view.narrator : undefined}
        />
      ) : null}
    </div>
  );
}

interface ShownProps {
  view: View;
  lines: readonly Line[];
  /** What whoever made the overlay points out. */
  marks: Marks | undefined;
  people: readonly (Seated & { name: string })[];
  game: string | undefined;
  texts: Parameters<typeof useTableWords>[2];
  timer: Clock | undefined;
  parts: readonly OverlayPart[];
  /** Who's really what, for someone who's shown it late. */
  truth: View["narrator"];
}

function Shown({ view, lines, marks, people, game, texts, timer, parts, truth }: ShownProps) {
  const { t } = useTranslation();
  const { table } = view;
  const names: string[] = [];
  for (const { seat, name } of people) names[seat] = name;
  const words = useTableWords(names, game, texts);
  const { wording, seatName } = words;
  const { heading, part } = useHeading(table, wording);
  const model = fromProjection(table, {
    name: seatName,
    status: (seat, state) =>
      [
        ...publicStatus(t, seat, state, table, words),
        ...trueNames(truth?.seats.find((one) => one.seat === seat.seat)?.facts ?? [], words),
      ].join(" · "),
  });
  const living = model.seats.filter((seat) => seat.state !== "dead").length;
  return (
    <SeatedPeople.Provider value={people}>
      {parts.includes("phase") ? (
        <section className="overlay__part hf-paper" aria-label={t("overlay.parts.phase")}>
          {part ? <p className="hf-label board__part">{part}</p> : null}
          <p className="hf-title">{heading}</p>
          {table.paused ? <p>{t("board.pause.on")}</p> : null}
          <Reveal reveal={view.reveal} words={words} game={game} />
        </section>
      ) : null}
      {parts.includes("news") ? <Lately lines={lines} words={words} /> : null}
      {parts.includes("time") && timer ? (
        <section className="overlay__part hf-paper" aria-label={t("overlay.parts.time")}>
          <Countdown timer={timer} label={wording.optional(`deadline-${timer.id}`)} />
        </section>
      ) : null}
      {parts.includes("votes") ? <Votes table={table} words={words} /> : null}
      {parts.includes("seats") ? (
        <section className="overlay__part hf-paper" aria-label={t("overlay.parts.seats")}>
          <CircleView
            seats={model.seats}
            label={t("overlay.parts.seats")}
            arrows={marks?.arrows}
            centre={
              <span className="circle__fire-text">
                {t("table.living", { alive: living, seats: model.seats.length })}
              </span>
            }
            seatProps={(seat) => {
              const person = people.find((one) => one.seat === seat.seat);
              const photo = photoOf(person?.photo);
              return {
                name: seat.name,
                state: seat.state,
                status: marks?.seats.includes(seat.seat)
                  ? `${t("overlay.pointed")} · ${seat.status}`
                  : seat.status,
                pointed: marks?.seats.includes(seat.seat) ?? false,
                still: true,
                ...(person?.pronouns ? { pronouns: person.pronouns } : {}),
                ...(person?.picture ? { picture: person.picture } : {}),
                ...(photo ? { photo } : {}),
              };
            }}
          />
          {marks && marks.arrows.length > 0 ? (
            <ul className="hf-visually-hidden">
              {marks.arrows.map(({ from, to }) => (
                <li key={`${from}-${to}`}>
                  {t("overlay.point.arrow", { from: seatName(from), to: seatName(to) })}
                </li>
              ))}
            </ul>
          ) : null}
        </section>
      ) : null}
    </SeatedPeople.Provider>
  );
}

/** The open vote: who it's on, and how it stands as far as everyone knows. */
function Votes({ table: { vote }, words }: { table: View["table"]; words: TableWords }) {
  const { t } = useTranslation();
  const list = useList();
  if (!vote?.open) return null;
  const { nominee, needed, ballots, voters, totals } = vote;
  const yes = totals.find(({ pick }) => pick === "yes")?.votes;
  const onPlayers = totals.flatMap(({ pick, votes }) =>
    typeof pick === "object" ? [{ votes, name: words.seatName(pick.seat) }] : [],
  );
  const most = Math.max(...onPlayers.map(({ votes }) => votes));
  const first = onPlayers.filter(({ votes }) => votes === most);
  return (
    <section className="overlay__part hf-paper" aria-label={t("overlay.parts.votes")}>
      {nominee === undefined ? null : (
        <p className="hf-heading">{t("overlay.voteOn", { name: words.seatName(nominee) })}</p>
      )}
      {nominee !== undefined && yes !== undefined ? (
        <p>
          {needed === undefined
            ? t("board.voting.yes", { count: yes })
            : t("board.voting.yesNeeded", { count: yes, needed })}
        </p>
      ) : null}
      {most > 0 ? (
        <p>
          {t(first.length > 1 ? "board.voting.level" : "board.voting.ahead", {
            names: list(first.map(({ name }) => name)),
            count: most,
          })}
        </p>
      ) : null}
      <p>{t("board.voting.cast", { cast: ballots.length, of: voters.length })}</p>
    </section>
  );
}
