import type { Answer, DeadlineId, Line, Name, Prompt, SeatId, View } from "@hushfire/engine";
import type { Action, SetupChanges } from "@hushfire/engine/board";
import { Button, PromptControl } from "@hushfire/ui";
import { useContext, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { ModifiersInPlay } from "../game/ModifiersInPlay";
import { ChangesInPlay } from "../game/setup/ChangeList";
import type { Wording } from "../game/wording";
import { Countdown, type Clock } from "./Countdown";
import { GoBack } from "./GoBack";
import { Judged, judgedAbility } from "./Judged";
import { ASK_NARRATOR, asks, liedTo, Narrators, SWAP_NARRATORS } from "./Narrators";
import { NightCalls } from "./NightCalls";
import { NightSteps } from "./NightSteps";
import { Paused } from "./Paused";
import { NOTE_ABOUT, NotesAbout } from "./NotesAbout";
import { Players } from "./Players";
import { ReadySoFar } from "./ReadySoFar";
import { choicePrompts, recordPrompts } from "./records";
import { Reveal } from "./Reveal";
import { SeatPrompts, type SeatPrompt } from "./SeatPrompts";
import { ShowCard, type Card } from "./ShowCard";
import { StoryLog } from "./StoryLog";
import { Tracks } from "./Tracks";
import { Decisions } from "./Decisions";
import { Timers } from "./Timers";
import {
  loadDisplay,
  markTold,
  saveDisplay,
  track,
  type BoardDisplay,
  type OnPhones,
} from "./telling";
import { ToTell } from "./ToTell";
import { NarratorsByName, YouNarrate } from "./twoNarrators";
import { useHeading, useStoryAloud, useTableWords } from "./words";
import "./board.css";

/** A drop-in role, and the team it plays for unless the Narrator chooses another. */
export interface DropIn {
  role: Name;
  team: Name;
}

/** Where the players are: round this device, or each on their own. */
export type Whereabouts = "here" | "online";

const noPhones: OnPhones = new Map();

interface NarratorBoardProps {
  players: Whereabouts;
  view: View;
  lines: Line[];
  /** The players' names, in seat order. */
  names: string[];
  /** The game being played, such as `werewolf`, for its words. */
  game?: string | undefined;
  /** The words written in the game that the board has been given, by identifier. */
  texts?: Partial<Record<string, string>> | undefined;
  timer: Clock | undefined;
  canUndo: boolean;
  /** At a real table, the seats whose player has the game on a phone. */
  phones?: OnPhones;
  /** Seats whose player isn't connected. */
  away?: SeatId[];
  /** Why the last thing done was refused, if it was. */
  refused: Name | undefined;
  act: (action: Action) => void;
  /**
   * Seats someone new, where this device keeps the players' names. Without it, as in an online
   * room, people join by the room's link and the Narrator seats them from its waiting list.
   */
  join?: (name: string, after: SeatId | null) => void;
  /** The setup's drop-in roles, each with its own team, for giving a newcomer one. */
  dropIns?: DropIn[];
  /** Every team in the game's pack, for choosing a newcomer's. */
  teams?: Name[];
  /** The rule changes the game is played with. */
  modifiers?: readonly Name[] | undefined;
  /** What's changed of its setup. */
  changes?: SetupChanges | undefined;
  /** Called when a timer runs out, where this device keeps the time. */
  onTimeUp?: (deadline: DeadlineId) => void;
  /** Anything wrong with the device or the connection. */
  notice?: ReactNode;
  /** What's under the board, such as ending the game. */
  children: ReactNode;
}

/** What every part of the board needs. */
export interface BoardTools {
  players: Whereabouts;
  /** Where a player reads one of the things they're told, by its position in their list. */
  where: (seat: SeatId, item: number) => Whereabouts;
  /** The game being played, such as `werewolf`. */
  game?: string | undefined;
  wording: Wording;
  seatName: (seat: SeatId) => string;
  act: (action: Action) => void;
  /** Seats someone new, where the table can change. */
  join?: ((name: string, after: SeatId | null) => void) | undefined;
  /** Every name the game has had, so a newcomer's can't be mistaken for anyone's. */
  names: string[];
  /** The setup's drop-in roles, each with its own team. */
  dropIns: DropIn[];
  /** Every team in the game's pack. */
  teams: Name[];
  /** Whether to point out what players have been told that doesn't agree. */
  hints: boolean;
  /** Turns the screen into a card for one player. */
  show: (card: Card) => void;
}

/** A game in progress, with everything the Narrator can see and do. */
export function NarratorBoard(props: NarratorBoardProps) {
  const { players, view, lines, names, timer, canUndo, away = [], refused, act } = props;
  const { phones = noPhones } = props;
  const { onTimeUp, notice, children, game, texts, join, dropIns = [], teams = [] } = props;
  const { t } = useTranslation();
  const { table, narrator } = view;
  const words = useTableWords(names, game, texts);
  const { wording, seatName, promptWords } = words;
  const { heading, part } = useHeading(table, wording);
  const [card, setCard] = useState<Card>();
  const [display, setDisplay] = useState<BoardDisplay>(() => loadDisplay());
  const seats = narrator?.seats ?? [];
  const [kept, setTelling] = useState(() => track(undefined, seats));
  const where = (seat: SeatId, item: number) =>
    phones.get(seat)?.includes(item) ? "online" : players;
  // What's due changes with the view, so it's worked out as the view arrives. At a real table, whoever has a
  // phone has been told by it already.
  const telling = track(kept, seats)
    .due.filter(({ seat, item }) => phones.get(seat)?.includes(item))
    .reduce(markTold, track(kept, seats));
  if (telling !== kept) setTelling(telling);
  const aloud = (seat: SeatId, item: number) => {
    const entry = seats.find((s) => s.seat === seat)?.told[item];
    if (!entry) return [];
    const name = seatName(seat);
    const what =
      where(seat, item) === "here"
        ? wording.gesture(seat, entry.told)
        : wording.told(seat, entry.told);
    return [t(`board.tell.aloud.${where(seat, item)}`, { name, what })];
  };
  useStoryAloud(
    lines,
    words,
    { vote: table.vote },
    {
      about: telling.fresh,
      said: display.tell ? telling.fresh.flatMap((d) => aloud(d.seat, d.item)) : [],
    },
  );

  const people = useContext(NarratorsByName);
  const youNarrate = useContext(YouNarrate);

  if (!narrator) return null;

  const tools: BoardTools = {
    game,
    players,
    where,
    wording,
    seatName,
    act,
    join,
    names,
    dropIns,
    teams,
    hints: display.hints,
    show: setCard,
  };
  const keep = (change: Partial<BoardDisplay>) => {
    const next = { ...display, ...change };
    setDisplay(next);
    saveDisplay(next);
  };
  const answer = (prompt: Prompt, forSeat?: SeatId) => (given: Answer) =>
    act({
      answer: {
        prompt: prompt.id,
        answer: given,
        ...(forSeat === undefined ? {} : { forSeat }),
      },
    });

  const isDeal = (prompt: Prompt) =>
    prompt.label === "assign-role" || prompt.label === "swap-roles";
  // A judged ability's prompt sits with the buttons, its words above it, whatever its kind.
  const isJudged = (prompt: Prompt) => judgedAbility(prompt) !== undefined;
  const swap = narrator.prompts.find((p) => p.label === SWAP_NARRATORS);
  const buttons = narrator.prompts.filter(
    (p) => (p.kind === "acknowledge" && p.label !== SWAP_NARRATORS) || isJudged(p),
  );
  const deal = narrator.prompts.filter((p) => p.kind !== "acknowledge" && isDeal(p));
  const isRecord = (prompt: Prompt) => recordPrompts.includes(prompt.label);
  const isChoice = (prompt: Prompt) => choicePrompts.includes(prompt.label);
  // Hints are only ever on questions about what to tell a player.
  const asShown = display.hints
    ? narrator.prompts
    : narrator.prompts.map((prompt) => ({ ...prompt, hints: [] }));
  const choices = narrator.prompts.filter(isChoice);
  const isNote = (prompt: Prompt) =>
    typeof prompt.kind === "object" &&
    "write" in prompt.kind &&
    !isRecord(prompt) &&
    !isJudged(prompt);
  // A note about a player is written where that player is shown.
  const about = narrator.prompts.filter((p) => p.label === NOTE_ABOUT);
  const notes = narrator.prompts.filter((p) => isNote(p) && !about.includes(p));
  const records = narrator.prompts.filter(isRecord);
  const others = asShown.filter(
    (p) =>
      p.kind !== "acknowledge" &&
      !isJudged(p) &&
      !isDeal(p) &&
      !isNote(p) &&
      !isRecord(p) &&
      !isChoice(p),
  );
  const written = (id: string) => texts?.[id];

  // At night every seat has a prompt, so every phone looks the same. The Narrator
  // needs only the seats that are truly awake.
  const awake = narrator.night?.awake.filter((a) => a.role !== undefined).map((a) => a.seat);
  const asked: SeatPrompt[] = narrator.seats.flatMap(({ seat, you }) =>
    you.prompts
      .filter((p) => p.label !== "night-choice" || awake?.includes(seat))
      .filter((p) => p.label !== ASK_NARRATOR)
      .map((prompt) => ({ seat, prompt })),
  );
  // Two Narrators, one who lies: each player's choice has a place of its own, as it stands all game.
  const narratorSeats = narrator.seats.flatMap(({ seat, facts, you }) => {
    const prompt = you.prompts.find((p) => p.label === ASK_NARRATOR);
    const chosen = asks(facts);
    return prompt && chosen
      ? [{ seat, name: seatName(seat), asks: chosen, liedTo: liedTo(facts), prompt }]
      : [];
  });
  // Where two people play them, a question about what a player learns is for the one that player asks.
  const whose = ({ wording: { details } }: Prompt) => {
    const holder = details.holder;
    if (holder === undefined || holder === "nothing" || !("seat" in holder)) return undefined;
    const seat = narratorSeats.find((s) => s.seat === holder.seat);
    const person = seat && people[seat.asks];
    if (!seat || person === undefined) return undefined;
    return seat.asks === youNarrate
      ? t("board.narrators.forYou", { name: seat.name })
      : t("board.narrators.forOther", { name: seat.name, narrator: person });
  };
  const reading = asked.filter((a) => a.prompt.label === "see-role");
  const rest = asked.filter((a) => a.prompt.label !== "see-role");

  const waiting = rest.filter((a) => a.prompt.current === undefined).map((a) => a.seat);
  const seatPrompts = (
    <SeatPrompts
      asked={rest}
      tools={tools}
      words={promptWords}
      onAnswer={({ seat, prompt }, given) => answer(prompt, seat)(given)}
    />
  );

  return (
    <div className="board">
      <header className="board__head">
        <div>
          {part ? <p className="hf-label board__part">{part}</p> : null}
          <h1 className="hf-title">{heading}</h1>
        </div>
        {timer ? (
          <Countdown
            timer={timer}
            onEnd={onTimeUp}
            label={wording.optional(`deadline-${timer.id}`)}
          />
        ) : null}
      </header>
      <p className="hf-small board__muted">{t("board.game.private")}</p>
      {notice}
      <Paused table={table} onPause={(pause) => act(pause ? "pause" : "resume")} />
      {refused ? (
        <p role="alert" className="board__problem">
          {wording.say({ key: `refused-${refused}`, fallback: "refused-not-now", details: {} })}
        </p>
      ) : null}
      {narrator.warnings.length > 0 ? (
        <ul className="board__warnings">
          {narrator.warnings.map((text, i) => (
            <li key={i}>{wording.say(text)}</li>
          ))}
        </ul>
      ) : null}

      <Reveal reveal={view.reveal} words={words} game={game} />
      <div className="board__columns">
        <section className="board__now" aria-labelledby="board-now">
          <h2 id="board-now" tabIndex={-1} className="hf-heading">
            {t("board.game.now")}
          </h2>
          <Tracks table={table} wording={wording} />
          <ReadySoFar table={table} wording={wording} />
          {display.tell ? (
            <ToTell
              due={telling.due}
              seats={narrator.seats}
              tools={tools}
              onDone={(due) => setTelling((now) => markTold(now, due))}
            />
          ) : null}
          {players === "here" ? (
            <NightCalls night={table.night} wording={wording} aloud={display.calls} />
          ) : null}
          {narrator.night ? <NightSteps night={narrator.night} tools={tools} /> : null}
          {reading.length > 0 ? (
            <div className="board__reading">
              <p>
                {t("board.roles.left", {
                  count: reading.length,
                  names: wording.list(reading.map((r) => seatName(r.seat))),
                })}
              </p>
              <div className="board__buttons">
                {players === "here" ? (
                  <Button variant="primary" onClick={() => setCard({ kind: "roles" })}>
                    {t("board.roles.pass")}
                  </Button>
                ) : null}
                <Button
                  onClick={() => {
                    for (const { seat, prompt } of reading) answer(prompt, seat)("acknowledge");
                  }}
                >
                  {t("board.roles.known")}
                </Button>
              </div>
            </div>
          ) : null}
          {rest.length > 0 && players === "here" ? seatPrompts : null}
          {rest.length > 0 && players === "online" ? (
            <div className="board__asked">
              <p>
                {waiting.length > 0
                  ? t("board.asked.waitingFor", { names: wording.list(waiting.map(seatName)) })
                  : t("board.asked.done")}
              </p>
              <details className="board__more">
                <summary>{t("board.asked.instead")}</summary>
                {seatPrompts}
              </details>
            </div>
          ) : null}
          {others.map((prompt) => {
            const to = whose(prompt);
            return (
              <div key={prompt.id}>
                {to === undefined ? null : <p>{to}</p>}
                <PromptControl
                  prompt={prompt}
                  say={wording.say}
                  seatName={seatName}
                  words={promptWords}
                  onAnswer={answer(prompt)}
                />
              </div>
            );
          })}
          <div className="board__buttons">
            {buttons.map((prompt) => {
              const control = (
                <PromptControl
                  key={prompt.id}
                  prompt={prompt}
                  say={wording.say}
                  seatName={seatName}
                  words={promptWords}
                  written={written}
                  onAnswer={answer(prompt)}
                />
              );
              const ability = judgedAbility(prompt);
              const words = ability === undefined ? undefined : wording.help("ability", ability);
              return words === undefined ? (
                control
              ) : (
                <Judged key={prompt.id} words={words}>
                  {control}
                </Judged>
              );
            })}
          </div>
          {deal.length > 0 ? (
            <details className="board__more">
              <summary>{t("board.game.byHand")}</summary>
              {deal.map((prompt) => (
                <PromptControl
                  key={prompt.id}
                  prompt={prompt}
                  say={wording.say}
                  seatName={seatName}
                  words={promptWords}
                  onAnswer={answer(prompt)}
                />
              ))}
            </details>
          ) : null}
          {notes.length > 0 ? (
            <details className="board__more">
              <summary>{t("board.game.notes")}</summary>
              {notes.map((prompt) => (
                <PromptControl
                  key={prompt.id}
                  prompt={prompt}
                  say={wording.say}
                  seatName={seatName}
                  words={promptWords}
                  written={written}
                  onAnswer={answer(prompt)}
                />
              ))}
            </details>
          ) : null}
          {choices.length > 0 ? (
            <details className="board__more" data-part="choices">
              <summary>{t("board.game.choices")}</summary>
              {choices.map((prompt) => (
                <PromptControl
                  key={prompt.id}
                  prompt={prompt}
                  say={wording.say}
                  seatName={seatName}
                  words={promptWords}
                  onAnswer={answer(prompt)}
                />
              ))}
            </details>
          ) : null}
          {narratorSeats.length > 0 ? (
            <details className="board__more" data-part="narrators">
              <summary>{t("board.narrators.title")}</summary>
              <Narrators
                seats={narratorSeats}
                you={youNarrate}
                swap={swap}
                narratorName={(n) => wording.name("narrator", n)}
                onSwitch={(s, n) => answer(s.prompt, s.seat)({ options: [n] })}
                onSwap={(p) => answer(p)("acknowledge")}
              />
            </details>
          ) : null}
          {records.length > 0 ? (
            <details className="board__more" data-part="records">
              <summary>{t("board.game.records")}</summary>
              {records.map((prompt) => (
                <PromptControl
                  key={prompt.id}
                  prompt={prompt}
                  say={wording.say}
                  seatName={seatName}
                  words={promptWords}
                  written={written}
                  onAnswer={answer(prompt)}
                />
              ))}
            </details>
          ) : null}
          <GoBack
            lines={lines}
            back={narrator.back}
            canUndo={canUndo}
            refused={refused}
            tools={tools}
          />
          <ModifiersInPlay modifiers={props.modifiers} wording={wording} />
          <ChangesInPlay changes={props.changes} wording={wording} />
          {narrator.timers && table.status !== "ended" ? (
            <details className="board__more" data-part="timers">
              <summary>{t("board.timers.title")}</summary>
              <Timers timers={narrator.timers} wording={wording} act={act} />
            </details>
          ) : null}
          {narrator.decisions && table.status !== "ended" ? (
            <details className="board__more" data-part="decisions">
              <summary>{t("board.decisions.title")}</summary>
              <Decisions decisions={narrator.decisions} wording={wording} act={act} />
            </details>
          ) : null}
          <details className="board__more">
            <summary>{t("board.display.title")}</summary>
            <label className="board__check">
              <input
                type="checkbox"
                checked={display.tell}
                onChange={(event) => keep({ tell: event.target.checked })}
              />
              {t("board.display.tell")}
            </label>
            <label className="board__check">
              <input
                type="checkbox"
                checked={display.hints}
                onChange={(event) => keep({ hints: event.target.checked })}
              />
              {t("board.display.hints")}
            </label>
            {players === "here" ? (
              <label className="board__check">
                <input
                  type="checkbox"
                  checked={display.calls}
                  onChange={(event) => keep({ calls: event.target.checked })}
                />
                {t("board.display.calls")}
              </label>
            ) : null}
          </details>
        </section>

        <Players
          table={table}
          narrator={narrator}
          away={away}
          phones={phones}
          tools={tools}
          notes={(seat) => (
            <NotesAbout
              // A new box for each player, so one's half-written note isn't kept for the next.
              key={seat}
              seat={seat}
              seats={table.seats.map((at) => at.seat)}
              lines={lines}
              prompts={about}
              tools={tools}
              words={promptWords}
              onAnswer={(prompt, given) => answer(prompt)(given)}
            />
          )}
        />
        <StoryLog lines={lines} wording={wording} seatName={seatName} />
      </div>

      {children}
      {card ? (
        <ShowCard
          card={card}
          seats={narrator.seats}
          tools={tools}
          onClose={() => setCard(undefined)}
        />
      ) : null}
    </div>
  );
}
