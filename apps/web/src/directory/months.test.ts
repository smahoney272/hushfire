import { describe, expect, it } from "vitest";
import { firstDay, isMonth, monthsLater, weeksOf } from "./months";

describe("a month", () => {
  it("is laid out in weeks from the day a language starts them", () => {
    const days = (month: string, first: number) =>
      weeksOf(month, first).map((week) => week.map((day) => day?.getDate() ?? 0));
    // January 2027 starts on a Friday.
    const fromMonday = days("2027-01", 1);
    expect(fromMonday).toHaveLength(5);
    expect(fromMonday[0]).toEqual([0, 0, 0, 0, 1, 2, 3]);
    expect(fromMonday[4]).toEqual([25, 26, 27, 28, 29, 30, 31]);
    const fromSunday = days("2027-01", 0);
    expect(fromSunday).toHaveLength(6);
    expect(fromSunday[5]).toEqual([31, 0, 0, 0, 0, 0, 0]);
    // February 2027 starts on a Monday, and has exactly four weeks.
    expect(days("2027-02", 1)).toHaveLength(4);
    expect(days("2028-02", 1).flat().filter(Boolean)).toHaveLength(29);
  });

  it("goes over the end of a year", () => {
    expect(monthsLater("2026-12", 1)).toBe("2027-01");
    expect(monthsLater("2027-01", -1)).toBe("2026-12");
  });

  it("is only what an address writes as one", () => {
    for (const no of ["2027-13", "2027-00", "2027-1", "1999-01", "", 7, undefined]) {
      expect(isMonth(no)).toBe(false);
    }
    expect(isMonth("2027-10")).toBe(true);
  });

  it("starts on some day of the week", () => {
    expect([0, 1, 6]).toContain(firstDay("en"));
  });
});
