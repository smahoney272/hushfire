import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Reported } from "./generated/protocol";

/** Someone who can be chosen. */
export interface Candidate {
  to: Reported;
  name: string;
}

interface ChooseProps {
  label: string;
  help: string;
  go: (name: string) => string;
  from: Candidate[];
  onChoose: (to: Reported) => void;
}

const keyOf = (to: Reported) => ("person" in to ? `person-${to.person}` : `seat-${to.seat}`);

/** Chooses one person, then says what happens to them before it does. */
export function Choose({ label, help, go, from, onChoose }: ChooseProps) {
  const { t } = useTranslation();
  const [chosen, setChosen] = useState("");
  const id = useId();
  if (from.length === 0) return null;
  // They may have left since.
  const who = from.find(({ to }) => keyOf(to) === chosen);
  return (
    <div className="board__fix">
      <div className="board__field">
        <label htmlFor={id}>{label}</label>
        <select
          id={id}
          aria-describedby={`${id}-help`}
          value={who ? chosen : ""}
          onChange={(event) => setChosen(event.target.value)}
        >
          <option value="">{t("room.narrators.choose")}</option>
          {from.map(({ to, name }) => (
            <option key={keyOf(to)} value={keyOf(to)}>
              {name}
            </option>
          ))}
        </select>
        <p id={`${id}-help`} className="hf-small">
          {help}
        </p>
      </div>
      {who ? <Button onClick={() => onChoose(who.to)}>{go(who.name)}</Button> : null}
    </div>
  );
}
