import { Button } from "@hushfire/ui";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { useList } from "../../shared/formats";
import type { RoomConnection, RoomState } from "../connection";
import type {
  DiscordAsk,
  DiscordServers,
  DiscordTalk,
  VoiceMay,
  VoicePerson,
} from "../generated/protocol";
import "../voice/voice.css";

interface DiscordPanelProps {
  connection: Pick<RoomConnection, "discord" | "voice">;
  state: Pick<RoomState, "narrators" | "discordServers" | "discordRefused">;
  talk: DiscordTalk;
  /** Whether this person leads the room, so they choose where it talks. */
  leads: boolean;
  /** Whether they run the game, so they can keep people from talking. */
  narrator: boolean;
}

/** Talking on Discord, where our bot moves people between the game's channels (ADR 0111). */
export function DiscordPanel({ connection, state, talk, leads, narrator }: DiscordPanelProps) {
  const { t } = useTranslation();
  const id = useId();
  const list = useList();
  const { place, people = [], failing = false } = talk;
  const ask = connection.discord;
  if (!place && !leads) return null;
  const you = state.narrators?.you;
  const moved = you !== undefined && people.some(({ id }) => id === you);
  const names = people.map(({ name }) => name);
  const { discordRefused: refused } = state;
  return (
    <section className="voice" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-heading">
        {t("discord.title")}
      </h2>
      {place ? (
        <>
          <p>{t("discord.on", { server: place.server })}</p>
          <div role="status">
            <p>{t(place.night ? "discord.night" : "discord.day")}</p>
          </div>
          <p>
            <a
              className="hf-button hf-button--secondary"
              href={place.link}
              target="_blank"
              rel="noreferrer"
            >
              {t("discord.open")}
            </a>
          </p>
          <p>
            {names.length > 0 ? t("discord.people", { people: list(names) }) : t("discord.nobody")}
          </p>
          <p>{t("discord.rooms")}</p>
          <p id={`${id}-help`}>{t("discord.moveHelp")}</p>
          <div className="board__buttons">
            <Button onClick={() => ask(moved ? "leave" : "join")} aria-describedby={`${id}-help`}>
              {t(moved ? "discord.leave" : "discord.join")}
            </Button>
          </div>
          {narrator ? (
            <Limits
              people={people.filter((person) => person.id !== you)}
              limits={talk.limits ?? []}
              onLet={(person, may) => connection.voice({ let: { about: { person }, may } })}
            />
          ) : null}
        </>
      ) : (
        <p>{t("discord.lead")}</p>
      )}
      {refused ? (
        <p role="alert" className="board__problem">
          {t(`discord.refused.${refused}`)}
        </p>
      ) : null}
      {failing ? (
        <p role="alert" className="board__problem">
          {t(place ? "discord.failing" : "discord.notMade")}
        </p>
      ) : null}
      {leads ? <Where ask={ask} on={place !== undefined} servers={state.discordServers} /> : null}
    </section>
  );
}

interface LimitsProps {
  people: VoicePerson[];
  limits: NonNullable<DiscordTalk["limits"]>;
  onLet: (person: number, may: VoiceMay) => void;
}

/** Keeping someone from talking, for whoever runs the game. Discord shows others that it's been done. */
function Limits({ people, limits, onLet }: LimitsProps) {
  const { t } = useTranslation();
  const id = useId();
  // Whoever may do nothing isn't moved any more, and can still be let back.
  const missing = limits.filter(({ person }) => !people.some((other) => other.id === person));
  const all = [...people, ...missing.map(({ person, name }) => ({ id: person, name }))];
  if (all.length === 0) return null;
  return (
    <details>
      <summary>{t("discord.limits.title")}</summary>
      <p id={`${id}-shows`}>{t("discord.limits.help")}</p>
      <ul className="voice__servers">
        {all.map((person) => (
          <li key={person.id}>
            <label className="board__field">
              <span>{t("voice.may.label", { name: person.name })}</span>
              <select
                aria-describedby={`${id}-shows`}
                value={limits.find((limit) => limit.person === person.id)?.may ?? "talk"}
                onChange={(event) => onLet(person.id, event.target.value as VoiceMay)}
              >
                {(["talk", "listen", "nothing"] as const).map((may) => (
                  <option key={may} value={may}>
                    {t(`voice.may.${may}`)}
                  </option>
                ))}
              </select>
            </label>
          </li>
        ))}
      </ul>
    </details>
  );
}

interface WhereProps {
  ask: (ask: DiscordAsk) => void;
  /** Whether the room talks on Discord now. */
  on: boolean;
  servers: DiscordServers | undefined;
}

/** Choosing which Discord server the room talks on, for whoever leads it. */
function Where({ ask, on, servers }: WhereProps) {
  const { t } = useTranslation();
  const [chosen, setChosen] = useState<string>();
  const [playersOnly, setPlayersOnly] = useState(false);
  // Once it's there, whatever was being waited for has happened.
  useEffect(() => {
    if (on) return () => setChosen(undefined);
  }, [on]);
  if (on) {
    return (
      <div className="board__buttons">
        <Button onClick={() => ask("stop")}>{t("discord.stop")}</Button>
      </div>
    );
  }
  const theirs = servers?.servers;
  return (
    <>
      <div className="board__buttons">
        <Button onClick={() => ask("servers")}>
          {t(servers ? "discord.again" : "discord.choose")}
        </Button>
      </div>
      <div role="status">
        {servers && !theirs ? <p>{t("discord.unreachable")}</p> : null}
        {theirs?.length === 0 ? <p>{t("discord.none")}</p> : null}
        {chosen ? <p>{t("discord.making", { server: chosen })}</p> : null}
      </div>
      {theirs && theirs.length > 0 ? (
        <label className="board__check">
          <input
            type="checkbox"
            checked={playersOnly}
            onChange={(event) => setPlayersOnly(event.target.checked)}
          />
          <span>{t("discord.playersOnly")}</span>
        </label>
      ) : null}
      {theirs && theirs.length > 0 ? (
        <ul className="voice__servers" aria-label={t("discord.yours")}>
          {theirs.map((server) => (
            <li key={server.id}>
              <Button
                onClick={() => {
                  setChosen(server.name);
                  ask({ use: { server: server.id, players_only: playersOnly } });
                }}
              >
                {t("discord.use", { server: server.name })}
              </Button>
            </li>
          ))}
        </ul>
      ) : null}
      {servers ? (
        <p>
          <a href={servers.invite} target="_blank" rel="noreferrer">
            {t("discord.invite")}
          </a>
        </p>
      ) : null}
    </>
  );
}
