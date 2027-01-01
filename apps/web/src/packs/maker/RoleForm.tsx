import { Button } from "@hushfire/ui";
import { useId, useRef } from "react";
import { useTranslation } from "react-i18next";
import type { NewRole, Pattern } from "../generated/maker";
import { couldAdd, hasTurn, isAsked, startOf, type Kind } from "./abilities";
import { RuleForm } from "./RuleForm";
import { sayRule } from "./rules";

/** A team, and what it's called. */
export interface Team {
  id: string;
  name: string;
}

interface RoleFormProps {
  role: NewRole;
  teams: Team[];
  onChange: (role: NewRole) => void;
  /** Takes the role out, if it isn't the only one. */
  onRemove: (() => void) | undefined;
}

/** One new role: what it's called, whose side it's on and what it can do. */
export function RoleForm({ role, teams, onChange, onRemove }: RoleFormProps) {
  const { t } = useTranslation();
  const id = useId();
  const adding = useRef<HTMLSelectElement>(null);
  const { name, card, team, always, asks, abilities } = role;
  const teamName = (wanted: string) => teams.find(({ id }) => id === wanted)?.name ?? wanted;
  const change = (part: Partial<NewRole>) => onChange({ ...role, ...part });
  const more = couldAdd(role);

  const add = (kind: Kind) => {
    const next = [...abilities, startOf(kind, teams[0]?.id ?? team)];
    const asked = isAsked({ ...role, abilities: next });
    change({
      abilities: next,
      // A question to start from. It's theirs to change.
      asks: asked && !asks ? t(`maker.asks.${kind}`, { defaultValue: "" }) : asks,
    });
  };
  const describe = (ability: Pattern): string => {
    if (ability.is === "rule") return sayRule(t, ability, teamName);
    if ("team" in ability) return t(`maker.does.${ability.is}`, { team: teamName(ability.team) });
    if ("count" in ability) return t(`maker.does.votes_${ability.count}`);
    if ("once" in ability) return t(`maker.does.${ability.is}_${ability.once ? "once" : "always"}`);
    return t(`maker.does.${ability.is}`);
  };
  const described = abilities.filter(({ is }) => is !== "judged").map(describe);

  return (
    <section aria-labelledby={`${id}-title`} className="console__part">
      <h3 id={`${id}-title`} className="hf-subheading">
        {name.trim() || t("maker.unnamed")}
      </h3>
      <div className="board__field">
        <label htmlFor={`${id}-name`}>{t("maker.roleName")}</label>
        <input
          id={`${id}-name`}
          value={name}
          maxLength={40}
          autoComplete="off"
          onChange={(event) => change({ name: event.target.value })}
        />
      </div>
      <div className="board__field">
        <label htmlFor={`${id}-team`}>{t("maker.team")}</label>
        <select
          id={`${id}-team`}
          value={team}
          onChange={(event) => change({ team: event.target.value })}
        >
          {teams.map((one) => (
            <option key={one.id} value={one.id}>
              {one.name}
            </option>
          ))}
        </select>
      </div>

      <h4 className="hf-subheading">{t("maker.can")}</h4>
      {abilities.length === 0 ? <p>{t("maker.nothing")}</p> : null}
      <ul className="console__list">
        {abilities.map((ability, at) => (
          <li key={`${ability.is}-${at}`}>
            <p>{describe(ability)}</p>
            {ability.is === "rule" ? (
              <RuleForm
                rule={ability}
                teams={teams}
                nights={!abilities.some((other, one) => one !== at && hasTurn(other))}
                onChange={(next) =>
                  change({ abilities: abilities.with(at, { ...ability, ...next }) })
                }
              />
            ) : (
              <Settings
                ability={ability}
                teams={teams}
                onChange={(next) => change({ abilities: abilities.with(at, next) })}
              />
            )}
            <div className="board__buttons">
              <Button
                aria-label={t("maker.dropNamed", {
                  ability:
                    ability.is === "rule" ? describe(ability) : t(`maker.kinds.${ability.is}`),
                })}
                onClick={() => {
                  change({ abilities: abilities.filter((_, one) => one !== at) });
                  // The button they pressed is gone.
                  adding.current?.focus();
                }}
              >
                {t("maker.drop")}
              </Button>
            </div>
          </li>
        ))}
      </ul>
      <div className="board__field">
        <label htmlFor={`${id}-add`}>{t("maker.add")}</label>
        <p id={`${id}-addHelp`} className="hf-small board__muted">
          {t("maker.addHelp")}
        </p>
        <select
          id={`${id}-add`}
          ref={adding}
          value=""
          aria-describedby={`${id}-addHelp`}
          onChange={(event) => {
            const kind = more.find((one) => one === event.target.value);
            if (kind) add(kind);
          }}
        >
          <option value="">{t(more.length > 0 ? "maker.choose" : "maker.full")}</option>
          {more.map((kind) => (
            <option key={kind} value={kind}>
              {t(`maker.kinds.${kind}`)}
            </option>
          ))}
        </select>
      </div>

      {isAsked(role) ? (
        <div className="board__field">
          <label htmlFor={`${id}-asks`}>{t("maker.question")}</label>
          <input
            id={`${id}-asks`}
            value={asks ?? ""}
            maxLength={400}
            autoComplete="off"
            onChange={(event) => change({ asks: event.target.value })}
          />
        </div>
      ) : null}
      <div className="board__field">
        <label htmlFor={`${id}-card`}>{t("maker.card")}</label>
        <p id={`${id}-cardHelp`} className="hf-small board__muted">
          {t(
            abilities.some(({ is }) => is === "judged") ? "maker.cardHelpJudged" : "maker.cardHelp",
          )}
        </p>
        <textarea
          id={`${id}-card`}
          value={card}
          rows={5}
          maxLength={400}
          aria-describedby={`${id}-cardHelp`}
          onChange={(event) => change({ card: event.target.value })}
        />
      </div>
      {described.length > 0 && card.trim() === "" ? (
        <div className="board__buttons">
          <Button onClick={() => change({ card: described.join(" ") })}>
            {t("maker.useDoes")}
          </Button>
        </div>
      ) : null}
      <label className="board__check">
        <input
          type="checkbox"
          checked={always}
          onChange={(event) => change({ always: event.target.checked })}
        />
        {t("maker.always")}
      </label>
      {onRemove ? (
        <div className="board__buttons">
          <Button onClick={onRemove}>
            {t("maker.removeRole", { name: name.trim() || t("maker.unnamed") })}
          </Button>
        </div>
      ) : null}
    </section>
  );
}

