import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { usePacks } from "../game/library";
import { useGamesNow } from "../game/useGamesNow";
import { gameTitle } from "../game/wording";
import { instance } from "../instance";
import { ComingGames } from "./ComingGames";
import type { RoomInPlace } from "./generated/protocol";
import type { SpaceNews } from "./News";
import { Part } from "./Part";
import type { Change } from "./usePlace";
import { useList } from "../shared/formats";

interface GamesPartProps {
  /** The space or the group, as the screen that opens a room takes it. */
  place: { space: string } | { group: string };
  view: {
    rooms: RoomInPlace[];
    runs_games: boolean;
    opens_rooms: boolean;
    lists_games: boolean;
    packs: string[];
    adds_packs?: boolean;
  };
  news: SpaceNews | undefined;
  change: Change;
}

/** The rooms open in a space or a group now, and opening one for whoever runs games there. */
export function GamesPart({ place, view, news, change }: GamesPartProps) {
  const { rooms, runs_games, opens_rooms, lists_games, packs, adds_packs } = view;
  const { t } = useTranslation();
  // Their games are named from their packs.
  useGamesNow();
  usePacks(packs);
  if (instance.rooms.online === "off") return null;
  return (
    <Part at="games" news={news} title={t("spaces.games.title")}>
      {rooms.length === 0 ? (
        <p>{t("spaces.games.none")}</p>
      ) : (
        <ul className="spaces__list">
          {rooms.map((room) => (
            <Room key={room.id} room={room} />
          ))}
        </ul>
      )}
      {"space" in place && lists_games && instance.rooms.online === "public" ? (
        <ComingGames space={place.space} />
      ) : null}
      <div className="board__buttons">
        {opens_rooms ? (
          <Link to="/online" search={place} className="hf-button hf-button--primary">
            {t("spaces.games.open")}
          </Link>
        ) : null}
        {runs_games && lists_games && instance.rooms.online === "public" ? (
          <Link
            {...("space" in place
              ? { to: "/spaces/$space/list-game", params: place }
              : { to: "/groups/$group/list-game", params: place })}
            className="hf-button hf-button--secondary"
          >
            {t("spaces.games.list")}
          </Link>
        ) : null}
        {runs_games && lists_games && instance.rooms.online === "public" && "space" in place ? (
          <Link to="/spaces/$space/host" params={place} className="hf-button hf-button--secondary">
            {t("spaces.games.about")}
          </Link>
        ) : null}
        <Button
          onClick={() =>
            void change(
              "games",
              () => Promise.resolve({ ok: true, value: null }),
              t("spaces.games.looked"),
            )
          }
        >
          {t("spaces.games.look")}
        </Button>
        {"space" in place ? (
          <Link
            to="/spaces/$space/leagues"
            params={place}
            className="hf-button hf-button--secondary"
          >
            {t("spaces.leagues.title")}
          </Link>
        ) : null}
        {adds_packs && "space" in place ? (
          <Link to="/spaces/$space/packs" params={place} className="hf-button hf-button--secondary">
            {t("spaces.games.packs")}
          </Link>
        ) : null}
      </div>
    </Part>
  );
}

function Room({ room: { id, game, narrator, players, playing, here } }: { room: RoomInPlace }) {
  const { t, i18n } = useTranslation();
  const list = useList();
  const about = [
    t("spaces.games.players", { count: players }),
    t(playing ? "spaces.games.playing" : "spaces.games.waiting"),
    ...(here ? [t("spaces.games.here")] : []),
  ];
  return (
    <li>
      <span className="spaces__who">
        <strong>
          {t("spaces.games.by", { game: gameTitle(game, i18n.language), name: narrator })}
        </strong>
        <span className="hf-small"> {list(about, "beside")}</span>
      </span>
      <Link
        to="/online/$room"
        params={{ room: id }}
        className="hf-button hf-button--secondary"
        aria-label={t(here ? "spaces.games.backTo" : "spaces.games.join", { name: narrator })}
      >
        {t(here ? "spaces.games.back" : "spaces.join.join")}
      </Link>
    </li>
  );
}
