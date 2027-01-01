import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchFollows, stopFollowing } from "../directory/api";
import type { Follow } from "../directory/generated/protocol";
import { NoDirectory } from "../directory/NoDirectory";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import "../board/board.css";
import "../directory/directory.css";
import "./news.css";

/** What's at `/news/follows`: whose games someone hears of. */
export function FollowsRoute() {
  return instance.rooms.online === "public" ? <FollowsScreen /> : <NoDirectory />;
}

function FollowsScreen() {
  const { t } = useTranslation();
  usePageTitle(t("news.follows.title"));
  const [follows, setFollows] = useState<Follow[]>();
  const [problem, setProblem] = useState<SpaceRefused>();
  const [stopped, setStopped] = useState<string>();
  const heading = useRef<HTMLHeadingElement>(null);
  const look = useCallback(() => {
    void fetchFollows().then((answer) => {
      setProblem(answer.ok ? undefined : answer.reason);
      if (answer.ok) setFollows(answer.value);
    });
  }, []);
  useEffect(look, [look]);
  const called = ({ person, space }: Follow) =>
    person === null
      ? t("news.follows.space", { space })
      : t("news.follows.person", { name: person, space });
  const stop = (follow: Follow) => {
    void stopFollowing(follow.id).then((answer) => {
      setProblem(answer.ok ? undefined : answer.reason);
      if (!answer.ok) return;
      setFollows((all) => all?.filter((one) => one.id !== follow.id));
      setStopped(called(follow));
      // The button they pressed is gone.
      heading.current?.focus();
    });
  };
  return (
    <div className="directory">
      <header>
        <h1 ref={heading} tabIndex={-1} className="hf-moment">
          {t("news.follows.title")}
        </h1>
        <p>{t("news.follows.lead")}</p>
      </header>
      {problem ? <SpaceProblem reason={problem} onRetry={look} /> : null}
      <p role="status">
        {stopped ? t("news.follows.stopped", { what: stopped }) : ""}
        {follows || problem ? "" : t("news.loading")}
      </p>
      {follows?.length === 0 ? <p>{t("news.follows.none")}</p> : null}
      {follows && follows.length > 0 ? (
        <ul className="news">
          {follows.map((follow) => (
            <li key={follow.id} className="news__one hf-paper">
              <p>{called(follow)}</p>
              <div className="board__buttons">
                <Button
                  aria-label={t("news.follows.stopOne", { what: called(follow) })}
                  onClick={() => stop(follow)}
                >
                  {t("news.follows.stop")}
                </Button>
              </div>
            </li>
          ))}
        </ul>
      ) : null}
      <div className="board__buttons">
        <Link to="/news" className="hf-button hf-button--secondary">
          {t("news.email.back")}
        </Link>
      </div>
    </div>
  );
}
