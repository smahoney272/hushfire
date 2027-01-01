import type { Decider, Decision, Name } from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Wording } from "../game/wording";

interface DecisionsProps {
  decisions: Decision[];
  wording: Wording;
  act: (action: Action) => void;
}

/** The roles an ability belongs to, and the ability too if that doesn't tell it from the others. */
function label({ ability, roles }: Decision, all: Decision[], wording: Wording): string {
  const own = wording.name("ability", ability);
  if (roles.length === 0) return own;
  const held = wording.list(roles.map((role) => wording.name("role", role)));
  const shared = all.filter((other) => other.roles.some((role) => roles.includes(role)));
  return shared.length > 1 ? `${held}: ${own}` : held;
}

/** Who or what chooses what each ability tells players, where more than one answer is allowed. */
export function Decisions({ decisions, wording, act }: DecisionsProps) {
  const { t } = useTranslation();
  const id = useId();
  const [chosen, setChosen] = useState<Partial<Record<Name, Decider>>>({});
  const [saved, setSaved] = useState("");
  const changed = decisions.flatMap(({ ability, by }) => {
    const now = chosen[ability];
    return now && now !== by ? [[ability, now] as const] : [];
  });
  return (
    <form
      className="board__fix"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed.length > 0) act({ "set-deciders": { deciders: Object.fromEntries(changed) } });
        setChosen({});
        setSaved(t(changed.length > 0 ? "board.decisions.saved" : "board.decisions.same"));
      }}
    >
      <p className="hf-small board__muted">{t("board.decisions.help")}</p>
      {decisions.map((decision) => {
        const { ability, by, from, choices } = decision;
        return (
          <div key={ability} className="board__field">
            <label htmlFor={`${id}-${ability}`}>{label(decision, decisions, wording)}</label>
            <select
              id={`${id}-${ability}`}
              aria-describedby={`${id}-${ability}-from`}
              value={chosen[ability] ?? by}
              onChange={(event) => {
                setChosen({ ...chosen, [ability]: event.target.value as Decider });
                setSaved("");
              }}
            >
              {choices.map((choice) => (
                <option key={choice} value={choice}>
                  {t(`board.decisions.by.${choice}`)}
                </option>
              ))}
            </select>
            <p id={`${id}-${ability}-from`} className="hf-small board__muted">
              {t(`board.timers.from.${from}`)}
            </p>
          </div>
        );
      })}
      <Button type="submit">{t("board.decisions.save")}</Button>
      <p role="status" className="hf-small">
        {saved}
      </p>
    </form>
  );
}
