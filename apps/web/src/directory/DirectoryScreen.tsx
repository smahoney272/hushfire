import { Button } from "@hushfire/ui";
import { Link, useLocation, useNavigate, useSearch } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useGamesNow } from "../game/useGamesNow";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { findListings } from "./api";
import { anything, chosen, reasonsFor, utcOffset, wantedIn, type Choices } from "./choices";
import { Circles } from "./Circles";
import { FindForm } from "./FindForm";
import type { Directory, Order } from "./generated/protocol";
import { NoDirectory } from "./NoDirectory";
import { Month, useMonthName } from "./Month";
import { isMonth, monthOf, monthsLater } from "./months";
import { Rows } from "./Rows";
import { SavedSearches } from "./SavedSearches";
import { SaveToCalendar } from "./SaveToCalendar";
import { Skyline } from "./Skyline";
import { useListingWords } from "./words";
import { Repeating } from "./Repeating";
import { YourGames } from "./YourGames";
import "../board/board.css";
import "../spaces/spaces.css";
import "./directory.css";

const layouts = ["circles", "list", "calendar"] as const;
type Layout = (typeof layouts)[number];
const orders: readonly Order[] = ["fit", "soonest"];

/** How far ahead a game can be listed, in days. */
const DAYS_AHEAD = 90;

interface Shown {
  as?: Layout;
  by?: Order;
  /** The month on the calendar, if it isn't this one. */
  month?: string;
}

/** How to show the games, in the address, so a link or going back keeps it. What's looked for isn't there: that
 * can say something about whoever's looking. */
export const layoutInSearch = ({ as, by, month }: Record<string, unknown>): Shown => ({
  ...(as === "list" || as === "calendar" ? { as } : {}),
  ...(by === "soonest" ? { by } : {}),
  ...(as === "calendar" && isMonth(month) ? { month } : {}),
});

/** What's at `/games`: the listed games someone could join. */
export function DirectoryRoute() {
  return instance.rooms.online === "public" ? <DirectoryScreen /> : <NoDirectory />;
}

/** The games fetched so far, when, and what they're the answer to. */
type Fetched = Directory & { now: number; to: string };

function DirectoryScreen() {
  const { t, i18n } = useTranslation();
  usePageTitle(t("directory.title"));
  useGamesNow();
  const navigate = useNavigate();
  const shown = layoutInSearch(useSearch({ strict: false }));
  const { as = "circles" } = shown;
  const [thisMonth] = useState(() => monthOf(new Date()));
  const month = as === "calendar" ? (shown.month ?? thisMonth) : undefined;
  // A calendar has its own order.
  const by = month === undefined ? (shown.by ?? "fit") : "soonest";
  // Going anywhere makes the same choices again as a new object, which isn't a reason to look again.
  const asked = JSON.stringify(useLocation({ select: ({ state }) => state.games }) ?? anything);
  const choices = useMemo(() => JSON.parse(asked) as Choices, [asked]);
  const question = JSON.stringify([asked, by, month]);
  const [fetched, setFound] = useState<Fetched>();
  // What was found for something else isn't shown as if it were for this.
  const found = fetched?.to === question ? fetched : undefined;
  const [problem, setProblem] = useState<SpaceRefused>();
  /** Counts the times it's asked, so only the last one's answer is shown. */
  const asking = useRef(0);
  const games = useRef<HTMLDivElement>(null);
  /** The first of the games that have just been added, to go to. */
  const added = useRef<string>(undefined);

  const load = useCallback(
    (before?: Fetched) => {
      const ask = ++asking.current;
      const now = Date.now() / 1000;
      const search = {
        wanted: wantedIn(choices, month),
        order: by,
        language: i18n.language,
        utc_offset: utcOffset(),
        after: before?.next ?? null,
      };
      void findListings(search).then((answer) => {
        if (ask !== asking.current) return;
        if (!answer.ok) {
          setProblem(answer.reason);
          return;
        }
        const { listings, next } = answer.value;
        if (before) added.current = listings[0]?.listing.id;
        setProblem(undefined);
        setFound({
          listings: [...(before?.listings ?? []), ...listings],
          next,
          now: before?.now ?? now,
          to: question,
        });
      });
    },
    [choices, by, month, question, i18n.language],
  );
  useEffect(() => load(), [load]);
  useEffect(() => {
    if (added.current === undefined) return;
    const link = [...(games.current?.querySelectorAll("a") ?? [])].find((a) =>
      a.pathname.endsWith(`/${added.current ?? ""}`),
    );
    added.current = undefined;
    link?.focus();
  }, [found]);

  const find = (next: Choices) => {
    // Emptied first, so the number found is said again even if it's the same.
    setFound(undefined);
    setProblem(undefined);
    if (JSON.stringify(next) === asked) load();
    else void navigate({ to: "/games", search: true, state: { games: next } });
  };

  const { day, why } = useListingWords();
  const today = found?.listings.filter(
    ({ listing }) => day(listing.starts_at, found.now) === t("directory.today"),
  );
  const none = found?.listings.length === 0 && chosen(choices);
  const Layout = as === "list" ? Rows : Circles;
  const any = found !== undefined && found.listings.length > 0;
  const count = month === undefined ? (found?.next ? "foundMore" : "found") : "calendar.found";
  return (
    <div className="directory">
      <header>
        <Skyline today={today?.length ?? 0} />
        <h1 className="hf-moment">{t("directory.title")}</h1>
        <p>{t("directory.lead")}</p>
        <Link to="/games/now" className="hf-button hf-button--primary">
          {t("directory.now.title")}
        </Link>
        <p>
          <Link to="/games/record">{t("directory.record.title")}</Link>
        </p>
      </header>
      <YourGames />
      <Repeating />
      <FindForm key={asked} choices={choices} onFind={find} />
      <SavedSearches choices={choices} onUse={find} />
      {any || month !== undefined ? <HowShown {...shown} /> : null}
      {month === undefined ? null : <MonthLinks month={month} first={thisMonth} shown={shown} />}
      <p role="status">
        {none
          ? t("directory.none")
          : found
            ? t(`directory.${count}`, { count: found.listings.length })
            : problem
              ? ""
              : t("spaces.loading")}
      </p>
      {found ? (
        <div ref={games} className="directory__found">
          {month === undefined ? (
            <Layout
              found={found.listings}
              now={found.now}
              why={by === "fit" ? (one) => why(reasonsFor(one.why, choices)) : undefined}
            />
          ) : (
            <Month month={month} found={found.listings} now={found.now} />
          )}
        </div>
      ) : null}
      {problem ? <SpaceProblem reason={problem} onRetry={() => load(found)} /> : null}
      {found?.next && !problem ? (
        <div className="board__buttons">
          <Button onClick={() => load(found)}>{t("directory.more")}</Button>
        </div>
      ) : null}
      {any ? (
        <SaveToCalendar listings={found.listings.map(({ listing }) => listing)} now={found.now} />
      ) : null}
    </div>
  );
}

