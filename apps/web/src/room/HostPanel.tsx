import type { Prompt, SeatId } from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { Button } from "@hushfire/ui";
import { useId, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { ExtraTime } from "../board/ExtraTime";
import { Choose, type Candidate } from "./Choose";
import type { Handing } from "./connection";
import { HostPrompts } from "./HostPrompts";
import type { LobbyPerson, PersonId, Reported } from "./generated/protocol";

interface HostPanelProps {
  /** Whether a game is being played. */
  playing: boolean;
  /** Whether the day is being timed, so that it can have longer. */
  timed: boolean;
  /** The players everyone is shown as gone, with their names. */
  gone: { seat: SeatId; name: string }[];
  /** Everyone playing. */
  players: { seat: SeatId; name: string }[];
  /** Who's in the room without a seat. */
  waiting: LobbyPerson[];
  /** Who else could host. */
  others: Candidate[];
  act: (action: Action) => void;
  onReplace: (person: PersonId, seat: SeatId) => void;
  onHandOver: (to: Reported) => Promise<Handing>;
  /** Ends the game, or goes back to the lobby once it's over. */
  onLobby: () => void;
  /** What the game offers them now. */
  prompts?: Prompt[] | undefined;
  /** Each seat's name. */
  names: string[];
  /** The game being played, for its words. */
  game?: string | undefined;
  /** Locking and closing the room. */
  children?: ReactNode;
}

/** For the host of a game the rules run, who plays too: what looks after the table, and shows nothing hidden. */
export function HostPanel(props: HostPanelProps) {
  const { playing, timed, gone, players, waiting, others, act, onReplace, onHandOver, onLobby } =
    props;
  const { t } = useTranslation();
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const [ending, setEnding] = useState(false);
  const [refused, setRefused] = useState<Exclude<Handing, "done">>();
  const handOver = async (to: Reported) => {
    const outcome = await onHandOver(to);
    setRefused(outcome === "done" ? undefined : outcome);
  };
  const instead = waiting.map(({ id: person, name }) => ({ to: { person }, name }));
  return (
    <section aria-labelledby={id} className="board__section room__keep">
      <h2 id={id} ref={heading} className="hf-heading" tabIndex={-1}>
        {t("room.host.title")}
      </h2>
      <p className="hf-small board__muted">{t("room.host.help")}</p>
      {playing ? (
        <HostPrompts
          prompts={props.prompts ?? []}
          names={props.names}
          game={props.game}
          act={act}
          onTaken={() => heading.current?.focus()}
        />
      ) : null}
      {playing && timed ? (
        <div className="board__buttons">
          <Button onClick={() => act("more-time")}>{t("room.host.moreTime")}</Button>
        </div>
      ) : null}
      {playing && players.length > 0 ? (
        <details className="board__more">
          <summary>{t("board.extraTime.title")}</summary>
          <ExtraTime players={players} act={act} />
        </details>
      ) : null}
      {playing && gone.length > 0 ? (
        <ul className="room__waiting">
          {gone.map(({ seat, name }) => (
            <li key={seat} className="board__fix">
              <p>{t("room.host.gone", { name })}</p>
              <Choose
                label={t("room.host.replace", { name })}
                help={t("room.host.replaceHelp", { name })}
                go={(who) => t("room.host.replaceWith", { who, name })}
                from={instead}
                onChoose={(to) => {
                  if ("person" in to) onReplace(to.person, seat);
                }}
              />
              <Button onClick={() => act({ leave: { seat } })}>
                {t("room.host.takeOut", { name })}
              </Button>
            </li>
          ))}
        </ul>
      ) : null}
      {refused ? (
        <p role="alert" className="board__problem">
          {t(`room.narrators.refused.${refused}`)}
        </p>
      ) : null}
      <Choose
        label={t("room.host.handOver")}
        help={t("room.host.handOverHelp")}
        go={(name) => t("room.host.handTo", { name })}
        from={others}
        onChoose={(to) => void handOver(to)}
      />
      <div className="board__buttons">
        {!playing ? (
          <Button variant="primary" onClick={onLobby}>
            {t("room.again")}
          </Button>
        ) : ending ? (
          <>
            <p role="alert">{t("room.host.endSure")}</p>
            <Button onClick={onLobby}>{t("room.host.endYes")}</Button>
            <Button
              variant="primary"
              onClick={() => {
                setEnding(false);
                heading.current?.focus();
              }}
            >
              {t("room.host.endNo")}
            </Button>
          </>
        ) : (
          <Button onClick={() => setEnding(true)}>{t("room.host.end")}</Button>
        )}
      </div>
      {props.children}
    </section>
  );
}