/** The settings an ability has, if it has any. */
function Settings({
  ability,
  teams,
  onChange,
}: {
  ability: Pattern;
  teams: Team[];
  onChange: (ability: Pattern) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  if ("once" in ability) {
    return (
      <label className="board__check">
        <input
          type="checkbox"
          checked={ability.once}
          onChange={(event) => onChange({ ...ability, once: event.target.checked })}
        />
        {t("maker.once")}
      </label>
    );
  }
  if ("team" in ability) {
    return (
      <div className="board__field">
        <label htmlFor={id}>{t("maker.whichTeam")}</label>
        <select
          id={id}
          value={ability.team}
          onChange={(event) => onChange({ ...ability, team: event.target.value })}
        >
          {teams.map((team) => (
            <option key={team.id} value={team.id}>
              {team.name}
            </option>
          ))}
        </select>
      </div>
    );
  }
  if ("count" in ability) {
    const counts = ["none", "two", "three"] as const;
    return (
      <div className="board__field">
        <label htmlFor={id}>{t("maker.howMany")}</label>
        <select
          id={id}
          value={ability.count}
          onChange={(event) => {
            const count = counts.find((one) => one === event.target.value);
            if (count) onChange({ ...ability, count });
          }}
        >
          {counts.map((count) => (
            <option key={count} value={count}>
              {t(`maker.counts.${count}`)}
            </option>
          ))}
        </select>
      </div>
    );
  }
  return null;
}
