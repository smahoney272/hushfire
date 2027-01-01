import type { Dealing, SetupChanges } from "@hushfire/engine/board";
import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { LoadEngine } from "../../shared/loadEngine";
import { createWording, type Wording } from "../wording";
import {
  countsFor,
  isChanged,
  playerCounts,
  setCopies,
  setCount,
  setPlayers,
  setRole,
} from "./changes";
import { sayProblems } from "./problems";
import { useSetup, type Setup, type SetupPick } from "./useSetup";
import "./setup.css";

interface SetupBuilderProps {
  game: string;
  pick: SetupPick;
  onChange: (pick: SetupPick) => void;
  load?: LoadEngine | undefined;
}

/**
 * Changes a game's setup before it starts: who can be dealt, how many of each, and for how many
 * players (docs/adr/0102-setups-of-your-own.md). It's checked on this device as it changes.
 */
export function SetupBuilder({ game, pick, onChange, load }: SetupBuilderProps) {
  const { t, i18n } = useTranslation();
  const [open, setOpen] = useState(false);
  const loaded = useSetup(game, { load, wanted: open });
  return (
    <details
      className="board__more setup"
      open={open}
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>
        {t(isChanged(pick.changes) ? "game.setup.titleChanged" : "game.setup.title")}
      </summary>
      {open && loaded.at === "loading" ? <p role="status">{t("game.setup.loading")}</p> : null}
      {open && loaded.at === "failed" ? <p role="alert">{t("game.setup.failed")}</p> : null}
      {open && loaded.at === "ready" ? (
        <Fields
          setup={loaded.setup}
          changes={pick.changes}
          onChange={(changes) =>
            onChange({ changes, playable: loaded.setup.problems(changes).length === 0 })
          }
          wording={createWording(() => "", game, i18n.language)}
        />
      ) : null}
    </details>
  );
}

interface FieldsProps {
  changes: SetupChanges;
  onChange: (changes: SetupChanges) => void;
  wording: Wording;
}

function Fields({ setup, changes, onChange, wording }: FieldsProps & { setup: Setup }) {
  const { t } = useTranslation();
  const shared = { dealing: setup.dealing, changes, onChange, wording };
  const problems = sayProblems(setup.problems(changes), t, wording);
  return (
    <div className="setup__fields">
      <p className="hf-small board__muted">{t("game.setup.help")}</p>
      <Roles {...shared} />
      <Range {...shared} />
      <Counts {...shared} />
      <div role="status">
        {problems.length > 0 ? (
          <div className="board__problem">
            <p>{t("game.setup.problem.title")}</p>
            <ul className="setup__changes">
              {problems.map((problem) => (
                <li key={problem}>{problem}</li>
              ))}
            </ul>
          </div>
        ) : (
          <p>{t(isChanged(changes) ? "game.setup.fine" : "game.setup.own")}</p>
        )}
      </div>
      <div className="board__buttons">
        <Button onClick={() => onChange({})}>{t("game.setup.reset")}</Button>
      </div>
    </div>
  );
}

type PartProps = FieldsProps & { dealing: Dealing };

/** Which roles can be dealt, and how many copies of each. */
function Roles({ dealing, changes, onChange, wording }: PartProps) {
  const { t } = useTranslation();
  const most = playerCounts(dealing).at(-1) ?? 1;
  return (
    <fieldset className="setup__part">
      <legend className="hf-subheading">{t("game.setup.roles.legend")}</legend>
      <p className="hf-small board__muted">{t("game.setup.roles.help")}</p>
      <ul className="setup__roles">
        {dealing.roles.map(({ role, copies }) => {
          const dealt = !(changes.without ?? []).includes(role);
          const name = wording.name("role", role);
          return (
            <li key={role}>
              <label className="board__check">
                <input
                  type="checkbox"
                  checked={dealt}
                  onChange={() => onChange(setRole(changes, role, !dealt))}
                />
                {name}
              </label>
              {dealt ? (
                <Pick
                  label={t("game.setup.roles.most")}
                  about={t("game.setup.roles.mostOf", { role: name })}
                  value={changes.copies?.[role] ?? copies}
                  from={1}
                  to={Math.max(most, copies)}
                  onChange={(n) => onChange(setCopies(changes, dealing, role, n))}
                />
              ) : null}
            </li>
          );
        })}
      </ul>
    </fieldset>
  );
}

/** The fewest and the most who can play. */
function Range({ dealing, changes, onChange }: PartProps) {
  const { t } = useTranslation();
  const all = playerCounts(dealing);
  const least = all[0] ?? 0;
  const most = all.at(-1) ?? 0;
  const { min, max } = changes.players ?? { min: least, max: most };
  return (
    <fieldset className="setup__part">
      <legend className="hf-subheading">{t("game.setup.players.legend")}</legend>
      <div className="setup__row">
        <Pick
          label={t("game.setup.players.least")}
          value={min}
          from={least}
          to={most}
          onChange={(n) => onChange(setPlayers(changes, dealing, n, max))}
        />
        <Pick
          label={t("game.setup.players.most")}
          value={max}
          from={least}
          to={most}
          onChange={(n) => onChange(setPlayers(changes, dealing, min, n))}
        />
      </div>
    </fieldset>
  );
}

/** How many of each category are dealt, for one number of players at a time. */
function Counts({ dealing, changes, onChange, wording }: PartProps) {
  const { t } = useTranslation();
  const [looking, setLooking] = useState<number>();
  const all = playerCounts(dealing);
  const { min, max } = changes.players ?? { min: all[0] ?? 0, max: all.at(-1) ?? 0 };
  if (min > max) return null;
  const players = Math.min(Math.max(looking ?? min, min), max);
  const row = countsFor(changes, dealing, players);
  const categories = [...new Set(dealing.roles.map(({ category }) => category))];
  return (
    <fieldset className="setup__part">
      <legend className="hf-subheading">{t("game.setup.counts.legend")}</legend>
      <Pick
        label={t("game.setup.counts.players")}
        value={players}
        from={min}
        to={max}
        onChange={setLooking}
      />
      <div className="setup__row">
        {categories.map((category) => (
          <Pick
            key={category}
            label={wording.name("category", category)}
            value={row[category] ?? 0}
            from={0}
            to={players}
            onChange={(n) => onChange(setCount(changes, dealing, players, category, n))}
          />
        ))}
      </div>
    </fieldset>
  );
}

/** A number chosen from a list, so there's nothing to type wrongly. */
function Pick({
  label,
  about,
  value,
  from,
  to,
  onChange,
}: {
  label: string;
  /** The label in full, where it only makes sense beside something else. */
  about?: string;
  value: number;
  from: number;
  to: number;
  onChange: (value: number) => void;
}) {
  const id = useId();
  return (
    <div className="board__field setup__pick">
      <label htmlFor={id}>{label}</label>
      <select
        id={id}
        value={value}
        aria-label={about}
        onChange={(event) => onChange(Number(event.target.value))}
      >
        {Array.from({ length: to - from + 1 }, (_, i) => from + i).map((n) => (
          <option key={n} value={n}>
            {n}
          </option>
        ))}
      </select>
    </div>
  );
}
