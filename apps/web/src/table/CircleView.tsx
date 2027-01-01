import type { SeatId } from "@hushfire/engine";
import { Mark, Seat, type SeatProps } from "@hushfire/ui";
import {
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type PointerEvent,
  type ReactNode,
} from "react";
import { useTranslation } from "react-i18next";
import { dropAfter, gapAt, isDrag, type Point } from "./dragging";
import { MarkersOn, MarkerTray, type TableMarkers } from "./Markers";
import type { TableSeat } from "./model";

interface CircleViewProps {
  seats: readonly TableSeat[];
  label: string;
  centre: ReactNode;
  seatProps: (seat: TableSeat) => SeatProps;
  /** Moves a player to sit after another. Where they're chosen, there's a way to do it without dragging. */
  onMove?: ((seat: SeatId, after: SeatId) => void) | undefined;
  /** Arrows between seats. Whoever draws them says what they are in words. */
  arrows?: readonly { from: SeatId; to: SeatId }[] | undefined;
  /** Tokens to drag onto players, for the Narrator. */
  markers?: TableMarkers | undefined;
}

/** A place on the circle, clockwise from the top, as shares of the way round. */
function placeAt(share: number): CSSProperties {
  const angle = 2 * Math.PI * share - Math.PI / 2;
  return {
    "--x": `${50 + 41 * Math.cos(angle)}%`,
    "--y": `${50 + 41 * Math.sin(angle)}%`,
  } as CSSProperties;
}

/** How far from a seat's middle its arrows stop, and how long their heads are. The circle is 100 across. */
const gap = 11;
const head = 4;

/** Arrows drawn across the circle, each under the seats it joins. */
function Arrows({
  arrows,
  order,
}: {
  arrows: readonly { from: SeatId; to: SeatId }[];
  order: readonly SeatId[];
}) {
  const at = (seat: SeatId): Point | undefined => {
    const place = order.indexOf(seat);
    if (place < 0) return undefined;
    const angle = 2 * Math.PI * (place / order.length) - Math.PI / 2;
    return { x: 50 + 41 * Math.cos(angle), y: 50 + 41 * Math.sin(angle) };
  };
  return (
    <svg className="circle__arrows" viewBox="0 0 100 100" aria-hidden="true">
      {arrows.map(({ from, to }) => {
        const [start, end] = [at(from), at(to)];
        if (!start || !end) return null;
        const far = Math.hypot(end.x - start.x, end.y - start.y);
        const along = { x: (end.x - start.x) / far, y: (end.y - start.y) / far };
        const point = (back: number, aside = 0) =>
          `${end.x - along.x * back - along.y * aside},${end.y - along.y * back + along.x * aside}`;
        // Seats that sit close together leave less room to stop short in.
        const short = Math.min(gap, far / 4);
        const first = `${start.x + along.x * short},${start.y + along.y * short}`;
        return (
          <g key={`${from}-${to}`}>
            <polyline points={`${first} ${point(short + head)}`} />
            <polygon
              points={`${point(short)} ${point(short + head, head / 2)} ${point(short + head, -head / 2)}`}
            />
          </g>
        );
      })}
    </svg>
  );
}

/** A seat being dragged: how far, and the gap it's over. */
interface Dragged {
  seat: SeatId;
  by: Point;
  gap: number;
}

/** The seats round a circle. The first one (yours, if you have one) sits at the top; the rest follow clockwise. */
export function CircleView(props: CircleViewProps) {
  const { seats, label, centre, seatProps, onMove, markers, arrows = [] } = props;
  const { t } = useTranslation();
  const circle = useRef<HTMLDivElement>(null);
  const from = useRef<Point & { seat: SeatId }>(undefined);
  // The press that ends a drag isn't a tap on the seat.
  const dropped = useRef(false);
  const [dragged, setDragged] = useState<Dragged>();
  const positions = useMemo(() => seats.map((_, i) => placeAt(i / seats.length)), [seats]);
  const order = seats.map(({ seat }) => seat);
  const after = dragged && dropAfter(order, dragged.seat, dragged.gap);

  const stop = () => {
    from.current = undefined;
    setDragged(undefined);
  };
  const press = (seat: SeatId) => (event: PointerEvent) => {
    dropped.current = false;
    if (event.isPrimary && event.button === 0)
      from.current = { seat, x: event.clientX, y: event.clientY };
  };
  // The whole circle follows the pointer, since a quick one is off the seat before it has been seen to move.
  const follow = {
    onPointerMove: (event: PointerEvent) => {
      const start = from.current;
      const box = circle.current?.getBoundingClientRect();
      if (!start || !box) return;
      // It was let go somewhere else.
      if (event.buttons === 0) {
        stop();
        return;
      }
      const at = { x: event.clientX, y: event.clientY };
      if (!dragged && !isDrag(start, at)) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      const middle = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
      const by = { x: at.x - start.x, y: at.y - start.y };
      setDragged({ seat: start.seat, by, gap: gapAt(at, middle, seats.length) });
    },
    onPointerUp: () => {
      dropped.current = dragged !== undefined;
      // The click comes at once, if it comes at all. The next one counts.
      setTimeout(() => (dropped.current = false));
      if (dragged && after !== undefined) onMove?.(dragged.seat, after);
      stop();
    },
    onPointerCancel: stop,
    onClickCapture: (event: { stopPropagation: () => void }) => {
      if (dropped.current) event.stopPropagation();
    },
  };

  return (
    <>
      <div className="circle" ref={circle} {...(onMove ? follow : {})}>
        <div className="circle__fire" aria-hidden="true">
          <Mark size={44} />
          {centre}
        </div>
        {arrows.length > 0 ? <Arrows arrows={arrows} order={order} /> : null}
        {dragged && after !== undefined ? (
          <span
            className="circle__gap"
            aria-hidden="true"
            style={placeAt((dragged.gap + 0.5) / seats.length)}
          />
        ) : null}
        <ol className="circle__seats" aria-label={label}>
          {seats.map((seat, i) => {
            const moving = dragged?.seat === seat.seat ? dragged.by : undefined;
            return (
              <li
                key={seat.seat}
                className="circle__seat"
                data-seat={seat.seat}
                data-movable={onMove ? "" : undefined}
                data-moving={moving ? "" : undefined}
                style={{
                  ...positions[i],
                  ...(moving ? { translate: `${moving.x}px ${moving.y}px` } : {}),
                }}
                onPointerDown={onMove ? press(seat.seat) : undefined}
              >
                <Seat layout="circle" {...seatProps(seat)} />
                {markers ? <MarkersOn seat={seat.seat} markers={markers} circle={circle} /> : null}
              </li>
            );
          })}
        </ol>
      </div>
      {markers && markers.all.length > 0 ? <MarkerTray markers={markers} circle={circle} /> : null}
      {onMove ? <p className="hf-small board__muted">{t("table.drag")}</p> : null}
    </>
  );
}
