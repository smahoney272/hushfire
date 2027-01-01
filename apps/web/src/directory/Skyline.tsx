/** Where a window can be lit. */
const windows = [
  [212, 92],
  [486, 70],
  [742, 96],
  [930, 78],
  [1090, 100],
] as const;

/** Rooftops cut from paper, with a lit window for each game today. It says nothing the page doesn't. */
export function Skyline({ today }: { today: number }) {
  return (
    <svg viewBox="0 0 1200 150" className="directory__skyline" aria-hidden="true">
      <path
        className="directory__far"
        d="M0 150V96l60-34 60 34V78h70V54l44-26 44 26v40h90l50-38 50 38V66h60V40h14v26h70l56-40 56 40v34h110V72l48-30 48 30v22h80V60l52-32 52 32v30h86v60Z"
      />
      <path
        className="directory__near"
        d="M0 150v-26l84-10V96l60-36 60 36h50v26h130V84l118-44 118 44v36h70V98l70-40 70 40h40V84l60-34 60 34v36h40v-18l60-34 60 34v18h50v30Z"
      />
      {windows.map(([x, y], at) => (
        <rect
          key={x}
          className={at < today ? "directory__lit" : "directory__unlit"}
          x={x}
          y={y}
          width="16"
          height="22"
          rx="8"
        />
      ))}
    </svg>
  );
}
