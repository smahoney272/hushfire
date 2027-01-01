import type { Table } from "@hushfire/engine";
import type { Wording } from "../game/wording";

/** How many are ready to move on, where players can end the phase early. */
export function ReadySoFar({ table, wording }: { table: Table; wording: Wording }) {
  const { ready } = table;
  if (!ready) return null;
  const { ready: so, needed, seats } = ready;
  const details = { ready: { number: so }, needed: { number: needed } };
  return (
    <p>
      {wording.say({ key: "ready-now", details })}
      {seats?.length ? (
        <>
          {" "}
          {wording.say({
            key: "ready-who",
            details: { seats: { list: seats.map((seat) => ({ seat })) } },
          })}
        </>
      ) : null}
    </p>
  );
}
