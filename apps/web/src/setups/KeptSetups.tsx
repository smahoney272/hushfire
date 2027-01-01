import { Button, useAnnounce } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { isChanged } from "../game/setup/changes";
import { readSetup, type SetupPick } from "../game/setup/useSetup";
import { modifiersFor } from "../game/modifiers";
import { gameTitle } from "../game/wording";
import type { RoomPlace } from "../room/generated/protocol";
import { loadOnDevice, type LoadEngine } from "../shared/loadEngine";
import type { KeptSetup } from "./generated/protocol";
import { PublishedList } from "./PublishedList";
import { SetupAbout } from "./SetupAbout";
import { useKeptSetups, type Kept, type Keeper, type Problem } from "./useKeptSetups";
import "../game/setup/setup.css";
import "./setups.css";

/** The longest name a setup can have. */
const longest = 40;

/** What's chosen for a game that hasn't started. */
export interface Chosen {
  game: string;
  modifiers: string[];
  pick: SetupPick;
}

interface KeptSetupsProps {
  chosen: Chosen;
  /** The games that can be played here. */
  games: readonly string[];
  /** Starts from a kept setup instead. */
  onUse: (chosen: Chosen) => void;
  /** Where a room is being opened, and what that's called. */
  place?: { at: RoomPlace; name: string } | undefined;
  load?: LoadEngine | undefined;
}

/** Setups kept to play again, and keeping the one that's chosen (docs/adr/0103-keeping-setups.md). */
export function KeptSetups(props: KeptSetupsProps) {
  const { chosen, games, onUse, place, load = loadOnDevice } = props;
  const { t, i18n } = useTranslation();
  const announce = useAnnounce();
  const [open, setOpen] = useState(false);
  const { kept, published, keepers, failed, keep, forget } = useKeptSetups(place?.at, open);
  const [said, setSaid] = useState<string>();
  const [problem, setProblem] = useState<Problem>();
  const [gone, setGone] = useState<Kept>();

  const say = (words: string) => {
    setSaid(words);
    announce(words);
  };
  const done = (refused: Problem | undefined, words: string) => {
    setProblem(refused);
    setSaid(undefined);
    if (!refused) say(words);
    return !refused;
  };

  const use = async (setup: KeptSetup, name = setup.name) => {
    const { game, changes } = setup;
    setProblem(undefined);
    // A new version of the pack may have dropped a rule change, or not have a role that's named.
    const has = modifiersFor(game).map(({ id }) => id);
    const modifiers = setup.modifiers.filter((id) => has.includes(id));
    let playable = true;
    if (isChanged(changes)) {
      try {
        playable = (await readSetup(load, game)).problems(changes).length === 0;
      } catch {
        say(t("setups.cantCheck", { name }));
        return;
      }
    }
    onUse({ game, modifiers, pick: { changes, playable } });
    if (!playable) say(t("setups.needsFixing", { name }));
    else if (modifiers.length < setup.modifiers.length) say(t("setups.fewerChanges", { name }));
    else say(t("setups.using", { name }));
  };

  const remove = async (one: Kept) => {
    const { name } = one.setup;
    if (done(await forget(one), t("setups.deleted", { name }))) setGone(one);
  };
  const putBack = async (one: Kept) => {
    const { name } = one.setup;
    if (done(await keep(one.where, one.setup), t("setups.kept", { name }))) setGone(undefined);
  };

  // Those the games come with are chosen above.
  const offered = published.filter(
    ({ id, players, setup }) => id !== null && players !== null && games.includes(setup.game),
  );
  const called = (where: Keeper) =>
    where === "place"
      ? t("setups.where.place", { name: place?.name ?? "" })
      : t(`setups.where.${where}`);
  const groups = (["account", "device", "place"] as const)
    .map((where) => ({ where, all: kept.filter((one) => one.where === where) }))
    .filter(({ all }) => all.length > 0);

  return (
    <details
      className="board__more setups"
      open={open}
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>{t("setups.title")}</summary>
      {open ? (
        <div className="setup__fields">
          {kept.length === 0 ? <p>{t("setups.none")}</p> : null}
          {failed ? <p role="alert">{t("setups.failed")}</p> : null}
          {groups.map(({ where, all }) => (
            <section key={where} className="setup__part">
              <h2 className="hf-subheading">{called(where)}</h2>
              <ul className="setups__list">
                {all.map((one) => (
                  <li key={one.setup.name}>
                    <strong>{one.setup.name}</strong>
                    <p className="hf-small">
                      {gameTitle(one.setup.game, i18n.language)}
                      {one.by ? ` · ${t("setups.by", { name: one.by })}` : null}
                    </p>
                    <SetupAbout setup={one.setup} />
                    <div className="board__buttons">
                      {games.includes(one.setup.game) ? (
                        <Button
                          aria-label={t("setups.useNamed", { name: one.setup.name })}
                          onClick={() => void use(one.setup)}
                        >
                          {t("setups.use")}
                        </Button>
                      ) : (
                        <p className="hf-small board__muted">{t("setups.notHere")}</p>
                      )}
                      {one.removes ? (
                        <Button
                          aria-label={t("setups.deleteNamed", { name: one.setup.name })}
                          onClick={() => void remove(one)}
                        >
                          {t("setups.delete")}
                        </Button>
                      ) : null}
                    </div>
                  </li>
                ))}
              </ul>
            </section>
          ))}
          {offered.length > 0 ? (
            <details className="board__more">
              <summary>{t("setups.published.title")}</summary>
              <PublishedList all={offered}>
                {(one, name) => (
                  <div className="board__buttons">
                    <Button
                      aria-label={t("setups.useNamed", { name })}
                      onClick={() => void use(one.setup, name)}
                    >
                      {t("setups.use")}
                    </Button>
                  </div>
                )}
              </PublishedList>
              <p>
                <Link to="/setups">{t("setups.published.all")}</Link>
              </p>
            </details>
          ) : null}
          {said ? <p>{said}</p> : null}
          {gone ? (
            <div className="board__buttons">
              <Button onClick={() => void putBack(gone)}>
                {t("setups.putBack", { name: gone.setup.name })}
              </Button>
            </div>
          ) : null}
          <KeepIt
            keepers={keepers}
            called={called}
            chosen={chosen}
            onKeep={async (where, name) => {
              const { game, modifiers, pick } = chosen;
              const setup = { name, game, modifiers, changes: pick.changes };
              return done(await keep(where, setup), t("setups.kept", { name }));
            }}
          />
          {problem ? (
            <p role="alert" className="board__problem">
              {sayProblem(problem)}
            </p>
          ) : null}
        </div>
      ) : null}
    </details>
  );

  function sayProblem({ where, reason }: Problem) {
    if (where === "device") return t(`setups.problem.${reason}`);
    if (where === "everyone") return t(`setups.published.problem.${reason}`);
    return where === "account" ? t(`account.problem.${reason}`) : t(`spaces.problem.${reason}`);
  }
}

