import type { SeatId } from "@hushfire/engine";
import { Button, useAnnounce } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react";
import { useTranslation } from "react-i18next";
import { useOffered } from "../account/useOffered";
import { NarratorBoard } from "../board/NarratorBoard";
import { SheetLink } from "../role-sheet/SheetLink";
import { usePageTitle } from "../shared/usePageTitle";
import { isTurnedAway, isTurnedAwayFrom, turnAway, turnAwayFrom } from "../account/age";
import { AgeScreen, TurnedAway } from "../account/AgeScreen";
import { useAccount } from "../account/AccountProvider";
import { connectionTicket } from "../account/api";
import type { AccountRoom } from "../account/generated/protocol";
import { usePacks } from "../game/library";
import { instance } from "../instance";
import { useAccountRooms } from "../account/useAccountRooms";
import { StatementText } from "../moderation/StatementText";
import { joinRoom, watchRoom } from "./api";
import { AskPause } from "./AskPause";
import { AsYourAccount } from "./AsYourAccount";
import { ReportMessage } from "./chat/ReportMessage";
import { whoIsHere } from "./chat/mentions";
import { WithChat } from "./chat/WithChat";
import { CloseRoom } from "./CloseRoom";
import { clockOf } from "./clock";
import { RoomConnection } from "./connection";
import type { Born, ChatMessage, JoinError, LobbyPerson, Reported } from "./generated/protocol";
import { FilmsInSeats, SeatedPeople, noFilms } from "../table/seated";
import type { Candidate } from "./Choose";
import { HostPanel } from "./HostPanel";
import { IntroductionForm } from "./IntroductionForm";
import { KeepSeat } from "./KeepSeat";
import { forgetRoom, joinedRooms, rememberRoom } from "./keys";
import { Cover, useCover } from "../shared/Cover";
import { LobbyScreen } from "./LobbyScreen";
import { LockRoom } from "./LockRoom";
import { Narrators } from "./Narrators";
import { useNightPhone } from "./useNightPhone";
import { useTimeWarnings } from "./useTimeWarnings";
import { TwoNarrators } from "./TwoNarrators";
import { NightFalls } from "../board/NightFalls";
import { isRoomsOwn } from "./chat/chat";
import { forgetDrafts } from "./chat/drafts";
import { useHiding } from "./chat/hidden";
import { forgetNotes, useNotes } from "./notes/notes";
import { PlayerScreen } from "./PlayerScreen";
import { ReportPanel, type Reportable } from "./ReportPanel";
import { RoomSignIn } from "./RoomSignIn";
import { SendOut } from "./SendOut";
import { updateApp, useUpdating } from "../shared/updating";
import { useStepFocus } from "../shared/useStepFocus";
import { Thank } from "./Thank";
import { OfferedSeats } from "./OfferedSeats";
import { CorrectedNote, PutRight } from "./PutRight";
import { WaitingList } from "./WaitingList";
import { DecisionLink, Warnings } from "./Warnings";
import { DiscordPanel } from "./discord/DiscordPanel";
import { VoicePanel } from "./voice/VoicePanel";
import { Watched } from "./Watched";
import { Followers, useShownWords } from "./watching/SeeMore";
import "../board/board.css";
import "./room.css";

interface RoomScreenProps {
  /** The end of the room's invite link, or of its watch link. */
  room: string;
  /** Whether it's the watch link. */
  watches?: boolean;
}

/** A room, from its invite link or its watch link to the end of the game. */
export function RoomScreen({ room, watches = false }: RoomScreenProps) {
  const { t } = useTranslation();
  usePageTitle(t("room.title"));
  const [key, setKey] = useState(() => joined(room, watches)?.key);
  const [arrived, setArrived] = useState(false);
  const { rooms, add } = useAccountRooms();
  // Signed in, on a device that never joined, they take the place their account has here.
  const mine = !watches && (rooms?.some((r) => r.room === room) ?? false);
  if (key !== undefined || mine) {
    return (
      <Joined
        // Another way in is another connection.
        key={key === undefined ? "account" : "device"}
        room={room}
        watches={watches}
        secret={key}
        arrived={arrived || key === undefined}
        rooms={rooms}
        onKept={add}
      />
    );
  }
  return (
    <JoinSteps
      room={room}
      watches={watches}
      onJoined={(joined, name) => {
        // Signed in, they came as their account.
        if (!watches) add({ room, name });
        setArrived(true);
        setKey(joined);
      }}
    />
  );
}

