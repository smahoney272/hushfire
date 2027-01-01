import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useGamesNow } from "../game/useGamesNow";
import { gameTitle } from "../game/wording";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { fetchRecord } from "./api";
import type { OwnRecord } from "./generated/protocol";
import { NoDirectory } from "./NoDirectory";
import { useRecordWords } from "./recordWords";
import "../board/board.css";
import "../spaces/spaces.css";
import "./directory.css";

/** What's at `/games/record`: whether someone comes to the games they have a chair in. */
export function RecordRoute() {
  return instance.rooms.online === "public" ? <RecordScreen /> : <NoDirectory />;
}

/** Someone's own record, game by game. Nobody else is shown this page. */
function RecordScreen() {
  const { t, i18n } = useTranslation();
  usePageTitle(t("directory.record.title"));
  useGamesNow();
  const words = useRecordWords();
  const [own, setOwn] = useState<OwnRecord>();
  const [problem, setProblem] = useState<SpaceRefused>();
  const [asked, setAsked] = useState(0);
  useEffect(() => {
    void fetchRecord().then((answer) => {
      setProblem(answer.ok ? undefined : answer.reason);
      if (answer.ok) setOwn(answer.value);
    });
  }, [asked]);
  const day = new Intl.DateTimeFormat(i18n.language, { dateStyle: "long" });
  return (
    <div className="directory">
      <header>
        <h1 className="hf-moment">{t("directory.record.title")}</h1>
        <p>{t("directory.record.lead")}</p>
      </header>
      {problem ? (
        <SpaceProblem reason={problem} onRetry={() => setAsked((times) => times + 1)} />
      ) : null}
      <p role="status">{own || problem ? "" : t("spaces.loading")}</p>
      {own ? (
        <>
          <section className="spaces__part">
            <h2 className="hf-heading">{t("directory.record.shown")}</h2>
            <p>{words(own.record)}</p>
            <p className="hf-small board__muted">{t("directory.record.who")}</p>
          </section>
          <section className="spaces__part">
            <h2 className="hf-heading">{t("directory.record.games")}</h2>
            {own.games.length === 0 ? <p>{t("directory.record.none")}</p> : null}
            <ul className="directory__people">
              {own.games.map((game) => (
                <li key={`${game.starts_at}-${game.game}`}>
                  <p>
                    <strong>{gameTitle(game.game, i18n.language)}</strong>{" "}
                    {t(`directory.record.became.${game.became}`, {
                      day: day.format(game.starts_at * 1000),
                    })}
                  </p>
                </li>
              ))}
            </ul>
          </section>
          <section className="spaces__part">
            <h2 className="hf-heading">{t("directory.record.counts")}</h2>
            <ul>
              {(["late", "absent", "never", "months"] as const).map((rule) => (
                <li key={rule}>{t(`directory.record.rules.${rule}`)}</li>
              ))}
            </ul>
          </section>
        </>
      ) : null}
      <div className="board__buttons">
        <Link to="/games" className="hf-button hf-button--secondary">
          {t("directory.now.all")}
        </Link>
      </div>
    </div>
  );
}
