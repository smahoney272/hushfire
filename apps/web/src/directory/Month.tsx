import { Link } from "@tanstack/react-router";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { Found, ListingView } from "./generated/protocol";
import { firstDay, startOf, weeksOf } from "./months";

interface MonthProps {
  month: string;
  found: readonly Found[];
  /** When they were fetched, in seconds since 1970. */
  now: number;
}

/** What a month is called, such as "January 2027". */
export function useMonthName(): (month: string) => string {
  const { i18n } = useTranslation();
  return useMemo(() => {
    const name = new Intl.DateTimeFormat(i18n.language, { month: "long", year: "numeric" });
    return (month) => name.format(startOf(month));
  }, [i18n.language]);
}

/** A month's games on a calendar, each on the day it starts here. */
export function Month({ month, found, now }: MonthProps) {
  const { t, i18n } = useTranslation();
  const { language } = i18n;
  const called = useMonthName();
  const [time, short, long] = useMemo(
    () => [
      new Intl.DateTimeFormat(language, { timeStyle: "short" }),
      new Intl.DateTimeFormat(language, { weekday: "short" }),
      new Intl.DateTimeFormat(language, { weekday: "long" }),
    ],
    [language],
  );
  const first = firstDay(language);
  const weeks = weeksOf(month, first);
  // The 3rd of January 2027 is a Sunday.
  const heads = Array.from({ length: 7 }, (_, day) => new Date(2027, 0, 3 + first + day));
  const on = (day: Date): ListingView[] =>
    found
      .map(({ listing }) => listing)
      .filter(({ starts_at }) => new Date(starts_at * 1000).toDateString() === day.toDateString());
  const today = new Date(now * 1000).toDateString();
  return (
    <div
      className="directory__scroll directory__month"
      role="region"
      aria-label={t("directory.calendar.label")}
      // It scrolls sideways on a phone, and the keyboard has to be able to do that too.
      tabIndex={0}
    >
      <table>
        <caption className="hf-heading">{called(month)}</caption>
        <thead>
          <tr>
            {heads.map((day) => (
              <th key={day.getDay()} scope="col" abbr={long.format(day)}>
                {short.format(day)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {weeks.map((week, at) => (
            <tr key={at}>
              {week.map((day, place) =>
                day ? (
                  <td key={place} aria-current={day.toDateString() === today ? "date" : undefined}>
                    <span className="directory__date">
                      {day.toDateString() === today
                        ? t("directory.calendar.today", { date: day.getDate() })
                        : day.getDate()}
                    </span>
                    <Games listings={on(day)} time={time} />
                  </td>
                ) : (
                  <td key={place} />
                ),
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Games({ listings, time }: { listings: ListingView[]; time: Intl.DateTimeFormat }) {
  if (listings.length === 0) return null;
  return (
    <ul>
      {listings.map(({ id, starts_at, says }) => (
        <li key={id}>
          {time.format(starts_at * 1000)}{" "}
          <Link to="/games/$listing" params={{ listing: id }} lang={says.language}>
            {says.title}
          </Link>
        </li>
      ))}
    </ul>
  );
}
