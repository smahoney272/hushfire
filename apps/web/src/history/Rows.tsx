import type { CSSProperties, ReactNode } from "react";

export interface RowData {
  key: string;
  what: ReactNode;
  /** The number, in words. */
  said: string;
  /** How full its bar is, from 0 to 1, if it has one. */
  share?: number | undefined;
}

/** A list with its numbers in words, each over a bar that draws it. */
export function Rows({ rows }: { rows: readonly RowData[] }) {
  return (
    <ul className="history__rows">
      {rows.map(({ key, what, said, share }) => (
        <li key={key}>
          <div className="history__what">{what}</div>
          <p>{said}</p>
          {share === undefined ? null : (
            <div className="history__bar" aria-hidden="true">
              <span style={{ "--share": `${share * 100}%` } as CSSProperties} />
            </div>
          )}
        </li>
      ))}
    </ul>
  );
}
