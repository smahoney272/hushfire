import { Link, useParams } from "@tanstack/react-router";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import type { Moment } from "@hushfire/engine";
import type { Answer } from "../spaces/api";
import type { Chapter, RecapView } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import {
  fetchChapters,
  fetchRecap,
  fetchRecapThere,
  fetchReplay,
  fetchReplayThere,
  fetchShared,
  fetchSharedReplay,
  shareGame,
  writeNote,
} from "./api";
import { Recap } from "./Recap";
import "../board/board.css";
import "../spaces/spaces.css";

/** What's at `/you/games/$game`: how one of someone's own games went. */
export function OwnRecapRoute() {
  const { t } = useTranslation();
  const game = useParams({
    strict: false,
    select: (params: { game?: string }) => params.game ?? "",
  });
  const load = useCallback(() => fetchRecap(game), [game]);
  return (
    <RecapScreen
      key={game}
      load={load}
      onReplay={() => fetchReplay(game)}
      onChapters={() => fetchChapters(game)}
      onWrite={(words) => writeNote(game, words)}
      onShare={(shared) => shareGame(game, shared)}
    >
      <Link to="/you/games" className="hf-button hf-button--secondary">
        {t("history.title")}
      </Link>
    </RecapScreen>
  );
}

/** What's at `/spaces/$space/games/$game`: how a game in a space went, for its members. */
export function RecapThereRoute() {
  const { t } = useTranslation();
  const { space, game } = useParams({
    strict: false,
    select: ({ space = "", game = "" }: { space?: string; game?: string }) => ({ space, game }),
  });
  const load = useCallback(() => fetchRecapThere(space, game), [space, game]);
  return (
    <RecapScreen key={game} load={load} onReplay={() => fetchReplayThere(space, game)}>
      <Link to="/spaces/$space/games" params={{ space }} className="hf-button hf-button--secondary">
        {t("recap.there.title")}
      </Link>
    </RecapScreen>
  );
}

/** What's at `/recaps/$link`: how a shared game went, for anyone. Search engines are asked to leave it out. */
export function SharedRecapRoute() {
  const { t } = useTranslation();
  const link = useParams({
    strict: false,
    select: (params: { link?: string }) => params.link ?? "",
  });
  const load = useCallback(() => fetchShared(link), [link]);
  return (
    <>
      <meta name="robots" content="noindex" />
      <RecapScreen
        key={link}
        load={load}
        onReplay={() => fetchSharedReplay(link)}
        gone={t("recap.share.gone")}
      >
        <Link to="/" className="hf-button hf-button--secondary">
          {t("nav.home")}
        </Link>
      </RecapScreen>
    </>
  );
}

interface RecapScreenProps {
  load: () => Promise<Answer<RecapView>>;
  onReplay: () => Promise<Answer<Moment[]>>;
  onChapters?: () => Promise<Answer<Chapter[]>>;
  onWrite?: (words: string) => Promise<Answer<null>>;
  onShare?: (shared: boolean) => Promise<Answer<null>>;
  /** What to say if there's no such game. */
  gone?: string;
  /** The way back. */
  children: ReactNode;
}

function RecapScreen({
  load,
  onReplay,
  onChapters,
  onWrite,
  onShare,
  gone,
  children,
}: RecapScreenProps) {
  const { t } = useTranslation();
  usePageTitle(t("recap.title"));
  const [found, setFound] = useState<Answer<RecapView>>();
  const look = useCallback(() => void load().then(setFound), [load]);
  useEffect(look, [look]);
  // Shows it as it is once something about it has changed.
  const again = async (changing: Promise<Answer<null>>) => {
    const answer = await changing;
    if (answer.ok) look();
    return answer;
  };
  return (
    <div className="board">
      <h1 className="hf-title">{t("recap.title")}</h1>
      {found?.ok ? (
        <Recap
          recap={found.value}
          onReplay={onReplay}
          onChapters={onChapters}
          onWrite={onWrite && ((words) => again(onWrite(words)))}
          onShare={onShare && ((shared) => again(onShare(shared)))}
        />
      ) : !found ? (
        <p role="status">{t("recap.loading")}</p>
      ) : found.reason === "not-found" ? (
        <p role="alert" className="board__problem">
          {gone ?? t("recap.gone")}
        </p>
      ) : (
        <SpaceProblem reason={found.reason} onRetry={look} />
      )}
      <div className="board__buttons">{children}</div>
    </div>
  );
}