/** This device's place in a room, if it has one from the same kind of link. */
const joined = (room: string, watches: boolean) =>
  joinedRooms().find((r) => r.room === room && (r.watches ?? false) === watches);

/** Where someone is in joining: the age screen, then their name, unless they're turned away. */
type JoinStep =
  | { at: "age"; problem?: boolean }
  | { at: "name"; born: Born }
  | { at: "away"; from: "here" | "room" };

/** The age screen, then a name. The age goes with the name, so it's checked against the room. */
function JoinSteps({
  room,
  watches,
  onJoined,
}: {
  room: string;
  watches: boolean;
  onJoined: (key: string, name: string) => void;
}) {
  const { t } = useTranslation();
  const { state: account } = useAccount();
  const offered = useOffered("room");
  const [step, setStep] = useState<JoinStep>(() => {
    if (isTurnedAway()) return { at: "away", from: "here" };
    if (isTurnedAwayFrom(room)) return { at: "away", from: "room" };
    return { at: "age" };
  });
  const signedIn = account.status === "signed-in";
  const skipAge = signedIn && !(step.at === "age" && step.problem);
  const focusKey =
    step.at === "away"
      ? "away"
      : skipAge
        ? "name"
        : account.status === "loading"
          ? "loading"
          : step.at;
  const screen = useStepFocus<HTMLDivElement>(focusKey);

  const refused = (reason: JoinError) => {
    if (reason === "refused") {
      turnAway();
      setStep({ at: "away", from: "here" });
    } else if (reason === "audience") {
      turnAwayFrom(room);
      setStep({ at: "away", from: "room" });
    } else if (reason === "bad-date") {
      setStep({ at: "age", problem: true });
    } else return false;
    return true;
  };

  let content: ReactNode;
  if (step.at === "away") {
    content = <TurnedAway message={t(`room.age.${step.from}`)} />;
  } else if (account.status === "loading") {
    content = (
      <div className="board">
        <h1 className="hf-title">{t(watches ? "room.watch.join.title" : "room.join.title")}</h1>
        <p role="status">{t("spaces.loading")}</p>
      </div>
    );
  } else if (skipAge || step.at === "name") {
    const born = step.at === "name" ? step.born : undefined;
    const showInlineAccount = !watches && signedIn && !offered.name?.trim();
    content = (
      <div className="board">
        <h1 className="hf-title">{t(watches ? "room.watch.join.title" : "room.join.title")}</h1>
        <p>{t(watches ? "room.watch.join.lead" : "room.join.lead")}</p>
        <IntroductionForm
          go={t(watches ? "room.watch.join.go" : "room.join.go")}
          offered={offered}
          compact={watches ? undefined : "join"}
          send={(who) => (watches ? watchRoom : joinRoom)(room, { who, ...(born ? { born } : {}) })}
          watches={watches}
          onRefused={refused}
          onJoined={(joined, name) => {
            rememberRoom({ ...joined, name, ...(watches && { watches }) });
            onJoined(joined.key, name);
          }}
        >
          {showInlineAccount ? <AsYourAccount /> : null}
        </IntroductionForm>
      </div>
    );
  } else {
    content = (
      <AgeScreen
        title={t(watches ? "room.watch.join.age" : "room.age.joinTitle")}
        problem={step.problem}
        onAnswer={(born) => setStep({ at: "name", born })}
      />
    );
  }
  return <div ref={screen}>{content}</div>;
}

interface JoinedProps {
  room: string;
  /** Whether they watch, so `room` is the end of the watch link. */
  watches: boolean;
  /** This device's key, unless it's here as the signed-in account. */
  secret: string | undefined;
  /** They've just joined, from a form on this page, so the room's first screen takes the focus. */
  arrived?: boolean;
  /** The rooms the signed-in account is in, once that's known. */
  rooms: AccountRoom[] | undefined;
  onKept: (room: AccountRoom) => void;
}

