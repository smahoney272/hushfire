import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useGamesNow } from "../game/useGamesNow";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { findListings } from "./api";
import { anything, utcOffset, wantedIn } from "./choices";
import { Circles } from "./Circles";
import type { Directory } from "./generated/protocol";
import { NoDirectory } from "./NoDirectory";
import { QuickPlay } from "./QuickPlay";
import "../board/board.css";
import "../spaces/spaces.css";
import "./directory.css";

/** How often it looks again, in milliseconds. */
const EVERY = 60_000;

/** What's at `/games/now`: the games someone could play now. */
export function PlayNowRoute() {
  return instance.rooms.online === "public" ? <PlayNowScreen /> : <NoDirectory />;
}

/** The games that start in the next few minutes and have a free chair. It looks for new ones by itself. */
function PlayNowScreen() {
  const { t, i18n } = useTranslation();
  usePageTitle(t("directory.now.title"));
  useGamesNow();
  const [found, setFound] = useState<Directory & { now: number }>();
  const [problem, setProblem] = useState<SpaceRefused>();

  const look = useCallback(() => {
    void findListings({
      wanted: wantedIn({ ...anything, when: "soon", free: true }),
      order: "soonest",
      language: i18n.language,
      utc_offset: utcOffset(),
      after: null,
    }).then((answer) => {
      setProblem(answer.ok ? undefined : answer.reason);
      if (answer.ok) setFound({ ...answer.value, now: Date.now() / 1000 });
    });
  }, [i18n.language]);
  useEffect(() => {
    const timer = setInterval(look, EVERY);
    look();
    return () => clearInterval(timer);
  }, [look]);

  return (
    <div className="directory">
      <header>
        <h1 className="hf-moment">{t("directory.now.title")}</h1>
        <p>{t("directory.now.lead")}</p>
      </header>
      <p role="status">
        {found
          ? t("directory.now.found", { count: found.listings.length })
          : problem
            ? ""
            : t("spaces.loading")}
      </p>
      {found ? (
        <div className="directory__found">
          <Circles found={found.listings} now={found.now} />
        </div>
      ) : null}
      {problem ? <SpaceProblem reason={problem} onRetry={look} /> : null}
      <div className="board__buttons">
        <Button onClick={look}>{t("directory.now.look")}</Button>
        <Link to="/games" className="hf-button hf-button--secondary">
          {t("directory.now.all")}
        </Link>
      </div>
      {found ? <QuickPlay /> : null}
    </div>
  );
}