/** Goes to the months before and after, as far as a game can be listed. */
function MonthLinks({ month, first, shown }: { month: string; first: string; shown: Shown }) {
  const { t } = useTranslation();
  const called = useMonthName();
  const [last] = useState(() => monthOf(new Date(Date.now() + DAYS_AHEAD * 24 * 60 * 60 * 1000)));
  const ends = [
    ["before", monthsLater(month, -1)],
    ["after", monthsLater(month, 1)],
  ] as const;
  return (
    <nav className="board__buttons" aria-label={t("directory.calendar.months")}>
      {ends
        .filter(([, to]) => to >= first && to <= last)
        .map(([way, to]) => (
          <Link
            key={way}
            to="/games"
            search={layoutInSearch({ ...shown, month: to === first ? undefined : to })}
            state
            className="hf-button hf-button--secondary"
          >
            {t(`directory.calendar.${way}`, { month: called(to) })}
          </Link>
        ))}
    </nav>
  );
}

/** Which games come first, and what they're shown as. */
function HowShown({ as = "circles", by = "fit" }: Shown) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const id = useId();
  const show = (change: Shown) =>
    void navigate({
      to: "/games",
      search: layoutInSearch({ as, by, ...change }),
      state: true,
      replace: true,
    });
  return (
    <div className="directory__how">
      {as === "calendar" ? null : (
        <>
          <fieldset className="directory__layouts" aria-describedby={`${id}-means`}>
            <legend>{t("directory.order.title")}</legend>
            {orders.map((order) => (
              <label key={order} className="board__check">
                <input
                  type="radio"
                  name={`${id}-order`}
                  checked={order === by}
                  onChange={() => show({ by: order })}
                />
                {t(`directory.order.${order}`)}
              </label>
            ))}
          </fieldset>
          <p id={`${id}-means`} className="hf-small board__muted">
            {t("directory.order.means")}
          </p>
        </>
      )}
      <fieldset className="directory__layouts">
        <legend>{t("directory.layout.title")}</legend>
        {layouts.map((layout) => (
          <label key={layout} className="board__check">
            <input
              type="radio"
              name={`${id}-layout`}
              checked={layout === as}
              onChange={() => show({ as: layout })}
            />
            {t(`directory.layout.${layout}`)}
          </label>
        ))}
      </fieldset>
    </div>
  );
}
