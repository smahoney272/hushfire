import type { OfferedGame, SetupChanges, Wish } from "@hushfire/engine/board";
import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { GameChoice } from "../game/GameChoice";
import { ModifierChoice } from "../game/ModifierChoice";
import { modifiersFor } from "../game/modifiers";
import { SetupBuilder } from "../game/setup/SetupBuilder";
import { useSetupPicks } from "../game/setup/useSetup";
import { useModifierPicks } from "../game/useModifierPicks";
import { sheetPath } from "../role-sheet/links";
import type { Name } from "@hushfire/engine";
import { SpreadTeams } from "../game/SpreadTeams";
import { lastTeamsFor } from "./lastTeams";
import type { LoadEngine } from "../shared/loadEngine";
import type { Before } from "./useInPersonGame";
import { KeptSetups } from "../setups/KeptSetups";
import { WishChoice, wishesFor, type Wishes } from "./WishChoice";
import "../role-sheet/role-sheet.css";

interface StartFormProps {
  /** The games on offer, the first chosen to begin with. */
  games: OfferedGame[];
  /** Names to start from, such as the last game's. */
  names: string[];
  /** What's remembered of the games before this one. */
  before?: Before | undefined;
  onStart: (
    game: string,
    names: string[],
    modifiers: string[],
    wishes: Record<number, Wish>,
    changes: SetupChanges,
    lastTeams?: Record<number, Name>,
  ) => void;
  /** Loads the engine that checks a changed setup. */
  load?: LoadEngine;
}

/** Which game, and who is playing, in the order they sit. */
export function StartForm({ games, names: seated, before, onStart, load }: StartFormProps) {
  const { t } = useTranslation();
  const id = useId();
  const [picked, setGame] = useState<string>();
  // The games on offer can change once the server answers.
  const chosen = games.find((g) => g.id === picked) ?? games[0];
  const game = chosen?.id ?? "";
  const [setup, setSetup] = useSetupPicks(game);
  const { players } = setup.changes;
  const limits = {
    least: players?.min ?? chosen?.least ?? 0,
    most: players?.max ?? chosen?.most ?? 0,
  };
  const [modifiers, setModifiers] = useModifierPicks(game);
  const [text, setText] = useState(seated.join("\n"));
  const [wishes, setWishes] = useState<Wishes>({});
  const [spread, setSpread] = useState(before?.spread ?? false);
  const [tried, setTried] = useState(false);
  const names = text
    .split("\n")
    .map((name) => name.trim())
    .filter(Boolean);
  const twice = names.find((name, i) => names.indexOf(name) !== i);

  const last = lastTeamsFor(game, names, before?.teams ?? {});
  // There's nothing to go by until someone here has played this game.
  const canSpread = Object.keys(last).length > 0;

  let problem: string | undefined;
  if (!setup.playable) problem = t("game.setup.fix");
  else if (names.length < limits.least) problem = t("inPerson.start.tooFew", limits);
  else if (names.length > limits.most) problem = t("inPerson.start.tooMany", limits);
  else if (twice) problem = t("inPerson.start.twice", { name: twice });

  return (
    <form
      className="board__start"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        setTried(true);
        if (problem) return;
        const wished = wishesFor(game, names, wishes);
        onStart(
          game,
          names,
          modifiers,
          wished,
          setup.changes,
          canSpread && spread ? last : undefined,
        );
      }}
    >
      <p>{t("inPerson.start.lead")}</p>
      <GameChoice games={games.map((g) => g.id)} game={game} onChange={setGame} />
      <p>
        <a href={sheetPath(game, setup.changes.without)} className="role-sheet__open">
          {t("roleSheet.forGame")}
        </a>
      </p>
      <ModifierChoice
        game={game}
        modifiers={modifiersFor(game)}
        chosen={modifiers}
        onChange={setModifiers}
      />
      <SetupBuilder game={game} pick={setup} onChange={setSetup} load={load} />
      <KeptSetups
        chosen={{ game, modifiers, pick: setup }}
        games={games.map((g) => g.id)}
        onUse={(used) => {
          setGame(used.game);
          setModifiers(used.modifiers, used.game);
          setSetup(used.pick, used.game);
        }}
        load={load}
      />
      <label htmlFor={id} className="hf-subheading">
        {t("inPerson.start.names")}
      </label>
      <p id={`${id}-help`} className="hf-small board__muted">
        {t("inPerson.start.help", limits)}
      </p>
      <textarea
        id={id}
        className="board__names"
        rows={8}
        autoComplete="off"
        spellCheck={false}
        value={text}
        onChange={(event) => setText(event.target.value)}
        aria-describedby={`${id}-help ${id}-count`}
        aria-invalid={tried && problem !== undefined}
      />
      <p id={`${id}-count`} className="hf-small">
        {t("inPerson.start.count", { count: names.length })}
      </p>
      <WishChoice game={game} names={names} wishes={wishes} onChange={setWishes} />
      {canSpread ? (
        <SpreadTeams spread={spread} onChange={setSpread} help={t("inPerson.spread")} />
      ) : null}
      {tried && problem ? (
        <p role="alert" className="board__problem">
          {problem}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary">
          {t("inPerson.start.go")}
        </Button>
      </div>
      <p className="hf-small board__muted">{t("inPerson.start.private")}</p>
    </form>
  );
}
