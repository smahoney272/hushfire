import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useGamesNow } from "../game/useGamesNow";
import { gameTitle } from "../game/wording";
import { usePageTitle } from "../shared/usePageTitle";
import { changeGames, fetchGames, type Answer } from "./api";
import type { ConsoleRefused, GameOffer } from "./generated/protocol";
import { Problem } from "./Problem";
import "../board/board.css";
import "./console.css";

/** Where an operator chooses which of the games the instance file enables are offered. */
export function GamesScreen() {
  const { t, i18n } = useTranslation();
  usePageTitle(t("console.games.title"));
  useGamesNow();
  const [stored, setStored] = useState<GameOffer[]>();
  const [games, setGames] = useState<GameOffer[]>([]);
  const [problem, setProblem] = useState<ConsoleRefused | "unchanged">();
  const [saved, setSaved] = useState(false);
  const busy = useRef(false);

  const take = useCallback((answer: Answer<GameOffer[]>) => {
    if (answer.ok) {
      setStored(answer.value);
      setGames(answer.value);
    } else setProblem(answer.refusal.reason);
  }, []);
  useEffect(() => {
    let live = true;
    void fetchGames().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [take]);

  if (!stored) {
    return (
      <div className="board">
        <h1 className="hf-title">{t("console.games.title")}</h1>
        {problem && problem !== "unchanged" ? (
          <Problem
            reason={problem}
            onRetry={() => {
              setProblem(undefined);
              void fetchGames().then(take);
            }}
          />
        ) : (
          <p role="status">{t("console.loading")}</p>
        )}
      </div>
    );
  }

  const save = async () => {
    if (busy.current) return;
    setSaved(false);
    // Only what changed, so it doesn't undo what another operator has just done.
    const changes = games.filter(
      ({ game, offered }) => stored.find((was) => was.game === game)?.offered !== offered,
    );
    if (changes.length === 0) {
      setProblem("unchanged");
      return;
    }
    if (games.every(({ offered }) => !offered)) {
      setProblem("no-games");
      return;
    }
    busy.current = true;
    setProblem(undefined);
    const answer = await changeGames(changes);
    if (answer.ok) {
      setSaved(true);
      take(await fetchGames());
    } else setProblem(answer.refusal.reason);
    busy.current = false;
  };

  return (
    <div className="board">
      <h1 className="hf-title">{t("console.games.title")}</h1>
      <p>{t("console.games.lead")}</p>
      <form
        className="board__start"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <fieldset className="console__setting">
          <legend className="hf-subheading">{t("console.games.legend")}</legend>
          {games.map(({ game, offered }) => (
            <label key={game} className="board__check">
              <input
                type="checkbox"
                checked={offered}
                onChange={(event) => {
                  const on = event.target.checked;
                  setGames(games.map((g) => (g.game === game ? { game, offered: on } : g)));
                  setProblem(undefined);
                  setSaved(false);
                }}
              />
              {gameTitle(game, i18n.language)}
            </label>
          ))}
        </fieldset>
        <p className="hf-small board__muted">{t("console.games.file")}</p>
        {problem ? (
          <p role="alert" className="board__problem">
            {t(`console.problem.${problem}`)}
          </p>
        ) : null}
        <p role="status">{saved ? t("console.games.saved") : null}</p>
        <div className="board__buttons">
          <Button type="submit" variant="primary">
            {t("console.safety.save")}
          </Button>
          <Link to="/console" className="hf-button hf-button--secondary">
            {t("console.back")}
          </Link>
        </div>
      </form>
    </div>
  );
}
