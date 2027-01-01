import { Button } from "@hushfire/ui";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchChannels, fetchOnDiscord, fetchServers, postToDiscord, stopDiscord } from "./api";
import { DiscordServers } from "./DiscordServers";
import type { DiscordChannel, DiscordServer, OnDiscord } from "./generated/protocol";
import type { SpaceNews } from "./News";
import { Part } from "./Part";
import type { Change } from "./usePlace";

interface DiscordPartProps {
  at: string;
  /** Whether its games are posted there. */
  on: boolean;
  news: SpaceNews | undefined;
  change: Change;
}

/** Posting a space's listed games to a channel on Discord, for whoever changes its settings (ADR 0159). */
export function DiscordPart({ at, on, news, change }: DiscordPartProps) {
  const { t } = useTranslation();
  const [now, setNow] = useState<OnDiscord>();
  // The channel can change while it stays on, and that's always followed by news.
  useEffect(() => {
    let here = true;
    void fetchOnDiscord(at).then((answer) => {
      if (here && answer.ok) setNow(answer.value);
    });
    return () => {
      here = false;
    };
  }, [at, on, news]);
  const posted = on ? now?.on : undefined;
  return (
    <Part at="discord" news={news} title={t("spaces.discord.title")}>
      <p>{posted ? t("spaces.discord.on", { ...posted }) : t("spaces.discord.off")}</p>
      <p>{t("spaces.discord.lead")}</p>
      {posted?.refused ? (
        <p role="alert" className="board__problem">
          {t("spaces.discord.shutOut")}
        </p>
      ) : null}
      <Channels at={at} invite={now?.invite} change={change} />
      {on ? (
        <div className="board__buttons">
          <Button
            variant="secondary"
            onClick={() =>
              void change("discord", () => stopDiscord(at), t("spaces.discord.stopped"))
            }
          >
            {t("spaces.discord.stop")}
          </Button>
        </div>
      ) : null}
    </Part>
  );
}

interface ChannelsProps {
  at: string;
  /** Where to add the bot to a server. */
  invite: string | undefined;
  change: Change;
}

/** Choosing the server, and then the channel. */
function Channels({ at, invite, change }: ChannelsProps) {
  const { t } = useTranslation();
  const id = useId();
  const [server, setServer] = useState<DiscordServer>();
  const [channels, setChannels] = useState<DiscordChannel[]>();
  const [channel, setChannel] = useState("");
  // Closes the list once one is chosen.
  const [posted, setPosted] = useState(0);

  const look = () => {
    setServer(undefined);
    return fetchServers(at);
  };
  const open = async (chosen: DiscordServer) => {
    const answer = await fetchChannels(at, chosen.id);
    if (answer.ok) {
      setServer(chosen);
      setChannels(answer.value);
      setChannel(answer.value[0]?.id ?? "");
    }
    return answer;
  };
  const post = async (on: DiscordServer) => {
    const said = t("spaces.discord.started");
    const done = await change("discord", () => postToDiscord(at, { server: on.id, channel }), said);
    if (!done) return;
    setServer(undefined);
    setPosted(posted + 1);
  };
  return (
    <DiscordServers
      key={posted}
      choose={t("spaces.discord.choose")}
      look={look}
      see={(name) => t("spaces.discord.see", { server: name })}
      open={open}
      note={server && channels?.length === 0 ? t("spaces.discord.noChannels") : undefined}
      invite={invite}
    >
      {server && channels && channels.length > 0 ? (
        <>
          <div className="board__field">
            <label htmlFor={`${id}-channel`}>
              {t("spaces.discord.channel", { server: server.name })}
            </label>
            <select
              id={`${id}-channel`}
              value={channel}
              onChange={(event) => setChannel(event.target.value)}
            >
              {channels.map((each) => (
                <option key={each.id} value={each.id}>
                  {t(each.adults ? "spaces.discord.adults" : "spaces.discord.named", {
                    channel: each.name,
                  })}
                </option>
              ))}
            </select>
          </div>
          <div className="board__buttons">
            <Button onClick={() => void post(server)}>{t("spaces.discord.start")}</Button>
          </div>
        </>
      ) : null}
    </DiscordServers>
  );
}
