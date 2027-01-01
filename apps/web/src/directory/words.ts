import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { gameTitle } from "../game/wording";
import { useInstanceNow } from "../instance/useInstanceNow";
import type { Audience } from "../safety/generated/protocol";
import { listIn } from "../shared/formats";
import type { Comfort, KudosCount, ListingView, Reason } from "./generated/protocol";

/** Everything that can make a game easier to play, in the order it's shown. */
export const comforts: readonly Comfort[] = [
  "text-only",
  "captions",
  "extra-time",
  "screen-reader",
  "no-video",
  "step-free",
];
/** Those that only mean something online, and only in person. */
const [online, inPerson]: readonly (readonly Comfort[])[] = [
  ["captions", "no-video"],
  ["step-free"],
];
/** Those a listing can say, by where it's played. */
export const comfortsFor = (meets: boolean): Comfort[] =>
  comforts.filter((comfort) => !(meets ? online : inPerson)?.includes(comfort));

/** How long a game can be said to last, in minutes. */
export const lengths = [30, 45, 60, 90, 120, 150, 180, 240, 300, 360];
/** The languages to choose from, besides one a listing has already. */
export const tongues =
  "ar bn cs da de el en es fa fi fr he hi hu id it ja ko ms nl no pl pt ro ru sv sw ta th tl tr uk ur vi zh".split(
    " ",
  );

const DAY = 24 * 60 * 60;

/** The day a time is on, for this device: 0 for today, 1 for tomorrow. */
function daysAhead(seconds: number, now: number): number {
  const midnight = (at: number) => new Date(at * 1000).setHours(0, 0, 0, 0) / 1000;
  // Two days a year have an hour more or less.
  return Math.round((midnight(seconds) - midnight(now)) / DAY);
}

/** Puts what a listing says into the app's language, and its times into this device's time zone. */
export function useListingWords() {
  const { t, i18n } = useTranslation();
  const { language } = i18n;
  const { safety } = useInstanceNow();
  return useMemo(() => {
    const time = new Intl.DateTimeFormat(language, { timeStyle: "short" });
    const date = new Intl.DateTimeFormat(language, {
      weekday: "long",
      day: "numeric",
      month: "long",
    });
    const zone = new Intl.DateTimeFormat(language, { timeZoneName: "long" });
    const near = new Intl.RelativeTimeFormat(language);
    const names = new Intl.DisplayNames([language, "en"], { type: "language" });
    const amount = (value: number, unit: "hour" | "minute") =>
      new Intl.NumberFormat(language, { style: "unit", unit, unitDisplay: "long" }).format(value);

    /** The day, such as "Tomorrow" or "Saturday, 2 January". */
    const day = (seconds: number, now: number) => {
      const ahead = daysAhead(seconds, now);
      if (ahead === 0) return t("directory.today");
      return ahead === 1 ? t("directory.tomorrow") : date.format(seconds * 1000);
    };
    const whom = (audience: Audience) =>
      t(`room.audience.${audience}`, { least: safety.minimum_age });
    /** The day and the time. */
    const at = (seconds: number, now: number) => [day(seconds, now), time.format(seconds * 1000)];
    return {
      day,
      at: (seconds: number, now: number) => listIn(language, at(seconds, now), "beside"),
      /** The day and the time, and how long until then if that's soon. */
      starts: (seconds: number, now: number) => {
        const minutes = Math.max(1, Math.round((seconds - now) / 60));
        const parts = at(seconds, now);
        // One that has started is only shown to those in it.
        if (seconds <= now) return listIn(language, parts, "beside");
        if (minutes < 60) parts.push(near.format(minutes, "minute"));
        else if (minutes < 12 * 60) parts.push(near.format(Math.round(minutes / 60), "hour"));
        return listIn(language, parts, "beside");
      },
      /** How long it lasts, such as "1 hour, 30 minutes". */
      long: (minutes: number) => {
        const parts = [];
        if (minutes >= 60) parts.push(amount(Math.floor(minutes / 60), "hour"));
        if (minutes % 60) parts.push(amount(minutes % 60, "minute"));
        return listIn(language, parts, "beside");
      },
      /** What this device's time zone is called. */
      zone: () => zone.formatToParts().find(({ type }) => type === "timeZoneName")?.value ?? "",
      /** What a language is called. */
      tongue: (tag: string) => {
        try {
          return names.of(tag) ?? tag;
        } catch {
          return tag;
        }
      },
      runBy: ({ says, by }: ListingView) =>
        t(says.narrated ? "directory.narrates" : "directory.hosts", { name: by }),
      /** What people have thanked someone for. */
      thanked: (kudos: readonly KudosCount[]) =>
        listIn(
          language,
          kudos.map(({ kind, count }) =>
            t("thank.others", { kind: t(`thank.kind.${kind}`), count }),
          ),
          "beside",
        ),
      /** Where it's played: the space, and the group if everyone may know of it. */
      place: ({ space, group }: ListingView) =>
        group === null ? space : t("directory.groupIn", { group, space }),
      /** Where people play: online, or roughly where they meet. */
      played: ({ says }: ListingView) =>
        says.area === undefined
          ? t("directory.online")
          : t("directory.inPerson", { area: says.area }),
      whom,
      audience: ({ audience }: ListingView) => whom(audience),
      /** Why a listing is where it is. */
      why: (reasons: readonly ("asked" | Reason)[]) =>
        reasons.length > 0
          ? t("directory.why.line", {
              reasons: listIn(
                language,
                reasons.map((reason) => t(`directory.why.${reason}`)),
                "and",
              ),
            })
          : t("directory.why.nothing"),
      game: ({ says }: ListingView) => gameTitle(says.game, language),
    };
  }, [t, language, safety.minimum_age]);
}
