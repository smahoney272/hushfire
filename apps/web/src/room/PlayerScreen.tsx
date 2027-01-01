import type { Aid, Line, Name, Prompt, PromptAnswer, SeatId, Told, View } from "@hushfire/engine";
import { Button, PromptControl } from "@hushfire/ui";
import { useContext, type ComponentProps, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Countdown, type Clock } from "../board/Countdown";
import { Paused } from "../board/Paused";
import { ReadySoFar } from "../board/ReadySoFar";
import { Reveal } from "../board/Reveal";
import { StoryLog } from "../board/StoryLog";
import { Tracks } from "../board/Tracks";
import { trueNames, TruthNow } from "../board/TruthNow";
import { useHeading, useStoryAloud, useTableWords, type TableWords } from "../board/words";
import { ModifiersInPlay } from "../game/ModifiersInPlay";
import { RoleRules } from "../game/RoleRules";
import { factsOf } from "../game/library";
import { Cover, useCover } from "../shared/Cover";
import { SheetLink } from "../role-sheet/SheetLink";
import { fromProjection } from "../table/model";
import { TableViews } from "../table/TableViews";
import type { ChatState, Saying } from "./chat/chat";
import { WhisperTo } from "./chat/whispering";
import { ShareNotes } from "./notes/ShareNotes";
import { WhoClaims } from "./notes/WhoClaims";
import type { Notes } from "./notes/notes";
import { Leading } from "./Leading";
import { publicStatus } from "./publicStatus";
import { useFocus } from "./useFocus";
import { useWake } from "./useWake";
import { GameNote, SeatNote, type Suspect } from "./notes/SeatNote";
import { RemindMe } from "./RemindMe";

interface PlayerScreenProps {
  view: View;
  lines: Line[];
  names: string[];
  /** The game being played, such as `werewolf`, for its words. */
  game?: string | undefined;
  /** The rule changes the game is played with. */
  modifiers?: readonly Name[] | undefined;
  /** The roles its setup leaves out. */
  leftOut?: readonly Name[] | undefined;
  away: SeatId[];
  timer: Clock | undefined;
  /** The room, if it's online, so they can be reminded of a long timer. */
  room?: string | undefined;
  refused: Name | undefined;
  notice: ReactNode;
  onAnswer: (answer: PromptAnswer) => void;
  /** Nothing can be sent now. */
  offline: boolean;
  /** Starts a report about whoever is in a seat. */
  onReport: (seat: SeatId) => void;
  /** Whether the rules run the game, with nobody who sees everything. */
  rules?: boolean;
  /** Pauses the game or carries on, for its host. */
  onPause?: ComponentProps<typeof Paused>["onPause"];
  /** The chat, for what players claim in it. */
  chat?: ChatState | undefined;
  /** What this player has noted for themself, and how to change it. Nobody else is told. */
  notes?: { now: Notes; change: (notes: Notes) => void; roles: readonly Name[] } | undefined;
  /** The aids the room is without. */
  without?: readonly Aid[] | undefined;
  /** Writes to the whole room, where this player can once the game is over. */
  onShare?: ((words: string) => Promise<Saying>) | undefined;
  /** Whether whoever sees this only watches, and may be following a player or shown everything. */
  watches?: boolean;
  /** More to do at this table, such as asking to pause. */
  children?: ReactNode;
}