/** Names the setup that's chosen, and keeps it. It's inside the form that starts the game, so isn't one itself. */
function KeepIt({
  keepers,
  called,
  chosen: { pick },
  onKeep,
}: {
  keepers: Keeper[];
  called: (where: Keeper) => string;
  chosen: Chosen;
  onKeep: (where: Keeper, name: string) => Promise<boolean>;
}) {
  const { t } = useTranslation();
  const id = useId();
  const [name, setName] = useState("");
  const [picked, setPicked] = useState<Keeper>();
  const [empty, setEmpty] = useState(false);
  const where = keepers.find((one) => one === picked) ?? keepers[0] ?? "device";
  if (!pick.playable) return <p>{t("setups.keep.fixFirst")}</p>;
  const keep = async () => {
    const tidy = name.trim().replace(/\s+/g, " ");
    setEmpty(tidy === "");
    if (tidy !== "" && (await onKeep(where, tidy))) setName("");
  };
  return (
    <fieldset className="setup__part">
      <legend className="hf-subheading">{t("setups.keep.legend")}</legend>
      <p id={`${id}-help`} className="hf-small board__muted">
        {t("setups.keep.help")}
      </p>
      <div className="board__field">
        <label htmlFor={`${id}-name`}>{t("setups.keep.name")}</label>
        <input
          id={`${id}-name`}
          value={name}
          maxLength={longest}
          autoComplete="off"
          aria-describedby={`${id}-help${empty ? ` ${id}-empty` : ""}`}
          aria-invalid={empty}
          onChange={(event) => setName(event.target.value)}
          onKeyDown={(event) => {
            if (event.key !== "Enter") return;
            // Or it would start the game.
            event.preventDefault();
            void keep();
          }}
        />
        {empty ? (
          <p id={`${id}-empty`} role="alert" className="board__problem">
            {t("setups.keep.empty")}
          </p>
        ) : null}
      </div>
      {keepers.length > 1 ? (
        <div className="board__field">
          <label htmlFor={`${id}-where`}>{t("setups.keep.where")}</label>
          <select
            id={`${id}-where`}
            value={where}
            onChange={(event) => setPicked(event.target.value as Keeper)}
          >
            {keepers.map((one) => (
              <option key={one} value={one}>
                {called(one)}
              </option>
            ))}
          </select>
        </div>
      ) : null}
      {where === "everyone" ? <p>{t("setups.published.help")}</p> : null}
      <div className="board__buttons">
        <Button onClick={() => void keep()}>{t("setups.keep.go")}</Button>
      </div>
    </fieldset>
  );
}
