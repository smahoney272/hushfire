import type { Aid } from "@hushfire/engine";
import { defaultGame } from "@hushfire/engine/games";
import { Link, useNavigate } from "@tanstack/react-router";
import { useId, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { useOffered } from "../account/useOffered";
import { GameChoice } from "../game/GameChoice";
import { ModifierChoice } from "../game/ModifierChoice";
import { modifiersFor } from "../game/modifiers";
import { isChanged } from "../game/setup/changes";
import { SetupBuilder } from "../game/setup/SetupBuilder";
import { useSetupPicks } from "../game/setup/useSetup";
import { useModifierPicks } from "../game/useModifierPicks";
import { factsOf, suits, usePacks } from "../game/library";
import { useGamesNow } from "../game/useGamesNow";
import { offeredGames } from "../game/wording";
import { instance } from "../instance";
import { KeptSetups } from "../setups/KeptSetups";
import type { InstanceNow } from "../instance/useInstanceNow";
import { usePageTitle } from "../shared/usePageTitle";
import { isTurnedAway, turnAway } from "../account/age";
import { AgeScreen, TurnedAway } from "../account/AgeScreen";
import { useAccountRooms } from "../account/useAccountRooms";
import { openRoom } from "./api";
import { AsYourAccount } from "./AsYourAccount";
import type { Audience, Born, JoinError, RoomPlace } from "./generated/protocol";
import { IntroductionForm } from "./IntroductionForm";
import { LeagueChoice } from "./LeagueChoice";
import { joinedRooms, rememberRoom } from "./keys";
import { RunByChoice } from "./RunByChoice";
import { AidChoice } from "./AidChoice";
import { SpreadTeams } from "../game/SpreadTeams";
import { useStepFocus } from "../shared/useStepFocus";
import "../board/board.css";
import "./room.css";

/** Where someone is in opening a room: the age screen, then their name and who it's for. */
type OpenStep = { at: "age"; problem?: boolean } | { at: "name"; born: Born } | { at: "away" };

/** The space or group a room is being opened in. */
export interface PlaceToOpenIn {
  at: RoomPlace;
  name: string;
  /** What they're called there, if they're in it. */
  called: string | undefined;
  /** Who it's for, if the instance still offers that. */
  audience: Audience | null;
  /** The games it has besides everyone's, and the fingerprints of their packs. */
  games: string[];
  packs: string[];
}

/** Opens a room, or goes back to one. */
export function OnlineScreen({ place }: { place?: PlaceToOpenIn }) {
  const { t } = useTranslation();
  usePageTitle(t("room.title"));
  const { state: account } = useAccount();
  const [step, setStep] = useState<OpenStep>(() =>
    isTurnedAway() ? { at: "away" } : { at: "age" },
  );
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
  const now = useGamesNow();
  usePacks(place?.packs ?? []);

  let content: ReactNode;
  if (step.at === "away") content = <TurnedAway message={t("room.age.here")} />;
  else if (account.status === "loading") {
    content = (
      <div className="board">
        <h1 className="hf-title">{t("room.title")}</h1>
        <p role="status">{t("spaces.loading")}</p>
      </div>
    );
  } else if (skipAge || step.at === "name") {
    const born = step.at === "name" ? step.born : undefined;
    content = (
      <OpenForm
        born={born}
        place={place}
        now={now}
        onRefused={(reason) => {
          if (reason === "refused") {
            turnAway();
            setStep({ at: "away" });
          } else if (reason === "bad-date") setStep({ at: "age", problem: true });
          else return false;
          return true;
        }}
      />
    );
  } else {
    content = (
      <AgeScreen
        title={t("room.age.openTitle")}
        problem={step.problem}
        onAnswer={(born) => setStep({ at: "name", born })}
      >
        <RoomsToGoBackTo />
      </AgeScreen>
    );
  }
  return <div ref={screen}>{content}</div>;
}

interface OpenFormProps {
  born: Born | undefined;
  place: PlaceToOpenIn | undefined;
  now: InstanceNow;
  onRefused: (reason: JoinError) => boolean;
}

/** The game, who it's for, a name (collapsed when signed in), and tucked-away table options. */
function OpenForm({ born, place, now, onRefused }: OpenFormProps) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { state: account } = useAccount();
  const offered = useOffered(place ? "space" : "room");
  const [chosen, setChosen] = useState<Audience>();
  const audience = chosen && now.safety.audiences.includes(chosen) ? chosen : now.rooms.audience;
  const all = offeredGames([...now.content.enabled_games, ...(place?.games ?? [])]);
  // In a space, the room is for whoever the space is for.
  const games = all.filter((id) => suits(id, place ? (place.audience ?? "mixed") : audience));
  const [picked, setGame] = useState<string>();
  const game = games.find((id) => id === picked) ?? games[0] ?? defaultGame;
  const narrator = factsOf(game)?.narrator ?? "needed";
  const [modifiers, setModifiers] = useModifierPicks(game);
  const [setup, setSetup] = useSetupPicks(game);
  const [spread, setSpread] = useState(false);
  const [without, setWithout] = useState<Aid[]>([]);
  const [league, setLeague] = useState<string>();
  const [wanted, setRules] = useState(false);
  const rules = narrator === "never" || (narrator === "optional" && wanted);

  const changedCount =
    modifiers.length + (isChanged(setup.changes) ? 1 : 0) + (spread ? 1 : 0) + without.length;
  const showInlineAccount =
    account.status === "signed-in" && !(place?.called ?? offered.name)?.trim();

  return (
    <div className="board">
      <h1 className="hf-title">{t("room.title")}</h1>
      <p>{place ? t("room.open.leadPlace", { name: place.name }) : t("room.open.lead")}</p>
      <RoomsToGoBackTo compact />
      <IntroductionForm
        go={t("room.open.go")}
        blocked={setup.playable ? undefined : t("game.setup.fix")}
        called={place?.called}
        offered={offered}
        compact="open"
        before={
          <>
            <GameChoice games={games} game={game} onChange={setGame} />
            {games.length < all.length ? (
              <p className="hf-small board__muted">{t("room.open.adultGames")}</p>
            ) : null}
            <RunByChoice narrator={narrator} rules={rules} onChange={setRules} />
            {place ? null : (
              <AudienceChoice safety={now.safety} audience={audience} onChange={setChosen} />
            )}
            {place ? <LeagueChoice place={place.at} league={league} onChange={setLeague} /> : null}
          </>
        }
        send={(who) =>
          openRoom({
            who,
            ...(born ? { born } : {}),
            game,
            rules,
            modifiers,
            ...(isChanged(setup.changes) ? { changes: setup.changes } : {}),
            spread_teams: spread,
            without,
            ...(place ? { place: place.at } : { audience }),
            ...(league ? { league } : {}),
          })
        }
        onRefused={onRefused}
        onJoined={({ room, key }, name) => {
          rememberRoom({ room, key, name });
          void navigate({ to: "/online/$room", params: { room } });
        }}
      >
        <details className="board__more room__options">
          <summary className="room__options-summary">
            <span>{t("room.open.options.title")}</span>
            <span
              className="room__options-badge"
              data-changed={changedCount > 0 ? "true" : undefined}
            >
              {changedCount > 0
                ? t("room.open.options.changed", { count: changedCount })
                : t("room.open.options.defaults")}
            </span>
          </summary>
          <div className="room__options-body">
            <ModifierChoice
              game={game}
              modifiers={modifiersFor(game)}
              chosen={modifiers}
              onChange={setModifiers}
            />
            <SetupBuilder game={game} pick={setup} onChange={setSetup} />
            <KeptSetups
              chosen={{ game, modifiers, pick: setup }}
              games={games}
              onUse={(used) => {
                setGame(used.game);
                setModifiers(used.modifiers, used.game);
                setSetup(used.pick, used.game);
              }}
              place={place}
            />
            <SpreadTeams spread={spread} onChange={setSpread} help={t("room.spread.help")} />
            <AidChoice without={without} onChange={setWithout} />
          </div>
        </details>
        {showInlineAccount ? <AsYourAccount /> : null}
      </IntroductionForm>
      <p className="hf-small board__muted">
        {t("room.open.kept", { count: instance.rooms.keep_days })}
      </p>
    </div>
  );
}

