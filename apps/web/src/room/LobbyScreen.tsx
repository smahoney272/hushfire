import { Button, Picture, useAnnounce } from "@hushfire/ui";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { ReportPack } from "../game/ReportPack";
import { ModifierList } from "../game/ModifierList";
import { ChangeList } from "../game/setup/ChangeList";
import { isChanged } from "../game/setup/changes";
import { HowToPlay } from "../game/HowToPlay";
import { createWording, gameTitle } from "../game/wording";
import { instance } from "../instance";
import { LinkToShare } from "../shared/LinkToShare";
import { photoOf } from "../shared/photoOf";
import { CloseRoom } from "./CloseRoom";
import { LockRoom } from "./LockRoom";
import { NewVersion } from "./NewVersion";
import { OwnWish } from "./OwnWish";
import type { Lobby, LobbyPerson, Lock, PersonId, RoomRequest } from "./generated/protocol";
import { PrivateTalkRules } from "./side/PrivateTalkRules";

interface LobbyScreenProps {
  room: string;
  lobby: Lobby;
  ask: (request: RoomRequest) => void;
  notice: ReactNode;
  /** Whether this person only watches, from a link that isn't this room's invite link. */
  watches?: boolean;
  /** Whether this person helps the lead run the game. */
  helping?: boolean;
  /** Who runs the game, for those who do. */
  children?: ReactNode;
  /** Who locked the room, if it's locked. */
  locked?: Lock | undefined;
  /** Starts a report about someone. */
  onReport: (person: PersonId) => void;
}

