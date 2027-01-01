import { Button } from "@hushfire/ui";
import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Answer } from "./api";
import type { DiscordServer, SpaceRefused } from "./generated/protocol";

interface DiscordServersProps {
  /** The button that looks for them, until it has. */
  choose: string;
  look: () => Promise<Answer<DiscordServer[] | null>>;
  /** The button for one of them. */
  see: (server: string) => string;
  open: (server: DiscordServer) => Promise<Answer<unknown>>;
  /** Something about the one that's open, said as it opens. */
  note?: string | undefined;
  /** Where to add the bot to a server. */
  invite: string | undefined;
  /** What to choose on the one that's open. */
  children: ReactNode;
}

/** Choosing one of the Discord servers this person manages and our bot is on. */
export function DiscordServers(props: DiscordServersProps) {
  const { choose, look, see, open, note, invite, children } = props;
  const { t } = useTranslation();
  const [servers, setServers] = useState<DiscordServer[] | null>();
  const [problem, setProblem] = useState<SpaceRefused>();
  const find = async () => {
    setProblem(undefined);
    const answer = await look();
    if (answer.ok) setServers(answer.value);
    else setProblem(answer.reason);
  };
  const show = async (server: DiscordServer) => {
    setProblem(undefined);
    const answer = await open(server);
    if (!answer.ok) setProblem(answer.reason);
  };
  return (
    <>
      <div className="board__buttons">
        <Button variant="secondary" onClick={() => void find()}>
          {servers === undefined ? choose : t("discord.again")}
        </Button>
      </div>
      <div role="status">
        {servers === null ? <p>{t("discord.refused.no-discord")}</p> : null}
        {servers?.length === 0 ? <p>{t("discord.none")}</p> : null}
        {note ? <p>{note}</p> : null}
      </div>
      {problem ? (
        <p role="alert" className="board__problem">
          {t(problem === "unavailable" ? "discord.unreachable" : `spaces.problem.${problem}`)}
        </p>
      ) : null}
      {servers && servers.length > 0 ? (
        <ul className="spaces__list" aria-label={t("discord.yours")}>
          {servers.map((each) => (
            <li key={each.id}>
              <Button variant="secondary" onClick={() => void show(each)}>
                {see(each.name)}
              </Button>
            </li>
          ))}
        </ul>
      ) : null}
      {children}
      {servers && invite ? (
        <p>
          <a href={invite} target="_blank" rel="noreferrer">
            {t("discord.invite")}
          </a>
        </p>
      ) : null}
    </>
  );
}
