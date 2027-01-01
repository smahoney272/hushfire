import type { TFunction } from "i18next";
import type { MonthCount } from "./generated/protocol";

/** What a count is of: which table it's in, its row, and which column. */
export interface Row {
  part: "reports" | "actions" | "appeals" | "referrals";
  name: string;
  /** What it's split by, such as whether something was done. */
  split: string;
  amount: number;
}

/** A count in words, or nothing for the time cases took, which can't be added up. */
export function rowOf(t: TFunction, count: MonthCount): Row | undefined {
  const { amount } = count;
  const did = (acted: boolean) => t(acted ? "console.counts.acted" : "console.counts.left");
  switch (count.counted) {
    case "report":
      return {
        part: "reports",
        name: t(`report.category.${count.category}`),
        split: did(count.acted),
        amount,
      };
    case "flag":
      return {
        part: "reports",
        name: t("console.counts.flag"),
        split: did(count.acted),
        amount,
      };
    case "action": {
      const { kind, rule, automatic } = count;
      return {
        part: "actions",
        name: `${t(`moderation.measure.${kind}`)}: ${t(`report.category.${rule}`)}`,
        split: t(automatic ? "console.counts.automatic" : "console.counts.person"),
        amount,
      };
    }
    case "appeal":
      return {
        part: "appeals",
        name: t(count.second ? "console.counts.second" : "console.counts.first"),
        split: t(count.overturned ? "console.counts.overturned" : "console.counts.upheld"),
        amount,
      };
    case "referral":
      return {
        part: "referrals",
        name: t(`moderation.handOver.to.${count.authority}`),
        split: t("console.counts.sent"),
        amount,
      };
    case "hours":
      return undefined;
  }
}

/** Adds up the rows of several months that count the same thing, the most first. */
export function added(rows: readonly Row[]): Row[] {
  const sums = new Map<string, Row>();
  for (const row of rows) {
    const key = JSON.stringify([row.part, row.name, row.split]);
    sums.set(key, { ...row, amount: row.amount + (sums.get(key)?.amount ?? 0) });
  }
  return [...sums.values()].sort((a, b) => b.amount - a.amount);
}

/** Every count as a file a spreadsheet opens, a row each. */
export function asCsv(t: TFunction, counts: readonly MonthCount[]): string {
  const lines = counts.map((count) => {
    const row = rowOf(t, count);
    return row
      ? [count.month, t(`console.counts.${row.part}`), row.name, row.split, row.amount]
      : [count.month, t("console.counts.hours"), "", "", count.amount];
  });
  const columns = ["month", "counted", "what", "how", "amount"] as const;
  const head = columns.map((column) => t(`console.counts.column.${column}`));
  const cell = (value: string | number) => `"${String(value).replaceAll('"', '""')}"`;
  return [head, ...lines].map((line) => line.map(cell).join(",")).join("\r\n");
}
