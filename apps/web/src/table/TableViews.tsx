import type { SeatId } from "@hushfire/engine";
import { Button, FactionGlyph, Seat, useAnnounce, type SeatProps } from "@hushfire/ui";
import { factsOf } from "../game/library";
import { useContext, useId, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { photoOf } from "../shared/photoOf";
import { useNarrow } from "../shared/useNarrow";
import { nearestLiving, type TableModel, type TableSeat } from "./model";
import { CircleView } from "./CircleView";
import type { TableMarkers } from "./Markers";
import { Nearby } from "./Nearby";
import { Pinned } from "./Pinned";
import { FilmsInSeats, SeatedPeople } from "./seated";
import { SeatSheet } from "./SeatSheet";
import { ShapeView } from "./ShapeView";
import "./table.css";
import { useList } from "../shared/formats";

/** How the seats are laid out. The list is the circle's equal, not a fallback. `near` is only those around one seat. */
export type TableView = "shape" | "list" | "near";

/** Above this many seats the circle crowds, so the list comes first (table.md section 5). */
const CIRCLE_MOST = 15;

/** The list on narrow phones and at big tables, where names would crowd; the circle otherwise. */
export function initialView(seats: number): TableView {
  const narrow = window.matchMedia("(max-width: 399px)").matches;
  return narrow || seats > CIRCLE_MOST ? "list" : "shape";
}

interface TableViewsProps {
  model: TableModel;
  /** The game being played, which chooses the shape of its table. A circle if it isn't known. */
  game?: string | undefined;
  /** What sits in the middle of the circle, such as the phase. Said elsewhere on the screen too. */
  centre?: ReactNode;
  /** The seat selected at first. */
  selected?: SeatId | undefined;
  /** More about the selected seat, such as the Narrator's tools: under the seats, or in a sheet on a phone. */
  detail?: (seat: TableSeat) => ReactNode;
  /** Extra content for the bar beside the switch between views. */
  bar?: ReactNode;
  /** Whether it's out of sight for now, so nothing opens over whatever is. */
  quiet?: boolean;
  /** The level of the views' own headings, one below the screen's heading they sit under. */
  level?: 2 | 3;
  /** Moves a player to sit after another. With it, the circle's seats can be dragged. */
  onMove?: ((seat: SeatId, after: SeatId) => void) | undefined;
  /** Tokens to drag onto players in the circle, for the Narrator. */
  markers?: TableMarkers | undefined;
  /** The view to start on, where a screen needs its words in full at a glance. */
  initial?: TableView;
}

/**
 * The seats of one table model, as a circle or a list switched with one tap, with the players
 * around the selected seat. Both views show the same seats, statuses and selection.
 */
export function TableViews(props: TableViewsProps) {
  const {
    model,
    game,
    centre,
    selected: first,
    detail,
    bar,
    level = 2,
    initial,
    quiet = false,
    onMove,
    markers,
  } = props;
  const { t } = useTranslation();
  const announce = useAnnounce();
  const [view, setView] = useState<TableView>(() => initial ?? initialView(model.seats.length));
  const [selected, setSelected] = useState<SeatId | undefined>(first);
  const narrow = useNarrow();
  // On a phone, whoever is tapped opens over the seats, so nobody has to scroll to find them.
  const [opened, setOpened] = useState(false);
  const [pinned, setPinned] = useState<readonly SeatId[]>([]);
  const people = useContext(SeatedPeople);
  const films = useContext(FilmsInSeats);
  const shape = factsOf(game)?.table ?? "circle";
  const nameOf = (v: TableView) => t(`table.view.${v === "shape" ? shape : v}`);
  const chosen = model.seats.find((s) => s.seat === selected);
  const from = model.you === undefined ? "First" : "";

  const chooseView = (next: TableView) => {
    setView(next);
    announce(t("table.view.announce", { view: nameOf(next) }));
  };

  const select = (seat: TableSeat) => {
    if (narrow) {
      setSelected(seat.seat);
      setOpened(true);
      return;
    }
    if (seat.seat === selected) {
      setSelected(undefined);
      return;
    }
    setSelected(seat.seat);
    const { before, after } = nearestLiving(model.seats, seat.seat);
    announce(
      before && after
        ? t("table.around.announce", { name: seat.name, before: before.name, after: after.name })
        : t("table.around.announceAlone", { name: seat.name }),
    );
  };

  const shown = (seat: TableSeat) => {
    const person = people.find((p) => p.seat === seat.seat);
    const pronouns = seat.pronouns ?? person?.pronouns;
    const photo = photoOf(person?.photo);
    return {
      ...(pronouns ? { pronouns } : {}),
      ...(person?.picture ? { picture: person.picture } : {}),
      ...(photo ? { photo } : {}),
      film: films.get(seat.seat),
    };
  };

  const seatProps = (seat: TableSeat): SeatProps => ({
    name: seat.name,
    ...shown(seat),
    state: seat.state,
    status: seat.status,
    ...(seat.seat === model.you ? { youLabel: t("status.you") } : {}),
    ...(seat.faction
      ? {
          faction: {
            kind: seat.faction.kind,
            label: t(`faction.${seat.faction.kind}`),
            suspected: seat.faction.suspected,
          },
        }
      : {}),
    selected: seat.seat === selected,
    onSelect: () => select(seat),
  });

  const pin = (seat: TableSeat, on: boolean) => {
    setPinned((now) => (on ? [...now, seat.seat] : now.filter((s) => s !== seat.seat)));
    announce(t(on ? "table.pin.pinned" : "table.pin.unpinned", { name: seat.name }));
  };

  const sheet = narrow && opened;
  const more = chosen ? (
    <>
      <div className="board__buttons">
        <Button
          aria-pressed={pinned.includes(chosen.seat)}
          onClick={() => pin(chosen, !pinned.includes(chosen.seat))}
        >
          {t("table.pin.pin", { name: chosen.name })}
        </Button>
      </div>
      {detail?.(chosen)}
    </>
  ) : null;

  return (
    <div className="table__seats">
      <Pinned seats={model.seats.filter((s) => pinned.includes(s.seat))} seatProps={seatProps} />
      <div className="table__bar">
        {bar}
        <div className="table__views" role="group" aria-label={t("table.view.label")}>
          {(["shape", "list", "near"] as const).map((v) => (
            <button key={v} type="button" aria-pressed={view === v} onClick={() => chooseView(v)}>
              {nameOf(v)}
            </button>
          ))}
        </div>
      </div>
      <div className="table__body">
        <div className="table__main">
          {view === "shape" && shape !== "circle" ? (
            <ShapeView
              shape={shape}
              seats={model.seats}
              label={t(`table.listLabel${from}`)}
              centre={centre}
              seatProps={seatProps}
            />
          ) : view === "shape" ? (
            <CircleView
              seats={model.seats}
              label={t(`table.circleLabel${from}`)}
              centre={centre}
              seatProps={seatProps}
              onMove={onMove}
              markers={markers}
            />
          ) : view === "near" ? (
            <Nearby model={model} seatProps={seatProps} />
          ) : (
            <ol className="table__list" aria-label={t(`table.listLabel${from}`)}>
              {model.seats.map((seat, i) => (
                <li key={seat.seat} className="table__row hf-paper">
                  <span className="hf-count table__row-number" aria-hidden="true">
                    {i + 1}
                  </span>
                  <Seat layout="row" {...seatProps(seat)} />
                </li>
              ))}
            </ol>
          )}
          {sheet ? null : more}
        </div>
        {chosen && !sheet ? <Around seats={model.seats} seat={chosen} level={level} /> : null}
      </div>
      {chosen && sheet && !quiet ? (
        <SeatSheet
          key={chosen.seat}
          seat={{ ...chosen, ...shown(chosen) }}
          onClose={() => {
            setOpened(false);
            setSelected(first);
          }}
        >
          {more}
          <Around seats={model.seats} seat={chosen} level={3} />
        </SeatSheet>
      ) : null}
    </div>
  );
}

/** The players on each side of a seat, skipping the dead, as the focused strip shows them. */
function Around({
  seats,
  seat,
  level,
}: {
  seats: readonly TableSeat[];
  seat: TableSeat;
  level: 2 | 3;
}) {
  const { t } = useTranslation();
  const list = useList();
  const id = useId();
  const Heading = level === 2 ? "h2" : "h3";
  const { before, after, skipped } = nearestLiving(seats, seat.seat);
  const card = (s: TableSeat, caption: string) => (
    <div className="around__seat">
      <span className="around__token" aria-hidden="true">
        {s.name.slice(0, 1)}
      </span>
      <span className="around__name">{s.name}</span>
      <span className="hf-small around__caption">{caption}</span>
      {s.faction ? (
        <span className="hf-small around__faction" data-faction={s.faction.kind}>
          <FactionGlyph faction={s.faction.kind} size={12} />
          {s.faction.suspected ? "? " : ""}
          {t(`faction.${s.faction.kind}`)}
        </span>
      ) : null}
    </div>
  );
  return (
    <section className="around hf-paper" aria-labelledby={id}>
      <Heading id={id} className="hf-label around__title">
        {t("table.around.title", { name: seat.name })}
      </Heading>
      {before && after ? (
        <div className="around__row">
          {card(before, t("table.around.before"))}
          {card(seat, seat.status)}
          {card(after, t("table.around.after"))}
        </div>
      ) : (
        <p>{t("table.around.alone")}</p>
      )}
      {skipped.length > 0 ? (
        <p className="hf-small around__skipped">
          {t("table.around.skipped", {
            names: list(
              skipped.map((s) => `${s.name} (${t("status.dead")})`),
              "beside",
            ),
          })}
        </p>
      ) : null}
    </section>
  );
}
