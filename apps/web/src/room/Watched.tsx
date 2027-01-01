import { Button, useAnnounce } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { LinkToShare } from "../shared/LinkToShare";
import { FollowSomeone, WatchRulesForm, type Seated } from "./watching/SeeMore";
import { PointOut } from "./watching/PointOut";
import { OverlayLink } from "./overlay/OverlayLink";
import type { WatchAsk, Watching } from "./generated/protocol";

interface WatchedProps {
  /** That people can watch, and what this person is told of them. Nothing while nobody can. */
  watching: Watching | undefined;
  /** Whether this person decides if people can watch. */
  leads: boolean;
  ask: (ask: WatchAsk) => void;
  onLeave: () => void;
  /** Everyone at the table, while a game is played. */
  seats?: readonly Seated[] | undefined;
  /** Whether the rules run the game. */
  byRules?: boolean | undefined;
  /** The end of the watch link and this device's key, for someone watching who can put the game on a stream. */
  overlay?: { link: string; secret: string } | undefined;
}

/**
 * People watching a room without playing (ADR 0096). Everyone is told that they can and how many are. Whoever
 * runs the room sees who, and whoever leads it turns it on or off.
 */
export function Watched({
  watching,
  leads,
  ask,
  onLeave,
  seats = [],
  byRules = false,
  overlay,
}: WatchedProps) {
  const { t } = useTranslation();
  const id = useId();
  if (!watching && !leads) return null;
  const desk = watching?.desk;
  return (
    <section className="board__section" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-subheading">
        {t("room.watch.title")}
      </h2>
      {watching ? <p>{t("room.watch.count", { count: watching.count })}</p> : null}
      {watching?.you ? (
        <div className="board__buttons">
          <Button onClick={onLeave}>{t("room.watch.leave")}</Button>
        </div>
      ) : null}
      {watching?.you ? <FollowSomeone watching={watching} ask={ask} seats={seats} /> : null}
      {watching?.you && overlay ? (
        watching.streams ? (
          <>
            <OverlayLink {...overlay} />
            <PointOut marks={watching.marks} seats={seats} ask={ask} />
          </>
        ) : (
          <p className="hf-small board__muted">{t("overlay.not")}</p>
        )
      ) : null}
      {desk ? (
        <>
          <p className="hf-small board__muted">{t("room.watch.whoSees")}</p>
          {desk.people.length > 0 ? (
            <ul className="room__people" aria-label={t("room.watch.people")}>
              {desk.people.map(({ id: person, name, connected }) => (
                <li key={person}>
                  <span>
                    {name}
                    {connected ? null : (
                      <span className="board__muted"> · {t("board.players.away")}</span>
                    )}
                  </span>
                  {leads ? (
                    <Twice
                      ask={t("room.watch.sendAway", { name })}
                      sure={t("room.watch.sendAwaySure", { name })}
                      onSure={() => ask({ remove: { person } })}
                    />
                  ) : null}
                </li>
              ))}
            </ul>
          ) : null}
        </>
      ) : null}
      {leads && watching ? (
        <WatchRulesForm watching={watching} ask={ask} byRules={byRules} />
      ) : null}
      {leads ? <Switch link={desk?.link} onSwitch={(on) => ask(on ? "open" : "close")} /> : null}
    </section>
  );
}

interface SwitchProps {
  /** The end of the link to watch from, while there is one. */
  link: string | undefined;
  onSwitch: (on: boolean) => void;
}

/** Turns watching on or off, for whoever leads the room. */
function Switch({ link, onSwitch }: SwitchProps) {
  const { t } = useTranslation();
  if (link === undefined) {
    return (
      <>
        <p className="hf-small board__muted">{t("room.watch.help")}</p>
        <div className="board__buttons">
          <Button onClick={() => onSwitch(true)}>{t("room.watch.open")}</Button>
        </div>
      </>
    );
  }
  return (
    <>
      <LinkToShare
        url={`${window.location.origin}/watch/${link}`}
        label={t("room.watch.link")}
        help={t("room.watch.linkHelp")}
      />
      <Twice
        ask={t("room.watch.close")}
        sure={t("room.watch.closeSure")}
        onSure={() => onSwitch(false)}
      />
    </>
  );
}

interface TwiceProps {
  ask: string;
  sure: string;
  onSure: () => void;
}

/** A button that takes a second tap, which it says out loud as well. */
function Twice({ ask, sure, onSure }: TwiceProps) {
  const announce = useAnnounce();
  const [asked, setAsked] = useState(false);
  return (
    <Button
      onClick={() => {
        if (asked) {
          onSure();
          return;
        }
        setAsked(true);
        announce(sure);
      }}
      onBlur={() => setAsked(false)}
    >
      {asked ? sure : ask}
    </Button>
  );
}