function Joined({ room, watches, secret, arrived = false, rooms, onKept }: JoinedProps) {
  const { t } = useTranslation();
  const shownWords = useShownWords();
  const { signedOut } = useAccount();
  const [signingIn, setSigningIn] = useState(false);
  const back = useCallback(() => setSigningIn(false), []);
  const [films, setFilms] = useState(noFilms);
  const board = useCover();
  // Set while they're reporting, with whom or what they started from.
  const [reporting, setReporting] = useState<{ about?: Reported; message?: ChatMessage }>();
  const opener = useRef<Element>(null);
  const startReporting = (from: { about?: Reported; message?: ChatMessage }) => {
    opener.current = document.activeElement;
    setReporting(from);
  };
  const report = (about?: Reported) => startReporting(about ? { about } : {});
  const stopReporting = () => {
    setReporting(undefined);
    // Back to where they were, if it's still there.
    const from = opener.current;
    const heading = screen.current?.querySelector("h1");
    if (from instanceof HTMLElement && from.isConnected && from !== document.body) from.focus();
    else heading?.focus();
  };
  const connection = useMemo(() => {
    if (secret !== undefined) return new RoomConnection(room, { key: secret }, watches);
    return new RoomConnection(room, {
      ticket: async () => {
        const answer = await connectionTicket();
        if (answer.ok) return answer.value.ticket;
        // Signed out somewhere else, so this device isn't anyone here any more.
        if (answer.reason === "signed-out") signedOut();
        return undefined;
      },
    });
  }, [room, secret, signedOut, watches]);
  const state = useSyncExternalStore(connection.subscribe, connection.state);
  const { link, lobby, game, table, waiting, refused, closed, outdated, narrator } = state;
  const updating = useUpdating(outdated === "screen");
  // Only an in-person game's room says whether the Narrator's board is there.
  useNightPhone(narrator !== undefined, game?.view.table.night);
  // At a real table everyone hears the same clock, and one device is enough.
  useTimeWarnings(narrator === undefined ? clockOf(state) : undefined);
  const { statement, warnings, locked, chat, narrators, decided, asks, offered, begun, corrected } =
    state;
  const { ask } = connection;

  useEffect(() => {
    // Open in too many places, they're still in the room. A moderator's decision can be undone.
    if (closed && closed !== "elsewhere" && closed !== "moderated") {
      forgetRoom(room);
      forgetNotes(room);
      forgetDrafts();
    }
  }, [closed, room]);
  const { notes, change: note } = useNotes(room, table?.room.number);
  const hiding = useHiding(room);
  const block = async (about: Reported) => {
    const became = await connection.block(about);
    if (became === "blocked") hiding.hide([about], true);
    return became;
  };

  // A game from a pack that doesn't come with the app is drawn once its words are here.
  const pack = lobby ? lobby.pack : table?.room.pack;
  const words = usePacks(pack === undefined ? [] : [pack]);

  let stage: "over" | "lobby" | "game" | "wordless" | "sign-in" | "waiting" = "waiting";
  if (closed ?? outdated) stage = "over";
  else if (signingIn) stage = "sign-in";
  else if (words.at === "failed") stage = "wordless";
  else if (words.at === "fetching") stage = "waiting";
  else if (lobby) stage = "lobby";
  else if (game && table) stage = "game";

  // The whole screen changes without anyone going anywhere, so say where they are now.
  const screen = useRef<HTMLDivElement>(null);
  const before = useRef<typeof stage>(undefined);
  useEffect(() => {
    // Between two screens there's a moment with neither.
    if (stage === "waiting" || before.current === stage) return;
    const first = before.current === undefined;
    before.current = stage;
    const heading = screen.current?.querySelector("h1");
    if ((first && !arrived) || !heading) return;
    heading.setAttribute("tabindex", "-1");
    heading.focus();
  }, [arrived, stage]);

  // Who runs the game can change while it's played.
  const announce = useAnnounce();
  const rules = narrators?.rules ?? lobby?.rules ?? false;
  const running = narrators && !rules && narrators.people.some((p) => p.id === narrators.you);
  const lead = narrators?.people[0];
  const ran = useRef<boolean>(undefined);
  useEffect(() => {
    if (running === undefined || ran.current === running) return;
    const first = ran.current === undefined;
    ran.current = running;
    if (first) return;
    announce(t(running ? "room.narrators.youNow" : "room.narrators.youStopped"));
    // Their whole screen is another one now.
    const heading = screen.current?.querySelector("h1");
    heading?.setAttribute("tabindex", "-1");
    heading?.focus();
  }, [announce, running, t]);
  const [led, setLed] = useState<{ first: number; now: string | undefined }>();
  if (lead && !led) setLed({ first: lead.id, now: undefined });
  else if (lead && led && led.now !== lead.name) {
    const changed = led.now !== undefined || led.first !== lead.id;
    if (changed) setLed({ ...led, now: lead.name });
  }

  const named = (seat: SeatId) =>
    table?.room.people.find((one) => one.seat === seat)?.name ??
    t("table.seatNumber", { n: seat + 1 });
  const sees = state.watching && shownWords(state.watching, named);

  // Always there, so a screen reader hears what's put in it.
  const notice = (
    <div role="status">
      {link === "lost" ? <p className="board__problem">{t("room.lost")}</p> : null}
      {link !== "lost" && narrator === false ? (
        <p className="board__problem">{t("room.narratorAway")}</p>
      ) : null}
      {state.held ? <p role="status">{t("room.answerHeld")}</p> : null}
      {led?.now ? (
        <p>{t(rules ? "room.host.hostsNow" : "room.narrators.leadsNow", { name: led.now })}</p>
      ) : null}
      {locked ? <p>{t(`room.lock.${locked}`)}</p> : null}
      {watches ? <p>{sees ?? t("room.watch.you")}</p> : null}
      {state.watching && !watches ? (
        <p>
          {t(
            state.watching.truth
              ? "room.see.truthOn"
              : state.watching.rules?.follow
                ? "room.see.followOn"
                : "room.watch.on",
          )}
        </p>
      ) : null}
      {state.watching && !watches ? (
        <Followers watching={state.watching} ask={connection.watch} />
      ) : null}
    </div>
  );

  let content: ReactNode;
  let reportable: Reportable[] = [];
  // By seat number. Seats join and leave during a game, so the numbers can have gaps.
  const names: string[] = [];
  const panel = (helpers: LobbyPerson[], others: Candidate[]) =>
    narrators && running ? (
      <Narrators
        you={narrators.you}
        people={narrators.people}
        decided={decided}
        helpers={helpers}
        others={others}
        two={narrators.two}
        onPlay={connection.playNarrator}
        onHelp={connection.help}
        onHandOver={connection.handOver}
      />
    ) : null;
  const leading = lead === undefined || lead.id === narrators?.you;
  const hosting = rules && lead !== undefined && leading;
  const roomControls = (
    <>
      <LockRoom by={locked} onLock={(on) => ask({ lock: { locked: on } })} />
      <CloseRoom onClose={() => ask("close")} />
    </>
  );
  const again = (
    <Button
      variant="primary"
      onClick={() => (outdated === "screen" ? void updateApp() : window.location.reload())}
    >
      {t("room.outdated.again")}
    </Button>
  );
  if (closed) {
    content = (
      <Over
        message={t(`room.closed.${closed}`)}
        more={
          statement ? (
            <>
              <StatementText statement={statement} />
              <DecisionLink action={statement.action} />
            </>
          ) : null
        }
      >
        {closed === "elsewhere" ? again : null}
      </Over>
    );
  } else if (outdated) {
    content = updating ? (
      <Over message={t("room.outdated.updating")} />
    ) : (
      <Over message={t(`room.outdated.${outdated}`)}>{again}</Over>
    );
  } else if (signingIn) {
    const wanted = (game?.view.you?.prompts.length ?? 0) > 0;
    content = <RoomSignIn room={room} notice={notice} wanted={wanted} onBack={back} />;
  } else if (stage === "wordless") {
    content = (
      <Over message={t("room.wordless.help")} title={t("room.wordless.title")}>
        <Button variant="primary" onClick={words.retry}>
          {t("room.wordless.again")}
        </Button>
      </Over>
    );
  } else if (stage === "lobby" && lobby) {
    // A host is among the players.
    const run = rules ? [] : (narrators?.people ?? [lobby.narrator]);
    reportable = [...run, ...lobby.players]
      .filter(({ id }) => id !== lobby.you)
      .map(({ id, name }) => ({ about: { person: id }, name }));
    content = (
      <LobbyScreen
        room={room}
        lobby={lobby}
        ask={ask}
        notice={notice}
        locked={locked}
        helping={running === true && !leading}
        watches={watches}
        onReport={(person) => report({ person })}
      >
        {panel(
          lobby.players,
          lobby.players.map(({ id, name }) => ({ to: { person: id }, name })),
        )}
      </LobbyScreen>
    );
  } else if (stage === "game" && game && table) {
    const { people } = table.room;
    for (const person of people) names[person.seat] = person.name;
    const { status } = game.view.table;
    // Someone who joined during the game watches the public table until they're seated.
    const waits = !watches && !game.view.narrator && !game.view.you && status === "playing";
    const shared = {
      view: game.view,
      lines: game.lines,
      texts: game.texts,
      names,
      game: table.room.game,
      modifiers: table.room.modifiers,
      leftOut: table.room.leftOut,
      away: people.filter((p) => !p.connected).map((p) => p.seat),
      timer: clockOf(state),
      refused,
      notice: waits ? (
        <>
          {notice}
          <p>{t(rules ? "room.waiting.noticeRules" : "room.waiting.notice")}</p>
          <OfferedSeats seats={offered ?? []} names={names} onTake={connection.takeSeat} />
        </>
      ) : (
        notice
      ),
    };
    const seats = game.view.table.seats.map(({ seat }) => ({
      seat,
      name: names[seat] ?? t("table.seatNumber", { n: seat + 1 }),
      gone: shared.away.includes(seat),
    }));
    // Someone who follows a player sees that player's view, and none of it is theirs.
    const mine = watches ? undefined : game.view.you?.seat;
    const played: Reportable[] = [
      ...(rules
        ? []
        : narrators
          ? narrators.people
              .filter(({ id }) => id !== narrators.you)
              .map(({ id, name }) => ({
                about: { person: id },
                name: t("chat.narrator", { name }),
              }))
          : game.view.narrator && !watches
            ? []
            : [{ about: { person: 0 }, name: t("report.narrator") }]),
      ...people
        .filter(({ seat }) => seat !== mine)
        .map(({ seat, name }) => ({ about: { seat }, name })),
    ];
    reportable = [
      ...played,
      ...(waiting ?? []).map(({ id, name }) => ({ about: { person: id }, name })),
    ];
    const tookPart = !watches && (game.view.narrator !== undefined || mine !== undefined);
    const thanks =
      status === "ended" && tookPart && instance.accounts.methods.length > 0 ? (
        <Thank people={played} offline={link !== "open"} send={connection.thank} />
      ) : null;
    content = (
      <SeatedPeople.Provider value={people}>
        <FilmsInSeats.Provider value={films}>
          {game.view.narrator && !watches ? (
            <Cover what={t("streaming.what.narrator")} cover={board} page>
              <NarratorBoard
                {...shared}
                players="online"
                canUndo={leading && status !== "not-started"}
                act={connection.act}
              >
                {status === "playing" ? (
                  <WaitingList
                    waiting={waiting ?? []}
                    seats={seats}
                    onSeat={connection.seat}
                    onReplace={connection.replace}
                  />
                ) : null}
                {panel(waiting ?? [], [
                  ...(waiting ?? []).map(({ id, name }) => ({ to: { person: id }, name })),
                  ...people.map(({ seat, name }) => ({ to: { seat }, name })),
                ])}
                {status === "playing" ? (
                  <SendOut
                    from={[
                      ...people.map(({ seat, name }) => ({ to: { seat }, name })),
                      ...(waiting ?? []).map(({ id, name }) => ({ to: { person: id }, name })),
                    ]}
                    onSendOut={(who) => ask({ "send-out": { who } })}
                  />
                ) : null}
                {status === "ended" && leading ? (
                  <div className="board__buttons">
                    <Button variant="primary" onClick={() => ask("lobby")}>
                      {t("room.again")}
                    </Button>
                  </div>
                ) : null}
                {thanks}
                {table.room.game ? (
                  <SheetLink game={table.room.game} leftOut={table.room.leftOut} />
                ) : null}
                {leading ? roomControls : null}
              </NarratorBoard>
            </Cover>
          ) : (
            <PlayerScreen
              {...shared}
              room={narrator === undefined ? room : undefined}
              watches={watches}
              onAnswer={connection.answer}
              offline={link !== "open"}
              onReport={(seat) => report({ seat })}
              rules={rules}
              notes={
                mine === undefined || table.room.without?.includes("notes")
                  ? undefined
                  : { now: notes, change: note, roles: chat?.claims ?? game.view.table.roles }
              }
              without={table.room.without}
              onShare={
                chat?.channels.some(({ channel, write }) => write && isRoomsOwn(channel))
                  ? (words) => connection.say({}, words)
                  : undefined
              }
              chat={chat}
              onPause={hosting ? (pause) => connection.act(pause ? "pause" : "resume") : undefined}
            >
              <CorrectedNote corrected={corrected} names={names} game={table.room.game} />
              {begun && status === "playing" ? (
                <PutRight
                  table={game.view.table}
                  begun={begun}
                  names={names}
                  game={table.room.game}
                  onPutRight={connection.putRight}
                />
              ) : null}
              {thanks}
              {asks && mine !== undefined ? (
                <AskPause
                  table={game.view.table}
                  asks={asks}
                  you={mine}
                  names={names}
                  hosting={hosting}
                  onAsk={connection.askPause}
                />
              ) : null}
              {hosting ? (
                <HostPanel
                  playing={status === "playing"}
                  timed={game.view.table.deadlines.some(({ id }) => id === "day-timer")}
                  gone={seats.filter((seat) => seat.gone)}
                  players={seats}
                  waiting={waiting ?? []}
                  others={[
                    ...people
                      .filter(({ seat, connected }) => seat !== mine && connected)
                      .map(({ seat, name }) => ({ to: { seat }, name })),
                    ...(waiting ?? []).map(({ id, name }) => ({ to: { person: id }, name })),
                  ]}
                  act={connection.act}
                  prompts={game.view.host?.prompts}
                  names={names}
                  game={table.room.game}
                  onReplace={connection.replace}
                  onHandOver={connection.handOver}
                  onLobby={() => ask("lobby")}
                >
                  {roomControls}
                </HostPanel>
              ) : null}
            </PlayerScreen>
          )}
        </FilmsInSeats.Provider>
      </SeatedPeople.Provider>
    );
  } else {
    content = (
      <div className="board">
        <h1 className="hf-title">{t("room.title")}</h1>
        {link === "lost" ? notice : <p role="status">{t("room.connecting")}</p>}
      </div>
    );
  }
  const name = joined(room, watches)?.name ?? "";
  const leave = (
    <Link to="/" className="hf-button hf-button--secondary">
      {t("report.room.leave")}
    </Link>
  );
  const playing = game?.view.table.status === "playing" ? game.view.table : undefined;
  return (
    <TwoNarrators narrators={narrators}>
      <div ref={screen} className="room">
        {/* Not for whoever runs the game, who has the night to get on with. */}
        <NightFalls
          ready={stage === "lobby" || stage === "game"}
          night={game?.view.narrator ? undefined : game?.view.table.night}
        />
        {stage === "lobby" || stage === "game" ? (
          <Warnings
            warnings={warnings ?? []}
            onRead={connection.read}
            rename={connection.rename}
            onRenamed={(name) => {
              if (secret !== undefined)
                rememberRoom({ room, key: secret, name, ...(watches && { watches }) });
              // The form is gone.
              screen.current?.querySelector("h1")?.focus();
            }}
          />
        ) : null}
        {stage === "lobby" || stage === "game" ? (
          <WithChat
            about={`${room}.${table?.room.number ?? 0}`}
            chat={chat}
            side={state.side}
            narrator={
              running ??
              (lobby
                ? lobby.you === lobby.narrator.id
                : !watches && (game?.view.narrator ?? null) !== null)
            }
            leads={rules ? hosting : leading && narrators !== undefined}
            watches={watches}
            rules={rules}
            names={names}
            seats={playing ? playing.seats.map(({ seat }) => seat) : []}
            game={table?.room.game}
            offline={link !== "open"}
            people={whoIsHere(state, names, watches ? undefined : game?.view.you?.seat)}
            asks={connection}
            onReport={(message) => startReporting({ message })}
            hiding={hiding}
          >
            {content}
          </WithChat>
        ) : (
          content
        )}
        {!watches && state.discord && (stage === "lobby" || stage === "game") ? (
          <DiscordPanel
            connection={connection}
            state={state}
            talk={state.discord}
            leads={leading && narrators !== undefined}
            narrator={running === true}
          />
        ) : null}
        {!watches &&
        state.voice &&
        // A room talks in one place or the other.
        !state.discord?.place &&
        (stage === "lobby" || stage === "game") ? (
          <VoicePanel
            room={room}
            onReport={report}
            connection={connection}
            state={state}
            voice={state.voice}
            narrator={running === true}
            leads={leading && narrators !== undefined}
            names={names}
            game={table?.room.game}
            onFilms={setFilms}
          />
        ) : null}
        {stage === "lobby" || stage === "game" ? (
          <Watched
            watching={state.watching}
            // An in-person game's room says nothing of who runs it, and nobody watches one from a link.
            leads={leading && narrators !== undefined}
            ask={connection.watch}
            onLeave={() => ask("leave")}
            seats={
              stage === "game" && game?.view.table.status === "playing"
                ? (table?.room.people ?? [])
                : []
            }
            byRules={rules}
            overlay={watches && secret !== undefined ? { link: room, secret } : undefined}
          />
        ) : null}
        {stage !== "lobby" && stage !== "game" ? null : reporting?.message ? (
          <ReportMessage
            message={reporting.message}
            game={table?.room.game}
            send={connection.reportMessage}
            onClose={stopReporting}
            leave={leave}
          />
        ) : reporting ? (
          <ReportPanel
            people={reportable}
            about={reporting.about}
            send={connection.report}
            captions={state.captions}
            block={instance.accounts.methods.length > 0 ? block : undefined}
            voice={state.voice !== undefined}
            onClose={stopReporting}
            leave={leave}
          />
        ) : (
          <div className="board__buttons">
            <Button onClick={() => report()}>{t("report.someone")}</Button>
          </div>
        )}
        {!watches && (stage === "lobby" || stage === "game") ? (
          <KeepSeat
            room={room}
            secret={secret}
            name={name}
            rooms={rooms}
            onKept={onKept}
            onSignIn={() => setSigningIn(true)}
          />
        ) : null}
      </div>
    </TwoNarrators>
  );
}

interface OverProps {
  /** The heading, if it isn't the usual one. */
  title?: string;
  message: string;
  /** More to read, such as why. */
  more?: ReactNode;
  /** Buttons beside the way home. */
  children?: ReactNode;
}

/** There's nothing more to do here. */
function Over({ title, message, more, children }: OverProps) {
  const { t } = useTranslation();
  return (
    <div className="board">
      <h1 className="hf-title">{title ?? t("room.title")}</h1>
      <p role="alert">{message}</p>
      {more}
      <div className="board__buttons">
        {children}
        <Link to="/" className="hf-button hf-button--secondary">
          {t("nav.home")}
        </Link>
      </div>
    </div>
  );
}
