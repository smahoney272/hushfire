import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { NewsItem } from "../directory/generated/protocol";
import { useListingWords } from "../directory/words";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { useAccount } from "../account/AccountProvider";
import { useNews } from "./NewsProvider";
import "../board/board.css";
import "../directory/directory.css";
import "./news.css";

/** What's at `/news`: what's happened in the games someone is in, and with friends. */
export function NewsScreen() {
  const { t } = useTranslation();
  usePageTitle(t("news.title"));
  const { state, refresh } = useAccount();
  const { items, see, leave } = useNews();
  // Opening the page is seeing it. What was new stays marked until they go.
  useEffect(see, [see]);
  useEffect(() => leave, [leave]);
  const signedOut = state.status === "signed-out";
  const listed = instance.rooms.online === "public";
  return (
    <div className="directory">
      <header>
        <h1 className="hf-moment">{t("news.title")}</h1>
        <p>{t("news.lead")}</p>
      </header>
      {signedOut ? <SpaceProblem reason="signed-out" onRetry={() => void refresh()} /> : null}
      <p role="status">{items || signedOut ? "" : t("news.loading")}</p>
      {items?.length === 0 ? <p>{t(listed ? "news.none" : "news.noneUnlisted")}</p> : null}
      {items && items.length > 0 ? (
        <ul className="news">
          {items.map((item) => (
            <One key={item.id} item={item} />
          ))}
        </ul>
      ) : null}
      <div className="board__buttons">
        <Link to="/news/email" className="hf-button hf-button--secondary">
          {t("news.email.link")}
        </Link>
        <Link to="/messages" className="hf-button hf-button--secondary">
          {t("messages.title")}
        </Link>
        <Link to="/friends" className="hf-button hf-button--secondary">
          {t("friends.title")}
        </Link>
        {listed ? (
          <Link to="/news/follows" className="hf-button hf-button--secondary">
            {t("news.follows.link")}
          </Link>
        ) : null}
        {listed ? (
          <Link to="/games" className="hf-button hf-button--secondary">
            {t("directory.now.all")}
          </Link>
        ) : null}
      </div>
    </div>
  );
}

/** One thing that happened. */
function One({ item }: { item: NewsItem }) {
  const { t } = useTranslation();
  const words = useListingWords();
  const { fresh } = useNews();
  const [now] = useState(() => Date.now() / 1000);
  const { game } = item;
  const starts = words.starts(game?.starts_at ?? item.starts_at ?? now, now);
  return (
    <li className="news__one hf-paper">
      <h2 className="hf-heading">
        {game ? (
          <Link to="/games/$listing" params={{ listing: game.id }} lang={game.says.language}>
            {game.says.title}
          </Link>
        ) : item.kind === "removed" ? (
          item.title
        ) : item.thread !== null ? (
          <Link to="/team-messages/$thread" params={{ thread: item.thread }}>
            {item.title}
          </Link>
        ) : (
          <Link to={item.kind === "messaged" ? "/messages" : "/friends"}>{item.title}</Link>
        )}
      </h2>
      <p>
        {t(`news.what.${item.kind}`, {
          name: game?.by,
          space: game?.space,
          when: starts,
          until: words.at(game?.until ?? now, now),
          count: item.asking,
        })}
        {item.kind === "soon" && game?.room ? <> {t("directory.room.now.open")}</> : null}
      </p>
      <p className="hf-small board__muted">
        {!item.seen || fresh.has(item.id) ? (
          <strong className="news__new">{t("news.new")}</strong>
        ) : null}
        {words.at(item.at, now)}
      </p>
    </li>
  );
}