/** Who is here, before the game. The Narrator invites people, seats them and starts. */
export function LobbyScreen(props: LobbyScreenProps) {
  const {
    room,
    lobby,
    ask,
    notice,
    helping = false,
    watches = false,
    children,
    locked,
    onReport,
  } = props;
  const { t, i18n } = useTranslation();
  const announce = useAnnounce();
  const { you, narrator, players, least, most, game, audience, place, fill } = lobby;
  const { standby = noOne } = lobby;
  const { modifiers = [] } = lobby;
  const rules = lobby.rules ?? false;
  const running = you === narrator.id;
  const [tried, setTried] = useState(false);
  const few = players.length < least;
  // Someone who took a gone player's place in a full game is still here with them after it.
  const many = players.length > most;
  // Its pack has been removed or taken down.
  const gone = most === 0;

  // Screen readers hear who comes and goes, and who has another name. Never the old one: a moderator
  // may have taken it, and it was last heard when they joined.
  const here = useRef({ players, narrator, standby });
  useEffect(() => {
    const { players: played, narrator: ran, standby: stood } = here.current;
    here.current = { players, narrator, standby };
    const [before, now] = [
      [...played, ...stood],
      [...players, ...standby],
    ];
    const known = [ran, ...before];
    const missing = (from: LobbyPerson[], than: LobbyPerson[]) =>
      than.filter((p) => !from.some((q) => q.id === p.id));
    const news = [
      ...missing(before, now).map(({ name }) => t("room.lobby.joined", { name })),
      ...missing(now, before).map(({ name }) => t("room.lobby.left", { name })),
      ...players
        .filter(({ id }) => stood.some((p) => p.id === id))
        .map(({ name }) => t("room.lobby.standby.plays", { name })),
      ...[narrator, ...now]
        .filter(({ id, name }) => known.some((p) => p.id === id && p.name !== name))
        .map(({ name }) => t("room.lobby.renamed", { name })),
    ];
    if (news.length > 0) announce(news.join(" "));
  }, [announce, narrator, players, standby, t]);

  return (
    <div className="board">
      <h1 className="hf-title">{t("room.lobby.title")}</h1>
      {notice}
      <p>
        {running
          ? t(rules ? "room.lobby.hosting" : "room.lobby.running")
          : t(rules ? "room.lobby.hosted" : helping ? "room.lobby.helping" : "room.lobby.waiting", {
              narrator: called(narrator),
            })}
      </p>
      {gone ? (
        <p role="alert" className="board__problem">
          {t(running ? "room.lobby.goneRunning" : "room.lobby.gone")}
        </p>
      ) : (
        <>
          <p>{t("room.lobby.game", { game: gameTitle(game, i18n.language) })}</p>
          <ReportPack game={game} />
        </>
      )}
      <p>
        {t("room.lobby.for", {
          audience: t(`room.audience.${audience}`, { least: instance.safety.minimum_age }),
        })}
      </p>
      {place ? (
        <p>
          {t(
            place.listed
              ? "room.lobby.inListed"
              : place.group
                ? "room.lobby.inGroup"
                : "room.lobby.inSpace",
            { name: place.name },
          )}
        </p>
      ) : null}
      {lobby.entry === "matched" ? <p>{t("room.lobby.matched")}</p> : null}
      {lobby.newer ? <NewVersion newer={lobby.newer} pack={lobby.pack} ask={ask} /> : null}
      <HowToPlay game={game} narrated={!rules} />
      {modifiers.length > 0 ? (
        <section className="board__now" aria-labelledby="lobby-modifiers">
          <h2 id="lobby-modifiers" className="hf-heading">
            {t("game.modifiers.legend")}
          </h2>
          <ModifierList
            modifiers={modifiers}
            wording={createWording(() => "", game, i18n.language)}
          />
        </section>
      ) : null}
      {isChanged(lobby.changes ?? {}) ? (
        <section className="board__now" aria-labelledby="lobby-setup">
          <h2 id="lobby-setup" className="hf-heading">
            {t("game.setup.changed.title")}
          </h2>
          <ChangeList
            changes={lobby.changes ?? {}}
            wording={createWording(() => "", game, i18n.language)}
          />
        </section>
      ) : null}
      {lobby.league === undefined ? null : (
        <p>{t("room.league.lobby", { league: lobby.league })}</p>
      )}
      {lobby.recaps === "members" ? <p>{t("recap.lobby")}</p> : null}
      {lobby.recaps === "anyone" ? <p>{t("recap.lobbyShared")}</p> : null}
      {lobby.spread_teams ? <p>{t("room.spread.lobby")}</p> : null}
      {lobby.without?.map((aid) => (
        <p key={aid}>{t(`room.aids.without.${aid}`)}</p>
      ))}
      {lobby.private_talk ? (
        <section className="board__now" aria-labelledby="lobby-private">
          <h2 id="lobby-private" className="hf-heading">
            {t("side.rules.title")}
          </h2>
          <PrivateTalkRules talk={lobby.private_talk} />
        </section>
      ) : null}
      {running && !place?.listed && lobby.entry !== "matched" ? (
        <Invite room={room} place={place?.name} />
      ) : null}
      <section className="board__now" aria-labelledby="lobby-players">
        <h2 id="lobby-players" className="hf-heading">
          {t("room.lobby.players", { count: players.length })}
        </h2>
        {gone ? null : (
          <p className="hf-small board__muted">
            {t(rules ? "room.lobby.limitsRules" : "room.lobby.limits", { least, most })}
          </p>
        )}
        <ol className="room__people">
          {players.map((person, at) => (
            <li key={person.id}>
              <span className="room__who">
                <Picture
                  name={person.name}
                  picture={person.picture}
                  photo={photoOf(person.photo)}
                  size={40}
                />
                <span>
                  {called(person)}
                  {person.id === you ? <strong> · {t("status.you")}</strong> : null}
                  {rules && person.id === narrator.id ? (
                    <span className="board__muted"> · {t("room.host.hosts")}</span>
                  ) : null}
                  {person.connected ? null : (
                    <span className="board__muted"> · {t("board.players.away")}</span>
                  )}
                </span>
              </span>
              <span className="room__arrange">
                {running ? (
                  <Arrange
                    person={person}
                    at={at}
                    last={players.length - 1}
                    ask={ask}
                    stays={person.id === you}
                  />
                ) : lobby.choose_seats && person.id === you ? (
                  <Arrange person={person} at={at} last={players.length - 1} ask={ask} stays />
                ) : null}
                {person.id === you ? null : (
                  <Button
                    aria-label={t("report.person", { name: person.name })}
                    onClick={() => onReport(person.id)}
                  >
                    {t("report.short")}
                  </Button>
                )}
              </span>
            </li>
          ))}
        </ol>
        {lobby.choose_seats && !running ? <p>{t("room.lobby.seats.yours")}</p> : null}
        {running && players.length > 1 ? (
          <Seats choosing={lobby.choose_seats ?? false} ask={ask} />
        ) : null}
        {running && !gone ? (
          <>
            {lobby.needs_another ? <p>{t("room.lobby.needsAnother")}</p> : null}
            {tried && lobby.needs_another ? (
              <p role="alert" className="board__problem">
                {t("room.lobby.stillNeedsAnother")}
              </p>
            ) : null}
            {tried && (few || many) ? (
              <p role="alert" className="board__problem">
                {few
                  ? t("inPerson.start.tooFew", { least })
                  : t("inPerson.start.tooMany", { most })}
              </p>
            ) : null}
            <div className="board__buttons">
              <Button
                variant="primary"
                onClick={() => {
                  setTried(true);
                  if (!few && !many && !lobby.needs_another) ask("start");
                }}
              >
                {t("inPerson.start.go")}
              </Button>
            </div>
          </>
        ) : null}
      </section>
      {standby.length > 0 ? (
        <Standby people={standby} you={you} running={running} ask={ask} onReport={onReport} />
      ) : null}
      {lobby.wish ? (
        <OwnWish game={game} wish={lobby.wish} rules={rules} onChange={(wish) => ask({ wish })} />
      ) : null}
      {children}
      {running && fill && !gone ? (
        <Fill seated={players.length} least={least} most={most} ask={ask} />
      ) : null}
      {running ? (
        <>
          <LockRoom by={locked} onLock={(on) => ask({ lock: { locked: on } })} />
          <CloseRoom onClose={() => ask("close")} />
        </>
      ) : null}
      {(running && !(rules && players.length > 1)) || helping || watches ? null : (
        <div className="board__leave">
          {running ? <p className="hf-small board__muted">{t("room.host.leaveHelp")}</p> : null}
          <Button onClick={() => ask("leave")}>{t("room.lobby.leave")}</Button>
        </div>
      )}
    </div>
  );
}

