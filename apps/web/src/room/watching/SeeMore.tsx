import type { SeatId } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Watching, WatchAsk, WatchRules } from "../generated/protocol";

/** How far behind whoever leads the room can choose for people to see, in minutes. */
const delays = [2, 5, 10, 15, 30];

/** Someone at the table. */
export interface Seated {
  seat: SeatId;
  name: string;
}

interface Asks {
  watching: Watching;
  ask: (ask: WatchAsk) => void;
}

/**
 * For someone watching: what they're shown besides the table, and asking a player to let them see what that player sees
 * (ADR 0166).
 */
export function FollowSomeone({ watching, ask, seats }: Asks & { seats: readonly Seated[] }) {
  const { t } = useTranslation();
  const id = useId();
  const [chosen, setChosen] = useState<string>();
  const { shown, asked, rules } = watching;
  if (!rules) return null;
  const named = (seat: SeatId) =>
    seats.find((one) => one.seat === seat)?.name ?? t("table.seatNumber", { n: seat + 1 });
  if (shown && "truth" in shown) return null;
  if (shown) {
    return (
      <div className="board__buttons">
        <Button onClick={() => ask({ follow: { seat: null } })}>{t("room.see.back")}</Button>
      </div>
    );
  }
  if (!rules.follow) return null;
  if (asked !== undefined) {
    return (
      <>
        <p>{t("room.see.asked", { name: named(asked) })}</p>
        <div className="board__buttons">
          <Button onClick={() => ask({ follow: { seat: null } })}>{t("room.see.unask")}</Button>
        </div>
      </>
    );
  }
  const seat = seats.find((one) => String(one.seat) === chosen) ?? seats[0];
  if (!seat) return null;
  return (
    <>
      <div className="board__field">
        <label htmlFor={`${id}-whom`}>{t("room.see.whom")}</label>
        <select
          id={`${id}-whom`}
          aria-describedby={`${id}-help`}
          value={String(seat.seat)}
          onChange={(event) => setChosen(event.target.value)}
        >
          {seats.map((one) => (
            <option key={one.seat} value={String(one.seat)}>
              {one.name}
            </option>
          ))}
        </select>
      </div>
      <p id={`${id}-help`} className="hf-small board__muted">
        {t("room.see.whomHelp")}
      </p>
      <div className="board__buttons">
        <Button onClick={() => ask({ follow: { seat: seat.seat } })}>{t("room.see.ask")}</Button>
      </div>
    </>
  );
}

/** What someone watching is shown besides the table, in words, if it's anything. */
export function useShownWords() {
  const { t } = useTranslation();
  return ({ shown, rules }: Watching, named: (seat: SeatId) => string): string | undefined => {
    if (!shown || !rules) return undefined;
    const late = "truth" in shown ? shown.truth === "delayed" : !rules.live;
    const what =
      "truth" in shown
        ? t("room.see.truth")
        : t("room.see.follows", { name: named(shown.follows) });
    return late ? `${what} ${t("room.see.late", { count: rules.minutes })}` : what;
  };
}

/** For a player: who has asked to see what they see, and who does. */
export function Followers({ watching, ask }: Asks) {
  const { t } = useTranslation();
  const { asks = [], followers = [], rules } = watching;
  if (!rules || asks.length + followers.length === 0) return null;
  return (
    <section className="board__section" aria-label={t("room.see.yours")}>
      {asks.map(({ id, name }) => (
        <div key={id}>
          <p>{t("room.see.asks", { name })}</p>
          <p className="hf-small board__muted">
            {t(rules.live ? "room.see.asksLive" : "room.see.asksLate", { count: rules.minutes })}
          </p>
          <div className="board__buttons">
            <Button onClick={() => ask({ let: { person: id, may: true } })}>
              {t("room.see.let", { name })}
            </Button>
            <Button onClick={() => ask({ let: { person: id, may: false } })}>
              {t("room.see.refuse", { name })}
            </Button>
          </div>
        </div>
      ))}
      {followers.map(({ id, name }) => (
        <div key={id}>
          <p>{t("room.see.followed", { name })}</p>
          <div className="board__buttons">
            <Button onClick={() => ask({ let: { person: id, may: false } })}>
              {t("room.see.stop", { name })}
            </Button>
          </div>
        </div>
      ))}
    </section>
  );
}

/** For whoever leads the room: how people watching can see more, and who's shown the truth. */
export function WatchRulesForm({
  watching,
  ask,
  byRules,
}: Asks & {
  /** Whether the rules run the game, so nobody can be shown everything. */
  byRules: boolean;
}) {
  const { t } = useTranslation();
  const id = useId();
  const { rules, desk } = watching;
  if (!rules || !desk) return null;
  const change = (now: Partial<WatchRules>) => ask({ "set-rules": { ...rules, ...now } });
  const late = delays.includes(rules.minutes) ? delays : [...delays, rules.minutes];
  const minutes = (count: number) => t("room.see.minutes", { count });
  const refused = desk.people.find((one) => one.id === desk.refused);
  return (
    <>
      <fieldset className="room__run-by">
        <legend className="hf-label">{t("room.see.title")}</legend>
        <label className="board__check">
          <input
            type="checkbox"
            checked={rules.follow}
            aria-describedby={`${id}-follow`}
            onChange={(event) => change({ follow: event.target.checked })}
          />
          {t("room.see.follow")}
        </label>
        <p id={`${id}-follow`} className="hf-small board__muted">
          {t("room.see.followHelp")}
        </p>
        {rules.follow ? (
          <>
            <label className="board__check">
              <input
                type="checkbox"
                checked={rules.live}
                aria-describedby={`${id}-live`}
                onChange={(event) => change({ live: event.target.checked })}
              />
              {t("room.see.live")}
            </label>
            <p id={`${id}-live`} className="hf-small board__muted">
              {t("room.see.liveHelp")}
            </p>
          </>
        ) : null}
        <div className="board__field">
          <label htmlFor={`${id}-minutes`}>{t("room.see.delay")}</label>
          <select
            id={`${id}-minutes`}
            value={rules.minutes}
            onChange={(event) => change({ minutes: Number(event.target.value) })}
          >
            {late.map((count) => (
              <option key={count} value={count}>
                {minutes(count)}
              </option>
            ))}
          </select>
        </div>
      </fieldset>
      {byRules
        ? null
        : desk.people.map(({ id: person, name }) => {
            const theirs = desk.shown?.find((one) => one.person === person)?.watches;
            const now = theirs && "truth" in theirs ? theirs.truth : "table";
            return (
              <div key={person} className="board__field">
                <label htmlFor={`${id}-${person}`}>{t("room.see.shown", { name })}</label>
                <select
                  id={`${id}-${person}`}
                  value={now}
                  onChange={({ target: { value } }) =>
                    ask({
                      show: {
                        person,
                        truth: value === "delayed" || value === "live" ? value : null,
                      },
                    })
                  }
                >
                  <option value="table">{t("room.see.table")}</option>
                  <option value="delayed">
                    {t("room.see.everythingLate", { count: rules.minutes })}
                  </option>
                  <option value="live">{t("room.see.everythingLive")}</option>
                </select>
              </div>
            );
          })}
      <p role="status" className="board__problem">
        {refused ? t("room.see.refused", { name: refused.name }) : ""}
      </p>
    </>
  );
}
