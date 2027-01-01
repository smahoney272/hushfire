import { expect, it } from "vitest";
import { HeardLately } from "./heard";

function listening() {
  let now = 1000;
  const heard = new HeardLately(() => now);
  return { heard, at: (seconds: number) => (now = seconds) };
}

it("remembers who talked and when, and never more than ten minutes back", () => {
  const { heard, at } = listening();
  heard.talking([2]);
  at(1005);
  heard.talking([2, 3]);
  at(1010);
  heard.talking([3]);
  at(1030);
  expect(heard.recent()).toEqual([
    { person: 2, from: 30, to: 20 },
    { person: 3, from: 25, to: 0 },
  ]);
  heard.talking([]);
  at(1620);
  expect(heard.recent()).toEqual([{ person: 3, from: 600, to: 590 }]);
  at(1700);
  expect(heard.recent()).toEqual([]);
});

it("takes a breath for part of what someone was saying", () => {
  const { heard, at } = listening();
  heard.talking([2]);
  at(1004);
  heard.talking([]);
  at(1005);
  heard.talking([2]);
  at(1008);
  heard.talking([]);
  at(1020);
  heard.talking([2]);
  at(1021);
  heard.talking([]);
  expect(heard.recent()).toEqual([
    { person: 2, from: 21, to: 13 },
    { person: 2, from: 1, to: 0 },
  ]);
});