/** One player's own view of the game. The server sends only what they may know. */
export function PlayerScreen(props: PlayerScreenProps) {
  const { view, lines, names, away, timer, refused, notice, onAnswer, offline } = props;
  const { rules = false, notes, without = [], watches = false } = props;
  const { t } = useTranslation();
  const whispers = useContext(WhisperTo);
  const { table, you } = view;
  const cover = useCover(`${table.phase ?? ""}-${table.day ?? ""}`);
  const { covered } = cover;
  const { on: focused, leave, heading: now, follow } = useFocus(view, covered || watches);
  const openLines = lines.filter(({ to }) => to.length === 0);
  const asks = useWake(table.night);
  const words = useTableWords(names, props.game);
  const { wording, seatName, promptWords } = words;
  const { heading, part } = useHeading(table, wording);
  // Whatever they've asked to see, nothing private is read aloud where others might hear.
  useStoryAloud(cover.on ? openLines : lines, words, { vote: table.vote, you: you?.seat });

  const dead = you && table.seats.some((s) => s.seat === you.seat && !s.alive);
  const model = fromProjection(table, {
    you: you?.seat,
    name: seatName,
    status: (seat, state) =>
      [
        ...publicStatus(t, seat, state, table, words),
        ...(away.includes(seat.seat) ? [t("board.players.away")] : []),
        ...(covered ? [] : thought(seat.seat)),
        ...truth(seat.seat),
      ].join(" · "),
  });
  const living = model.seats.filter((s) => s.state !== "dead").length;
  const prompts = you?.prompts ?? [];
  const busy = offline || watches || table.paused !== undefined;
  return (
    <div className={focused ? "board board--focus" : "board"} {...follow}>
      <header className="board__head">
        <div>
          {part ? <p className="hf-label board__part">{part}</p> : null}
          <h1 className="hf-title">{heading}</h1>
        </div>
        {timer ? (
          <div>
            <Countdown timer={timer} label={wording.optional(`deadline-${timer.id}`)} />
            {props.room === undefined ? null : <RemindMe timer={timer} room={props.room} />}
          </div>
        ) : null}
      </header>
      {notice}
      <Paused table={table} onPause={props.onPause} rules={rules} />
      {refused ? (
        <p role="alert" className="board__problem">
          {wording.say({ key: `refused-${refused}`, fallback: "refused-not-now", details: {} })}
        </p>
      ) : null}
      <Reveal reveal={view.reveal} words={words} game={props.game} />
      <div className="board__columns">
        <section ref={asks} className="board__now" aria-labelledby="player-now">
          <h2 ref={now} id="player-now" className="hf-heading" tabIndex={-1}>
            {t("board.game.now")}
          </h2>
          {dead && table.status === "playing" ? <p>{t("room.player.dead")}</p> : null}
          <Cover what={t("streaming.what.yours")} cover={cover}>
            {prompts.map((prompt) => (
              <PromptControl
                key={prompt.id}
                prompt={prompt}
                say={wording.say}
                seatName={seatName}
                words={promptWords}
                busy={busy}
                onAnswer={(answer) => onAnswer({ prompt: prompt.id, answer })}
              />
            ))}
            {/* After what's asked, so that nothing moves under a finger when it comes or goes. */}
            {focused ? (
              <div className="board__buttons">
                <Button onClick={leave}>{t("room.player.table")}</Button>
              </div>
            ) : null}
            {prompts.length === 0 && !watches ? (
              <p>
                {t(
                  table.status !== "ended"
                    ? "room.player.nothing"
                    : rules
                      ? "room.player.endedRules"
                      : "room.player.ended",
                )}
              </p>
            ) : null}
            {you?.byHand ? (
              <p className="hf-small board__muted">
                {t("room.player.byHand", {
                  what: wording.list(you.byHand.map((use) => t(`room.player.uses.${use}`))),
                })}
              </p>
            ) : null}
            {you ? (
              <Known
                seat={you.seat}
                told={you.told}
                words={words}
                rules={rules}
                game={props.game}
              />
            ) : null}
          </Cover>
          {view.narrator ? <TruthNow narrator={view.narrator} words={words} /> : null}
          <ModifiersInPlay modifiers={props.modifiers} wording={wording} />
        </section>
        <section className="board__players" aria-labelledby="player-players" hidden={focused}>
          <h2 id="player-players" className="hf-heading">
            {t("board.players.title")}
          </h2>
          <Tracks table={table} wording={wording} />
          <ReadySoFar table={table} wording={words.wording} />
          <Leading table={table} wording={wording} />
          <TableViews
            model={model}
            game={props.game}
            level={3}
            selected={you?.seat}
            quiet={focused}
            detail={({ seat, name }) =>
              seat === you?.seat ? null : (
                <>
                  <div className="board__buttons">
                    {(covered ? [] : prompts)
                      .filter((prompt) => picksOne(prompt, seat))
                      .map(({ id, wording: asks }) => (
                        <Button
                          key={id}
                          disabled={busy}
                          onClick={() => onAnswer({ prompt: id, answer: { seats: [seat] } })}
                        >
                          {t("room.player.choose", { asks: wording.say(asks), name })}
                        </Button>
                      ))}
                    {whispers?.seats.includes(seat) ? (
                      <Button onClick={() => whispers.start(seat)}>
                        {t("chat.whisper.start", { name })}
                      </Button>
                    ) : null}
                  </div>
                  {notes && !covered ? (
                    <SeatNote
                      key={seat}
                      name={name}
                      notes={notes.now.seats[seat] ?? {}}
                      suspects={suspects()}
                      onChange={(noted) =>
                        notes.change({
                          ...notes.now,
                          seats: { ...notes.now.seats, [seat]: noted },
                        })
                      }
                    />
                  ) : null}
                  <div className="board__buttons">
                    <Button onClick={() => props.onReport(seat)}>
                      {t("report.person", { name })}
                    </Button>
                  </div>
                </>
              )
            }
            centre={
              <span className="circle__fire-text">
                {t("table.living", { alive: living, seats: model.seats.length })}
              </span>
            }
          />
        </section>
        {focused ? null : (
          <StoryLog lines={covered ? openLines : lines} wording={wording} seatName={seatName} />
        )}
      </div>
      {notes && !covered && props.onShare && table.status === "ended" ? (
        <ShareNotes
          notes={notes.now}
          seats={table.seats.map(({ seat }) => seat)}
          words={words}
          offline={offline}
          send={props.onShare}
        />
      ) : null}
      {notes && !focused && !covered ? (
        <GameNote
          words={notes.now.words ?? ""}
          onChange={(said) => notes.change({ ...notes.now, words: said })}
        />
      ) : null}
      {you && props.chat && !focused && !covered && !without.includes("claims") ? (
        <WhoClaims chat={props.chat} words={words} seats={table.seats.map(({ seat }) => seat)} />
      ) : null}
      {props.children}
      {props.game ? <SheetLink game={props.game} leftOut={props.leftOut} /> : null}
    </div>
  );

  /** What anyone could be, for this player's notes. */
  function suspects(): Suspect[] {
    const teams = factsOf(props.game)?.teams ?? [];
    return [
      ...teams.map((team) => ({
        of: "team" as const,
        name: team,
        called: wording.name("team", team),
      })),
      ...(notes?.roles ?? []).map((role) => ({
        of: "role" as const,
        name: role,
        called: wording.name("role", role),
      })),
    ];
  }

  /** What someone really is, for whoever is shown it. */
  function truth(seat: SeatId): string[] {
    const real = view.narrator?.seats.find((one) => one.seat === seat);
    return real ? trueNames(real.facts, words) : [];
  }

  /** What this player thinks someone is, in words. */
  function thought(seat: SeatId): string[] {
    const mark = notes?.now.seats[seat]?.mark;
    if (!mark) return [];
    const what = wording.name(mark.of, mark.name);
    return [t(mark.sure ? "notes.mark.isSure" : "notes.mark.suspects", { what })];
  }
}

