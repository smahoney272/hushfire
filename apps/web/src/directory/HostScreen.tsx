import { Link, useParams } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useGamesNow } from "../game/useGamesNow";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import type { Answer } from "../spaces/api";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { fetchHost } from "./api";
import { Follow } from "./Follow";
import type { HostView } from "./generated/protocol";
import { HostLink } from "./HostLink";
import { NoDirectory } from "./NoDirectory";
import { ReportListing } from "./ReportListing";
import { useListingWords } from "./words";
import "../board/board.css";
import "../spaces/spaces.css";
import "./directory.css";

/** What's at `/games/$listing/host`. */
export function HostRoute() {
  const id = useParams({
    strict: false,
    select: (params: { listing?: string }) => params.listing ?? "",
  });
  if (instance.rooms.online !== "public") return <NoDirectory />;
  return <HostScreen key={id} id={id} />;
}

/** Whoever runs a listed game: what they say about themselves, and their other games in that space. */
function HostScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  useGamesNow();
  const [found, setFound] = useState<Answer<HostView> & { now: number }>();
  const load = useCallback(() => {
    void fetchHost(id).then((answer) => setFound({ ...answer, now: Date.now() / 1000 }));
  }, [id]);
  useEffect(load, [load]);
  const title = found?.ok
    ? t("directory.host.title", { name: found.value.name })
    : t("directory.host.one");
  usePageTitle(title);
  return (
    <div className="board">
      <h1 className="hf-title">{title}</h1>
      {found?.ok ? (
        <Shown id={id} host={found.value} now={found.now} />
      ) : !found ? (
        <p role="status">{t("spaces.loading")}</p>
      ) : found.reason === "not-found" ? (
        <p role="alert" className="board__problem">
          {t("directory.gone")}
        </p>
      ) : (
        <SpaceProblem reason={found.reason} onRetry={load} />
      )}
      <div className="board__buttons">
        {found?.ok ? (
          <Link
            to="/games/$listing"
            params={{ listing: id }}
            className="hf-button hf-button--secondary"
          >
            {t("directory.host.back")}
          </Link>
        ) : null}
        <Link to="/games" className="hf-button hf-button--secondary">
          {t("directory.all")}
        </Link>
      </div>
    </div>
  );
}

function Shown({ id, host, now }: { id: string; host: HostView; now: number }) {
  const { t } = useTranslation();
  const words = useListingWords();
  const { name, space, about, links, games } = host;
  // The game they came from, unless it has started since.
  const from = games.find((game) => game.id === id);
  return (
    <>
      <p>{t("directory.host.where", { name, space })}</p>
      {host.trusted ? <p>{t("directory.trusts", { name, space })}</p> : null}
      {host.kudos.length > 0 ? (
        <p>{t("directory.host.thanked", { kinds: words.thanked(host.kudos) })}</p>
      ) : null}
      {about ? <p className="directory__about">{about}</p> : <p>{t("directory.host.nothing")}</p>}
      {links.length > 0 ? (
        <section className="spaces__part" aria-labelledby="host-links">
          <h2 id="host-links" className="hf-heading">
            {t("directory.host.links")}
          </h2>
          <p className="hf-small board__muted">{t("directory.host.linksHelp", { name })}</p>
          <ul>
            {links.map(({ url, opens }) => (
              <li key={url} className="directory__link">
                <HostLink url={url} opens={opens} />
              </li>
            ))}
          </ul>
        </section>
      ) : null}
      {games.length > 0 ? (
        <section className="spaces__part" aria-labelledby="host-games">
          <h2 id="host-games" className="hf-heading">
            {t("directory.host.games", { space })}
          </h2>
          <ul className="spaces__list">
            {games.map((game) => (
              <li key={game.id}>
                <strong>
                  <Link
                    to="/games/$listing"
                    params={{ listing: game.id }}
                    lang={game.says.language}
                  >
                    {game.says.title}
                  </Link>
                </strong>
                <span>{words.game(game)}</span>
                <span>{words.starts(game.starts_at, now)}</span>
                <span>{t("directory.free", { count: game.free, seats: game.says.seats })}</span>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
      {host.mine ? (
        <p>{t("directory.host.mine")}</p>
      ) : (
        <>
          {from ? <Follow listing={from} /> : null}
          <ReportListing id={id} by={name} page />
        </>
      )}
    </>
  );
}
