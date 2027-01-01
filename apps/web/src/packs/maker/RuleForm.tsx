import { useId, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Only, Rule } from "../generated/maker";
import {
  hows,
  numbers,
  onlyOf,
  onlysFor,
  thenOf,
  thensFor,
  whenKind,
  whens,
  withWhen,
} from "./rules";

interface Team {
  id: string;
  name: string;
}

interface RuleFormProps {
  rule: Rule;
  teams: Team[];
  /** Whether it can act at night, which nothing else the role does may then. */
  nights: boolean;
  onChange: (rule: Rule) => void;
}

/** "When … if … then …", each chosen from a list. What doesn't go with the rest isn't offered. */
export function RuleForm({ rule, teams, nights, onChange }: RuleFormProps) {
  const { t } = useTranslation();
  const { when, only, then, once } = rule;
  const change = (part: Partial<Rule>) => onChange({ ...rule, ...part });
  const first = teams[0]?.id ?? "";
  const kinds = whens.filter((kind) => nights || kind !== "night");
  const setOnly = (at: number, next: Only | undefined) =>
    change({ only: next ? only.with(at, next) : only.filter((_, one) => one !== at) });

  return (
    <div className="maker__rule">
      <Choice
        label={t("maker.rule.when.label")}
        value={whenKind(when)}
        options={kinds.map((kind) => ({ value: kind, says: t(`maker.rule.when.kinds.${kind}`) }))}
        onChange={(kind) => onChange(withWhen(rule, kind))}
      />
      {when.is === "dies" ? (
        <Choice
          label={t("maker.rule.how.label")}
          value={when.how}
          options={hows.map((how) => ({ value: how, says: t(`maker.rule.how.${how}`) }))}
          onChange={(how) => change({ when: { ...when, how } })}
        />
      ) : null}
      {when.is === "left" ? (
        <Living living={when.living} onChange={(living) => change({ when: { ...when, living } })} />
      ) : null}

      {[0, 1].slice(0, only.length + 1).map((at) => {
        const chosen = only[at];
        return (
          <Choice
            key={at}
            label={t(at === 0 ? "maker.rule.only.label" : "maker.rule.only.also")}
            value={chosen?.is ?? ""}
            options={[
              { value: "" as const, says: t("maker.rule.only.none") },
              ...onlysFor(when).map((is) => ({
                value: is,
                says: t(`maker.rule.only.kinds.${is}`),
              })),
            ]}
            onChange={(is) => {
              if (chosen) setOnly(at, is ? onlyOf(is, first) : undefined);
              else if (is) change({ only: [...only, onlyOf(is, first)] });
            }}
          >
            {chosen?.is === "side" ? (
              <Side
                teams={teams}
                team={chosen.team}
                onChange={(team) => setOnly(at, { ...chosen, team })}
              />
            ) : null}
            {chosen && chosen.is !== "side" ? (
              <Living
                living={chosen.living}
                onChange={(living) => setOnly(at, { ...chosen, living })}
              />
            ) : null}
          </Choice>
        );
      })}

      <Choice
        label={t("maker.rule.then.label")}
        help={then.is === "learn-role" ? t("maker.rule.then.shown") : undefined}
        value={then.is}
        options={thensFor(when).map((is) => ({
          value: is,
          says: t(`maker.rule.then.kinds.${is}`),
        }))}
        onChange={(is) => change({ then: thenOf(is, first) })}
      >
        {"team" in then ? (
          <Side
            teams={teams}
            team={then.team}
            onChange={(team) => change({ then: { ...then, team } })}
          />
        ) : null}
      </Choice>
      {when.is === "left" ? null : (
        <label className="board__check">
          <input
            type="checkbox"
            checked={once}
            onChange={(event) => change({ once: event.target.checked })}
          />
          {t("maker.once")}
        </label>
      )}
    </div>
  );
}

function Side({
  teams,
  team,
  onChange,
}: {
  teams: Team[];
  team: string;
  onChange: (team: string) => void;
}) {
  const { t } = useTranslation();
  return (
    <Choice
      label={t("maker.whichTeam")}
      value={team}
      options={teams.map(({ id, name }) => ({ value: id, says: name }))}
      onChange={onChange}
    />
  );
}

function Living({ living, onChange }: { living: number; onChange: (living: number) => void }) {
  const { t } = useTranslation();
  return (
    <Choice
      label={t("maker.rule.living")}
      value={String(living)}
      options={numbers.map((number) => ({ value: String(number), says: String(number) }))}
      onChange={(number) => onChange(Number(number))}
    />
  );
}

/** A list to choose one from, and more to choose under it. */
function Choice<Value extends string>({
  label,
  help,
  value,
  options,
  onChange,
  children,
}: {
  label: string;
  help?: string | undefined;
  value: Value;
  options: { value: Value; says: string }[];
  onChange: (value: Value) => void;
  children?: ReactNode;
}) {
  const id = useId();
  return (
    <>
      <div className="board__field">
        <label htmlFor={id}>{label}</label>
        {help ? (
          <p id={`${id}-help`} className="hf-small board__muted">
            {help}
          </p>
        ) : null}
        <select
          id={id}
          value={value}
          aria-describedby={help ? `${id}-help` : undefined}
          onChange={(event) => {
            const chosen = options.find((option) => option.value === event.target.value);
            if (chosen) onChange(chosen.value);
          }}
        >
          {options.map((option) => (
            <option key={option.value} value={option.value}>
              {option.says}
            </option>
          ))}
        </select>
      </div>
      {children}
    </>
  );
}
