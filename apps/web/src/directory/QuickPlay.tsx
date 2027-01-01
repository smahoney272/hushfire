import { Button } from "@hushfire/ui";
import { useNavigate } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { useOffered } from "../account/useOffered";
import { GameChoice } from "../game/GameChoice";
import { factsOf, suits } from "../game/library";
import { useGamesNow } from "../game/useGamesNow";
import { gameTitle, offeredGames } from "../game/wording";
import type { JoinError, WaitingToPlay } from "../room/generated/protocol";
import { IntroductionForm } from "../room/IntroductionForm";
import { rememberRoom } from "../room/keys";
import type { Audience } from "../safety/generated/protocol";
import { LanguageOptions, Pick } from "./ListingFields";
import { goToMatch, lookIfReady, stopWaiting, waitToPlay, type Told } from "./waiting";
import { useListingWords } from "./words";

/** How often to look whether there are enough, in milliseconds. The server gives up on anyone it doesn't hear from. */
const EVERY = 5000;

/** Waiting for enough people to play a game that the rules run, and going to it. */
export function QuickPlay() {
  const { t } = useTranslation();
  const id = useId();
  // It isn't known yet whether they're waiting.
  const [waiting, setWaiting] = useState<WaitingToPlay | null>();
  const [problem, setProblem] = useState<JoinError | "lapsed">();
  /** Counts what's been asked, so an answer that comes after a newer one was asked for is left out. */
  const asking = useRef(0);

  const tell = useCallback((asked: Promise<Told>) => {
    const ask = ++asking.current;
    void asked.then((told) => {
      if (ask !== asking.current) return;
      if ("refused" in told) setProblem(told.refused);
      else {
        setProblem(undefined);
        setWaiting(told.waiting);
      }
    });
  }, []);
  const look = useCallback(() => tell(lookIfReady()), [tell]);
  useEffect(() => {
    look();
  }, [look]);
  const isWaiting = waiting !== undefined && waiting !== null;
  useEffect(() => {
    if (!isWaiting) return;
    const timer = setInterval(() => {
      const ask = ++asking.current;
      void lookIfReady().then((told) => {
        if (ask !== asking.current) return;
        // One look that fails isn't said: the next is soon.
        if (!("waiting" in told)) return;
        setWaiting(told.waiting);
        setProblem(told.waiting === null ? "lapsed" : undefined);
      });
    }, EVERY);
    return () => clearInterval(timer);
  }, [isWaiting]);

  return (
    <section className="spaces__part directory__take" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-heading">
        {t("directory.quick.title")}
      </h2>
      {problem ? (
        <p role="alert" className="board__problem">
          {problem === "lapsed" ? t("directory.quick.lapsed") : t(`room.refused.${problem}`)}
        </p>
      ) : null}
      {isWaiting ? (
        <Waiting waiting={waiting} onLook={look} onStop={() => tell(stopWaiting())} />
      ) : (
        <Choose onWait={(wants) => tell(waitToPlay(wants))} />
      )}
    </section>
  );
}

/** What to play, and with whom. */
function Choose({
  onWait,
}: {
  onWait: (wants: { game: string; audience: Audience; language: string }) => void;
}) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const now = useGamesNow();
  const { state } = useAccount();
  const { minimum_age: least, audiences } = now.safety;
  const grown = state.status === "signed-in" && state.account.age_band === "18+";
  // Teenagers only is for spaces, which have someone vetted to look after them.
  const offered = audiences.filter((one) => one === "mixed" || (one === "adults-only" && grown));
  const [chosen, setChosen] = useState<Audience>();
  const audience = chosen ?? offered[0] ?? "mixed";
  const games = offeredGames(now.content.enabled_games).filter(
    (one) => suits(one, audience) && factsOf(one)?.narrator !== "needed",
  );
  const [picked, setGame] = useState<string>();
  const game = picked !== undefined && games.includes(picked) ? picked : games[0];
  const [language, setLanguage] = useState(() => i18n.language.split("-")[0] ?? "en");
  if (game === undefined) return <p>{t("directory.quick.noGames")}</p>;
  return (
    <form
      className="board__start"
      onSubmit={(event) => {
        event.preventDefault();
        onWait({ game, audience, language });
      }}
    >
      <p>{t("directory.quick.lead")}</p>
      {games.length === 1 ? (
        <p>{t("directory.form.only", { game: gameTitle(game, i18n.language) })}</p>
      ) : null}
      <GameChoice games={games} game={game} onChange={setGame} />
      {offered.length > 1 ? (
        <Pick
          legend={t("directory.quick.audience")}
          options={offered}
          chosen={audience}
          say={(one) => t(`room.audience.${one}`, { least })}
          onChoose={setChosen}
        />
      ) : (
        <p>
          {t("room.open.audience.only", { audience: t(`room.audience.${audience}`, { least }) })}
        </p>
      )}
      <div className="board__field">
        <label htmlFor={`${id}-language`}>{t("directory.quick.language")}</label>
        <select
          id={`${id}-language`}
          value={language}
          onChange={(event) => setLanguage(event.target.value)}
        >
          <LanguageOptions also={language} />
        </select>
      </div>
      <div className="board__buttons">
        <Button type="submit">{t("directory.quick.go")}</Button>
      </div>
    </form>
  );
}

interface WaitingProps {
  waiting: WaitingToPlay;
  onLook: () => void;
  onStop: () => void;
}

/** How many there are so far, and the way in once there are enough. */
function Waiting({ waiting, onLook, onStop }: WaitingProps) {
  const { t, i18n } = useTranslation();
  const words = useListingWords();
  const navigate = useNavigate();
  const account = useOffered("room");
  const { game, people, least, ready, room } = waiting;
  const said = { game: gameTitle(game, i18n.language), count: people, least };
  return (
    <>
      {/* Always there, so a screen reader says when someone comes, and when there are enough. */}
      <p role="status">
        {ready
          ? t("directory.quick.ready", said)
          : people >= least
            ? t("directory.quick.enough", said)
            : t("directory.quick.waiting", said)}
      </p>
      {ready ? (
        <IntroductionForm
          go={t("directory.room.go.enter")}
          offered={account}
          send={goToMatch}
          onRefused={(reason) => {
            if (reason === "already-here" && room !== null) {
              void navigate({ to: "/online/$room", params: { room } });
            } else if (reason === "no-seat" || reason === "not-yet" || reason === "already-here") {
              onLook();
            } else return false;
            return true;
          }}
          onJoined={(joined, name) => {
            rememberRoom({ ...joined, name });
            void navigate({ to: "/online/$room", params: { room: joined.room } });
          }}
        />
      ) : (
        <p className="board__muted">
          {t("directory.quick.stay", { language: words.tongue(waiting.language) })}
        </p>
      )}
      <div className="board__buttons">
        <Button onClick={onStop}>
          {t(ready ? "directory.quick.giveUp" : "directory.quick.stop")}
        </Button>
      </div>
    </>
  );
}
