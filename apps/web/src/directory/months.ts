/** Months on this device's calendar, written as in an address: `2027-01`. */

const MONTH = /^(20\d\d)-(0[1-9]|1[0-2])$/;

export const isMonth = (month: unknown): month is string =>
  typeof month === "string" && MONTH.test(month);

const written = (date: Date) =>
  `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}`;

/** The month a time is in. */
export const monthOf = (at: Date): string => written(at);

/** The day a month starts, or the one so many months later does. */
export function startOf(month: string, later = 0): Date {
  const [, year, number] = MONTH.exec(month) ?? [];
  return new Date(Number(year), Number(number) - 1 + later);
}

/** The month so many after this one, or before it. */
export const monthsLater = (month: string, later: number): string => written(startOf(month, later));

/** What a language's calendar starts its weeks with: 0 for Sunday. Monday, where the browser can't say. */
export function firstDay(language: string): number {
  const locale = new Intl.Locale(language);
  // Firefox has no week info.
  return "getWeekInfo" in locale ? locale.getWeekInfo().firstDay % 7 : 1;
}

/** The weeks of a month, each of seven days. Those in other months are `null`. */
export function weeksOf(month: string, first: number): (Date | null)[][] {
  const start = startOf(month);
  const days = startOf(month, 1);
  days.setDate(0);
  const before = (start.getDay() - first + 7) % 7;
  const weeks = Math.ceil((before + days.getDate()) / 7);
  return Array.from({ length: weeks }, (_, week) =>
    Array.from({ length: 7 }, (_, day) => {
      const date = week * 7 + day - before + 1;
      return date < 1 || date > days.getDate()
        ? null
        : new Date(start.getFullYear(), start.getMonth(), date);
    }),
  );
}