/** Whether tapping one seat can answer a prompt whole, such as nominating them. */
function picksOne({ kind, current, canChange }: Prompt, seat: SeatId): boolean {
  if (typeof kind !== "object" || !("choose-seats" in kind)) return false;
  const { least, most, choices } = kind["choose-seats"];
  return least <= 1 && most === 1 && choices.includes(seat) && (!current || canChange);
}

/** What this player has been told, their role first. */
function Known({
  seat,
  told,
  words,
  rules,
  game,
}: {
  seat: SeatId;
  told: Told[];
  words: TableWords;
  rules: boolean;
  game: string | undefined;
}) {
  const { t } = useTranslation();
  const { wording } = words;
  if (told.length === 0) return null;
  // A hand is told again whenever it changes, and only the last is what they hold.
  const isHand = ({ about, value }: Told) =>
    about !== "game" && about.seat === seat && typeof value === "object" && "list" in value;
  const known = told.filter(
    (item, i) => !isHand(item) || !told.slice(i + 1).some((t) => isHand(t) && t.fact === item.fact),
  );
  const found = told.findLast(
    ({ about, fact }) => fact === "role" && about !== "game" && about.seat === seat,
  )?.value;
  const role = typeof found === "object" && "name" in found ? found.name : undefined;
  return (
    <details className="board__more" open>
      <summary>{t("room.player.known")}</summary>
      <p className="hf-small board__muted">
        {t(rules ? "room.player.privateRules" : "room.player.private")}
      </p>
      <ul className="room__known">
        {known.map((item, i) => (
          <li key={i}>{wording.told(seat, item)}</li>
        ))}
      </ul>
      {role !== undefined && game !== undefined ? (
        <RoleRules game={game} role={role} wording={wording} />
      ) : null}
    </details>
  );
}
