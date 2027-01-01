import type { Table } from "@hushfire/engine";
import type { Wording } from "../game/wording";
import "./tracks.css";

/** The longest track that's drawn as well as said. A longer one would only be harder to count. */
const longest = 12;

/** Where the game's tracks stand, such as missions passed. The words say all that the marks do. */
export function Tracks({ table: { tracks }, wording }: { table: Table; wording: Wording }) {
  if (!tracks?.length) return null;
  return (
    <ul className="tracks">
      {tracks.map(({ name, at, steps }) => {
        const end = steps.at(-1);
        return (
          <li key={name} className="tracks__track">
            <span>
              {wording.say({
                key: end === undefined ? "track-now-endless" : "track-now",
                details: { track: { name }, at: { number: at }, end: { number: end ?? 0 } },
              })}
            </span>
            {end !== undefined && end <= longest ? (
              <span className="tracks__marks" aria-hidden="true">
                {Array.from({ length: end }, (_, i) => (
                  <span
                    key={i}
                    className="tracks__mark"
                    data-reached={i < at || undefined}
                    data-step={steps.includes(i + 1) || undefined}
                  />
                ))}
              </span>
            ) : null}
          </li>
        );
      })}
    </ul>
  );
}
