import { useAnnounce } from "@hushfire/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import type { SpaceRefused, YourGames } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import type { Answer } from "../spaces/api";
import { fetchGames, keepGames, leaveGame } from "./api";
import { Dashboard } from "./Dashboard";
import { EveryGame } from "./EveryGame";
import { KeepGames } from "./KeepGames";
import { narrowed, type Period } from "./stats";
import { NarrowGames } from "./NarrowGames";
import { useGameNames } from "./useGameNames";
import "../board/board.css";
import "../spaces/spaces.css";
import "../room/room.css";
import "../directory/directory.css";
import "./history.css";

/** What's at `/you/games`: the games someone has played or run, for them alone (ADR 0151). */
export function HistoryScreen() {
  const { t } = useTranslation();
  const announce = useAnnounce();
  usePageTitle(t("history.title"));
  const [own, setOwn] = useState<YourGames>();
  const [problem, setProblem] = useState<SpaceRefused>();
  const heading = useRef<HTMLHeadingElement>(null);
  const [now] = useState(() => new Date());
  const [game, setGame] = useState("");
  const [period, setPeriod] = useState<Period>("always");
  const load = useCallback(
    () =>
      fetchGames().then((answer) => {
        setProblem(answer.ok ? undefined : answer.reason);
        if (answer.ok) setOwn(answer.value);
      }),
    [],
  );
  useEffect(() => {
    void load();
  }, [load]);
  const names = useGameNames(own?.games ?? []);
  const change = async (asking: Promise<Answer<null>>, said: string) => {
    const answer = await asking;
    if (!answer.ok) {
      setProblem(answer.reason);
      return;
    }
    announce(said);
    await load();
    // The button they pressed is gone.
    heading.current?.focus();
  };
  // Someone can take themself out of the last game of one they were looking at.
  const looking = own?.games.some((each) => each.game === game) ? game : "";
  const some = narrowed(own?.games ?? [], { game: looking, period, now });
  return (
    <div className="directory">
      <header>
        <h1 ref={heading} tabIndex={-1} className="hf-moment">
          {t("history.title")}
        </h1>
        <p>{t("history.lead")}</p>
      </header>
      {problem ? <SpaceProblem reason={problem} onRetry={() => void load()} /> : null}
      <p role="status">{own || problem ? "" : t("history.loading")}</p>
      {own && own.games.length === 0 && own.keeps ? <p>{t("history.none")}</p> : null}
      {own && own.games.length > 0 ? (
        <>
          <NarrowGames
            games={own.games}
            names={names}
            game={looking}
            period={period}
            onGame={setGame}
            onPeriod={setPeriod}
          />
          {some.length === 0 ? (
            <p>{t("history.noneLeft")}</p>
          ) : (
            <>
              <Dashboard games={some} people={own.people} names={names} />
              <EveryGame
                games={some}
                names={names}
                onLeave={(id) => void change(leaveGame(id), t("history.each.left"))}
              />
            </>
          )}
        </>
      ) : null}
      {own ? (
        <KeepGames
          keeps={own.keeps}
          onKeep={(keeps) =>
            void change(
              keepGames(keeps),
              t(keeps ? "history.keep.started" : "history.keep.stopped"),
            )
          }
        />
      ) : null}
    </div>
  );
}
