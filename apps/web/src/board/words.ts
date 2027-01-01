import type { Line, SeatId, Table, Vote } from "@hushfire/engine";
import { useAnnounce, type PromptWords } from "@hushfire/ui";
import { useCallback, useContext, useEffect, useMemo, useRef } from "react";
import { useTranslation } from "react-i18next";
import { usePromptWords } from "../game/usePromptWords";
import { createWording, type Wording } from "../game/wording";
import { useStoryTelling, useVoteTelling } from "../settings/SettingsProvider";
import { NarratorsByName } from "./twoNarrators";
import { follow, isRead, type Followed } from "./voteAloud";

/** A game's words at one table. */
export interface TableWords {
  wording: Wording;
  seatName: (seat: SeatId) => string;
  promptWords: PromptWords;
}

/** No words written yet. */
const noTexts: Partial<Record<string, string>> = {};

/**
 * A game's words, such as `werewolf`'s, for a table whose players have these names, in seat order,
 * in the language of the app's own text. `texts` are the words written in the game that this
 * screen has been given, by identifier.
 */
export function useTableWords(
  names: string[],
  game?: string,
  texts: Partial<Record<string, string>> = noTexts,
): TableWords {
  const { t, i18n } = useTranslation();
  const { language } = i18n;
  // Names seldom change, but the list is often a new one.
  const key = JSON.stringify(names);
  const seatName = useCallback(
    (seat: SeatId) => (JSON.parse(key) as string[])[seat] ?? t("table.seatNumber", { n: seat + 1 }),
    [key, t],
  );
  const people = useContext(NarratorsByName);
  const wording = useMemo(
    () =>
      createWording(
        seatName,
        game,
        language,
        (id) => texts[id],
        (narrator) => people[narrator],
      ),
    [seatName, game, language, texts, people],
  );
  const promptWords = usePromptWords(wording, seatName);
  return useMemo(() => ({ wording, seatName, promptWords }), [wording, seatName, promptWords]);
}

/** Where the game is: a heading, and which night or day it is. */
export function useHeading(table: Table, wording: Wording): { heading: string; part?: string } {
  const { t } = useTranslation();
  let heading = table.phase ? wording.name("phase", table.phase) : "";
  if (table.status === "ended") {
    heading = table.winner
      ? wording.say({ key: "team-won", details: { team: { name: table.winner } } })
      : wording.say({ key: "game-ended", details: {} });
  }
  if (table.night) return { heading, part: t("board.game.night", table.night) };
  if (table.day) return { heading, part: t("board.game.day", { day: table.day }) };
  return { heading };
}

/** More to read out with the story: what it's about, which changes when there's more, and the words. */
export interface MoreAloud {
  about: object;
  said: string[];
}

/** The open vote, and who's listening if they have a seat. */
export interface VoteHeard {
  vote: Vote | undefined;
  you?: SeatId | undefined;
}

/**
 * Screen readers hear each new line of the story, as everyone else reads it, but for as much of a vote
 * as they've asked for. Then anything more, such as what the Narrator has to tell a player. One
 * message, so neither cuts off the other.
 */
export function useStoryAloud(
  lines: Line[],
  { wording, seatName }: TableWords,
  { vote, you }: VoteHeard,
  more?: MoreAloud,
) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const telling = useVoteTelling();
  const story = useStoryTelling();
  const heard = useRef(lines.length);
  const heardMore = useRef(more?.about);
  // Someone who comes in halfway starts from the count as it is.
  const followed = useRef<Followed>({ counted: vote?.ballots.length ?? 0, turn: false });
  useEffect(() => {
    const news = lines.slice(heard.current).filter((line) => isRead(line, telling, you, story));
    heard.current = lines.length;
    const said = news.map(({ text, to }) =>
      to.length > 0
        ? `${t("board.story.to", { names: wording.list(to.map(seatName)) })} ${wording.say(text)}`
        : wording.say(text),
    );
    const { now, news: ofVote } = follow(followed.current, vote, you, telling);
    followed.current = now;
    for (const item of ofVote) {
      if (item === "turn") {
        said.push(t("board.voting.turn"));
        continue;
      }
      const { cast, of, ahead, needed } = item;
      if (!ahead) {
        said.push(t("board.voting.cast", { cast, of }));
      } else if ("yes" in ahead) {
        const count = ahead.yes;
        said.push(
          needed === undefined
            ? t("board.voting.yes", { count })
            : t("board.voting.yesNeeded", { count, needed }),
        );
      } else {
        const names = wording.list(ahead.seats.map(seatName));
        const key = ahead.seats.length > 1 ? "board.voting.level" : "board.voting.ahead";
        said.push(t(key, { names, count: ahead.votes }));
      }
    }
    if (more && more.about !== heardMore.current) said.push(...more.said);
    heardMore.current = more?.about;
    if (said.length > 0) announce(said.join(" "));
  }, [announce, lines, more, seatName, story, t, telling, vote, wording, you]);
}
