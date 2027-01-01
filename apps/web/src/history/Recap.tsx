import type { Moment } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Reveal } from "../board/Reveal";
import { useHeading, useTableWords } from "../board/words";
import { usePacks } from "../game/library";
import { gameTitle } from "../game/wording";
import type { Answer } from "../spaces/api";
import type { Chapter, RecapView } from "../spaces/generated/protocol";
import { save, saveJson } from "../shared/save";
import { recapAsText } from "./asText";
import { Chapters } from "./Chapters";
import { Notes } from "./Notes";
import { Replay } from "./Replay";
import { Share } from "./Share";
import "./history.css";

interface RecapProps {
  recap: RecapView;
  /** Fetches the game a moment at a time. */
  onReplay: () => Promise<Answer<Moment[]>>;
  /** Fetches when its phases began, for whoever was in it. */
  onChapters?: (() => Promise<Answer<Chapter[]>>) | undefined;
  /** Writes a note about it, for whoever ran it. */
  onWrite?: ((words: string) => Promise<Answer<null>>) | undefined;
  /** Makes its link or turns it off, for whoever was in it. */
  onShare?: ((shared: boolean) => Promise<Answer<null>>) | undefined;
}

/** How a game went: who was who, and everything that happened in the open, from the start (ADR 0152). */
export function Recap({ recap, onReplay, onChapters, onWrite, onShare }: RecapProps) {
  const { t, i18n } = useTranslation();
  const { game, pack, started_at, minutes, you, went } = recap;
  const { view, lines } = went;
  // The rules it was played by, for their words.
  usePacks(pack === null ? [] : [pack]);
  const called = view.table.seats.map(({ seat }) => seat);
  const names = Array.from({ length: Math.max(0, ...called.map((seat) => seat + 1)) }, (_, seat) =>
    seat === you
      ? t("recap.you", { n: seat + 1 })
      : (recap.names[seat] ?? t("table.seatNumber", { n: seat + 1 })),
  );
  const words = useTableWords(names, game);
  const [moments, setMoments] = useState<Moment[]>();
  const [failed, setFailed] = useState(false);
  const step = () => {
    setFailed(false);
    void onReplay().then((found) => (found.ok ? setMoments(found.value) : setFailed(true)));
  };
  const { heading } = useHeading(view.table, words.wording);
  const day = new Intl.DateTimeFormat(i18n.language, { dateStyle: "long" });
  const when = t("recap.when", {
    game: gameTitle(game, i18n.language),
    day: day.format(started_at * 1000),
    minutes: t("history.each.minutes", { count: Math.max(1, minutes) }),
  });
  const file = `${game}-${new Date(started_at * 1000).toISOString().slice(0, 10)}`;
  return (
    <>
      <p>
        <strong>{heading}</strong>
      </p>
      <p className="hf-small board__muted">{when}</p>
      {moments ? (
        <Replay
          moments={moments}
          seats={view.reveal?.seats.map(({ seat }) => seat) ?? called}
          words={words}
          game={game}
        />
      ) : (
        <div className="board__buttons">
          <Button onClick={step}>{t("recap.replay.start")}</Button>
        </div>
      )}
      {failed ? (
        <p role="alert" className="board__problem">
          {t("recap.replay.failed")}
        </p>
      ) : null}
      <Notes notes={recap.notes} onWrite={recap.ran ? onWrite : undefined} />
      <Reveal reveal={view.reveal} words={words} game={game} />
      <section className="spaces__part" aria-labelledby="recap-story">
        <h2 id="recap-story" className="hf-heading">
          {t("recap.story")}
        </h2>
        <ol className="board__lines">
          {lines.map(({ text }, at) => (
            <li key={at}>{words.wording.say(text)}</li>
          ))}
        </ol>
      </section>
      {onChapters ? <Chapters onChapters={onChapters} words={words} /> : null}
      {recap.sharing && onShare ? <Share sharing={recap.sharing} onShare={onShare} /> : null}
      {recap.ran ? (
        <section className="spaces__part" aria-labelledby="recap-keep">
          <h2 id="recap-keep" className="hf-heading">
            {t("recap.keep.title")}
          </h2>
          <p className="history__narrow">{t("recap.keep.help")}</p>
          <div className="board__buttons">
            <Button
              onClick={() =>
                save(recapAsText(t, recap, words, [heading, when]), "text/plain", `${file}.txt`)
              }
            >
              {t("recap.keep.text")}
            </Button>
            <Button onClick={() => saveJson(recap, `${file}.json`)}>{t("recap.keep.data")}</Button>
          </div>
        </section>
      ) : null}
    </>
  );
}
