import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchKudos } from "../account/api";
import { usePageTitle } from "../shared/usePageTitle";
import type { YourGames } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import type { Answer } from "../spaces/api";
import { fetchGames } from "./api";
import { NarrowGames } from "./NarrowGames";
import { RanNumbers } from "./RanNumbers";
import { RanTemplates } from "./RanTemplates";
import { narrowed, type Period } from "./stats";
import { useGameNames } from "./useGameNames";
import "../board/board.css";
import "../spaces/spaces.css";
import "../room/room.css";
import "../directory/directory.css";
import "./history.css";

/** What's at `/you/games/ran`: what the games someone ran add up to, for them alone (ADR 0155). */
export function RanScreen() {
  const { t } = useTranslation();
  usePageTitle(t("ran.title"));
  const [found, setFound] = useState<Answer<YourGames>>();
  const [thanked, setThanked] = useState(0);
  const [now] = useState(() => new Date());
  const [game, setGame] = useState("");
  const [period, setPeriod] = useState<Period>("always");
  const load = useCallback(() => void fetchGames().then(setFound), []);
  useEffect(load, [load]);
  useEffect(() => {
    void fetchKudos().then((answer) => {
      if (!answer.ok) return;
      setThanked(answer.value.find(({ kind }) => kind === "great-narrator")?.count ?? 0);
    });
  }, []);
  const own = found?.ok ? found.value : undefined;
  const ran = own?.games.filter(({ ended }) => ended === null) ?? [];
  const names = useGameNames(ran);
  const some = narrowed(ran, { game, period, now });
  return (
    <div className="directory">
      <header>
        <h1 className="hf-moment">{t("ran.title")}</h1>
        <p>{t("ran.lead")}</p>
      </header>
      {found && !found.ok ? <SpaceProblem reason={found.reason} onRetry={load} /> : null}
      <p role="status">{found ? "" : t("history.loading")}</p>
      {own && ran.length === 0 ? <p>{t("ran.none")}</p> : null}
      {own && ran.length > 0 ? (
        <>
          <NarrowGames
            games={ran}
            names={names}
            game={game}
            period={period}
            onGame={setGame}
            onPeriod={setPeriod}
          />
          {some.length === 0 ? (
            <p>{t("history.noneLeft")}</p>
          ) : (
            <RanNumbers games={some} people={own.people} names={names} />
          )}
          {thanked > 0 ? <p>{t("ran.thanked", { count: thanked })}</p> : null}
        </>
      ) : null}
      <RanTemplates />
      <div className="board__buttons">
        <Link to="/you/games" className="hf-button hf-button--secondary">
          {t("history.title")}
        </Link>
      </div>
    </div>
  );
}