/** The rooms this device is already in, or the signed-in account is. Going back needs no new answer to the age screen. */
function RoomsToGoBackTo({ compact = false }: { compact?: boolean }) {
  const { t } = useTranslation();
  const [here] = useState(() => joinedRooms());
  const { rooms: kept = [] } = useAccountRooms();
  const watches = here.filter((r) => r.watches);
  const mine = here.filter((r) => !r.watches);
  const played = [...mine, ...kept.filter(({ room }) => !mine.some((r) => r.room === room))];
  if (watches.length + played.length === 0) return null;

  if (compact) {
    return (
      <section className="room__active-bar" aria-labelledby="room-back">
        <div className="room__active-list">
          <h2 id="room-back" className="hf-small board__muted">
            {t("room.open.alreadyIn")}
          </h2>
          <ul className="room__active-links">
            {watches.map(({ room: link, name }) => (
              <li key={link}>
                <Link
                  to="/watch/$link"
                  params={{ link }}
                  className="hf-button hf-button--secondary"
                >
                  {t("room.open.watchAs", { name, room: link.slice(0, 4) })}
                </Link>
              </li>
            ))}
            {played.map(({ room, name }) => (
              <li key={room}>
                <Link
                  to="/online/$room"
                  params={{ room }}
                  className="hf-button hf-button--secondary"
                >
                  {t("room.open.as", { name, room: room.slice(0, 4) })}
                </Link>
              </li>
            ))}
          </ul>
        </div>
      </section>
    );
  }

  return (
    <section className="board__now" aria-labelledby="room-back">
      <h2 id="room-back" className="hf-heading">
        {t("room.open.back")}
      </h2>
      <ul className="room__rooms">
        {watches.map(({ room: link, name }) => (
          <li key={link}>
            <Link to="/watch/$link" params={{ link }} className="hf-button hf-button--secondary">
              {t("room.open.watchAs", { name, room: link.slice(0, 4) })}
            </Link>
          </li>
        ))}
        {played.map(({ room, name }) => (
          <li key={room}>
            <Link to="/online/$room" params={{ room }} className="hf-button hf-button--secondary">
              {t("room.open.as", { name, room: room.slice(0, 4) })}
            </Link>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Who a new room is for, from what the instance offers. */
function AudienceChoice({
  safety: { minimum_age: least, audiences },
  audience,
  onChange,
}: {
  safety: InstanceNow["safety"];
  audience: Audience;
  onChange: (audience: Audience) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  // Teenagers only is for spaces, which have someone vetted to look after them.
  const offered = audiences.filter((value) => value !== "teens-only");
  if (offered.length < 2) {
    return (
      <p>{t("room.open.audience.only", { audience: t(`room.audience.${audience}`, { least }) })}</p>
    );
  }
  return (
    <div className="board__field">
      <label htmlFor={id}>{t("room.open.audience.legend")}</label>
      <p id={`${id}-help`} className="hf-small board__muted">
        {t("room.open.audience.help")}
      </p>
      <select
        id={id}
        value={audience}
        aria-describedby={`${id}-help`}
        onChange={(event) => onChange(event.target.value as Audience)}
      >
        {offered.map((value) => (
          <option key={value} value={value}>
            {t(`room.audience.${value}`, { least })}
          </option>
        ))}
      </select>
    </div>
  );
}

/** What someone sees at a room's address when this instance has no rooms. */
export function OnlineOff() {
  const { t } = useTranslation();
  usePageTitle(t("room.title"));
  return (
    <div className="board">
      <h1 className="hf-title">{t("room.title")}</h1>
      <p>{t("room.off")}</p>
      <div className="board__buttons">
        <Link to="/in-person" className="hf-button hf-button--primary">
          {t("home.inPerson")}
        </Link>
      </div>
    </div>
  );
}
