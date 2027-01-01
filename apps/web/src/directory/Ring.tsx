const FLAME =
  "M0-29C6-19 18-11 18 6 18 18 10 26 0 26S-18 18-18 6C-18-3-13-9-8-14-8-8-6-4-3-3-4-12-3-21 0-29Z";

/** How big the fire is: bigger the sooner the game starts. */
const fire = { soon: 1.35, today: 1, later: 0.75 } as const;

interface RingProps {
  seats: number;
  /** How many nobody has. */
  free: number;
  /** How long until it starts, in seconds. */
  left: number;
}

/** A game as chairs round a fire. The words beside it say everything it shows. */
export function Ring({ seats, free, left }: RingProps) {
  const size = fire[left < 60 * 60 ? "soon" : left < 12 * 60 * 60 ? "today" : "later"];
  // A big table's chairs are smaller, so they don't touch.
  const chair = Math.min(1, 15 / seats);
  return (
    <svg viewBox="-104 -114 208 214" className="directory__ring" aria-hidden="true">
      <circle className="directory__light" r={size * 52} />
      <path className="directory__logs" d="M-20 30 20 22M-20 22 20 30" />
      <path className="directory__flame" transform={`scale(${size})`} d={FLAME} />
      {Array.from({ length: seats }, (_, at) => {
        const angle = (at / seats) * Math.PI * 2 - Math.PI / 2;
        const [x, y] = [Math.cos(angle) * 84, Math.sin(angle) * 84];
        return (
          <g
            key={at}
            className="directory__chair"
            transform={`translate(${x.toFixed(1)} ${y.toFixed(1)}) scale(${chair.toFixed(2)})`}
          >
            <ellipse cy="-3" rx="10" ry="4" />
            <path d="M-7 0-9 10M7 0 9 10M-8 5H8" />
            {at < seats - free ? (
              <path
                className="directory__sitter"
                d="M-8-5C-8-14 8-14 8-5ZM-5-19a5 5 0 1 0 10 0 5 5 0 1 0-10 0"
              />
            ) : null}
          </g>
        );
      })}
    </svg>
  );
}
