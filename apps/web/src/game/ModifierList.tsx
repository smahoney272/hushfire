import type { Name } from "@hushfire/engine";
import type { Wording } from "./wording";
import "./modifiers.css";

/** What each of these modifiers is called, and what it does. */
export function ModifierList({
  modifiers,
  wording,
}: {
  modifiers: readonly Name[];
  wording: Wording;
}) {
  return (
    <ul className="modifiers__list">
      {modifiers.map((id) => (
        <li key={id}>
          <strong>{wording.name("modifier", id)}</strong>
          <p>{wording.help("modifier", id)}</p>
        </li>
      ))}
    </ul>
  );
}
