import type { SeatId } from "@hushfire/engine";
import { useRef, useState, type PointerEvent, type RefObject } from "react";
import { useTranslation } from "react-i18next";
import { isDrag, seatUnder, type Point } from "./dragging";

/** Tokens the Narrator puts on players and takes off them, each for a state such as silenced (ADR 0081). */
export interface TableMarkers {
  /** Every one there is. */
  all: readonly { id: string; name: string }[];
  /** Those a player has. */
  on: (seat: SeatId) => readonly string[];
  change: (seat: SeatId, id: string, on: boolean) => void;
}

interface MarkerProps {
  id: string;
  markers: TableMarkers;
  /** Whose it is, or nobody's, in the tray. */
  seat?: SeatId;
  /** What holds the seats it can be dropped on. */
  circle: RefObject<HTMLElement | null>;
}

/**
 * One token. It's for a mouse or a finger alone, so a screen reader isn't told of it: a player's states are in
 * the words beside their name, and choosing them has the same as tick boxes.
 */
function Marker({ id, markers, seat, circle }: MarkerProps) {
  const from = useRef<Point>(undefined);
  const [by, setBy] = useState<Point>();
  const name = markers.all.find((marker) => marker.id === id)?.name;
  const stop = () => {
    from.current = undefined;
    setBy(undefined);
  };
  const drop = (at: Point) => {
    const seats = [...(circle.current?.querySelectorAll<HTMLElement>("[data-seat]") ?? [])];
    const boxes = seats.map((el) => ({
      seat: Number(el.dataset.seat),
      box: el.getBoundingClientRect(),
    }));
    const to = seatUnder(at, boxes);
    if (to === seat) return;
    if (seat !== undefined) markers.change(seat, id, false);
    if (to !== undefined && !markers.on(to).includes(id)) markers.change(to, id, true);
  };
  return (
    <span
      className="marker"
      aria-hidden="true"
      data-marker={id}
      data-moving={by ? "" : undefined}
      style={by ? { translate: `${by.x}px ${by.y}px` } : undefined}
      onPointerDown={(event: PointerEvent) => {
        // The seat under it stays where it is.
        event.stopPropagation();
        if (!event.isPrimary || event.button !== 0) return;
        from.current = { x: event.clientX, y: event.clientY };
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      onPointerMove={(event) => {
        const start = from.current;
        const at = { x: event.clientX, y: event.clientY };
        if (start && (by || isDrag(start, at))) setBy({ x: at.x - start.x, y: at.y - start.y });
      }}
      onPointerUp={(event) => {
        if (by) drop({ x: event.clientX, y: event.clientY });
        stop();
      }}
      onPointerCancel={stop}
    >
      {name}
    </span>
  );
}

/** The tokens a player has, beside their seat. */
export function MarkersOn({ seat, markers, circle }: Omit<Required<MarkerProps>, "id">) {
  const on = markers.on(seat);
  return on.length > 0 ? (
    <span className="circle__markers">
      {on.map((id) => (
        <Marker key={id} id={id} seat={seat} markers={markers} circle={circle} />
      ))}
    </span>
  ) : null;
}

/** One of each token, to drag onto players. */
export function MarkerTray({ markers, circle }: Pick<MarkerProps, "markers" | "circle">) {
  const { t } = useTranslation();
  return (
    <div className="marker-tray">
      {markers.all.map(({ id }) => (
        <Marker key={id} id={id} markers={markers} circle={circle} />
      ))}
      <p className="hf-small board__muted">{t("table.markers")}</p>
    </div>
  );
}