/** Has the players sit in a random order, or choose for themselves (ADR 0183). */
function Seats({ choosing, ask }: { choosing: boolean; ask: (request: RoomRequest) => void }) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const id = useId();
  return (
    <div>
      <label className="board__check">
        <input
          type="checkbox"
          checked={choosing}
          aria-describedby={id}
          onChange={(event) => ask({ "choose-seats": { on: event.target.checked } })}
        />
        {t("room.lobby.seats.choose")}
      </label>
      <p id={id} className="hf-small board__muted">
        {t("room.lobby.seats.help")}
      </p>
      <Button
        onClick={() => {
          ask("shuffle");
          announce(t("room.lobby.seats.shuffled"));
        }}
      >
        {t("room.lobby.seats.shuffle")}
      </Button>
    </div>
  );
}

const noOne: LobbyPerson[] = [];

const called = ({ name, pronouns }: LobbyPerson) => (pronouns ? `${name} (${pronouns})` : name);

interface StandbyProps {
  people: LobbyPerson[];
  you: PersonId;
  running: boolean;
  ask: (request: RoomRequest) => void;
  onReport: (person: PersonId) => void;
}

/** Who's standing by. Whoever runs the room gives them a chair if someone hasn't come. */
function Standby({ people, you, running, ask, onReport }: StandbyProps) {
  const { t } = useTranslation();
  const title = useRef<HTMLHeadingElement>(null);
  return (
    <section className="board__now" aria-labelledby="lobby-standby">
      <h2 ref={title} id="lobby-standby" tabIndex={-1} className="hf-heading">
        {t("room.lobby.standby.title")}
      </h2>
      <p className="hf-small board__muted">
        {t(running ? "room.lobby.standby.running" : "room.lobby.standby.means")}
      </p>
      <ul className="room__people">
        {people.map((person) => (
          <li key={person.id}>
            <span className="room__who">
              <Picture
                name={person.name}
                picture={person.picture}
                photo={photoOf(person.photo)}
                size={40}
              />
              <span>
                {called(person)}
                {person.id === you ? <strong> · {t("status.you")}</strong> : null}
                {person.connected ? null : (
                  <span className="board__muted"> · {t("board.players.away")}</span>
                )}
              </span>
            </span>
            <span className="room__arrange">
              {running ? (
                <>
                  <Button
                    onClick={() => {
                      // The button they pressed is about to go.
                      title.current?.focus();
                      ask({ "stand-in": { person: person.id } });
                    }}
                  >
                    {t("room.lobby.standby.give", { name: person.name })}
                  </Button>
                  <Remove person={person} ask={ask} />
                </>
              ) : null}
              {person.id === you ? null : (
                <Button
                  aria-label={t("report.person", { name: person.name })}
                  onClick={() => onReport(person.id)}
                >
                  {t("report.short")}
                </Button>
              )}
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Takes someone out of the lobby, once it's asked twice. */
function Remove({ person: { id, name }, ask }: Pick<ArrangeProps, "person" | "ask">) {
  const { t } = useTranslation();
  const [removing, setRemoving] = useState(false);
  return (
    <Button
      onClick={() => {
        if (removing) ask({ remove: { person: id } });
        else setRemoving(true);
      }}
      onBlur={() => setRemoving(false)}
    >
      {t(removing ? "room.lobby.removeSure" : "room.lobby.remove", { name })}
    </Button>
  );
}

interface ArrangeProps {
  person: LobbyPerson;
  at: number;
  last: number;
  ask: (request: RoomRequest) => void;
  /** Whether they can only be moved: a host leaves instead. */
  stays: boolean;
}

/** Moves someone round the circle, or removes them. */
function Arrange({ person, at, last, ask, stays }: ArrangeProps) {
  const { id, name } = person;
  const { t } = useTranslation();
  const announce = useAnnounce();
  const pressed = useRef<HTMLButtonElement>(null);
  const from = useRef(at);
  useEffect(() => {
    if (from.current === at) return;
    from.current = at;
    if (!pressed.current) return;
    // The row has moved, which can take the focus from its button.
    pressed.current.focus();
    pressed.current = null;
    announce(t("room.lobby.moved", { name, place: at + 1 }));
  }, [announce, at, name, t]);

  const step = (by: 1 | -1, label: string, sign: string) => {
    const stuck = at + by < 0 || at + by > last;
    return (
      <Button
        aria-label={label}
        aria-disabled={stuck}
        onClick={(event) => {
          if (stuck) return;
          pressed.current = event.currentTarget;
          ask({ move: { person: id, to: at + by } });
        }}
      >
        <span aria-hidden="true">{sign}</span>
      </Button>
    );
  };
  return (
    <>
      {step(-1, t("room.lobby.up", { name }), "↑")}
      {step(1, t("room.lobby.down", { name }), "↓")}
      {stays ? null : <Remove person={person} ask={ask} />}
    </>
  );
}

interface FillProps {
  seated: number;
  least: number;
  most: number;
  ask: (request: RoomRequest) => void;
}

/**
 * Fills empty seats with simulated players, so one person can try a game alone. Only a development
 * build offers it: enough for a game, then one at a time.
 */
function Fill({ seated, least, most, ask }: FillProps) {
  const { t } = useTranslation();
  const id = useId();
  const full = seated >= most;
  const count = full ? 1 : Math.min(Math.max(least - seated, 1), most - seated);
  return (
    <section className="board__start" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-heading">
        {t("room.lobby.fill.title")}
      </h2>
      <p className="hf-small board__muted">{t("room.lobby.fill.help")}</p>
      {full ? (
        <p id={`${id}-full`} className="hf-small">
          {t("room.lobby.fill.full")}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button
          aria-disabled={full}
          aria-describedby={full ? `${id}-full` : undefined}
          onClick={() => {
            if (!full) ask({ fill: { players: count } });
          }}
        >
          {t("room.lobby.fill.add", { count })}
        </Button>
      </div>
    </section>
  );
}

interface InviteProps {
  room: string;
  /** The space or group it's in, whose members are the only people who can use it. */
  place?: string | undefined;
}

/** The link that lets people in. */
export function Invite({ room, place }: InviteProps) {
  const { t } = useTranslation();
  return (
    <LinkToShare
      url={`${window.location.origin}/online/${room}`}
      label={t("room.invite.link")}
      help={place ? t("room.invite.helpMembers", { name: place }) : t("room.invite.help")}
    />
  );
}
