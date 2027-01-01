import { describe, expect, it } from "vitest";
import { chaptersFrom } from "./videoChapters";

const all = [
  { name: "Night 1", at: 1000 },
  { name: "Day 1", at: 1300 },
  { name: "Voting", at: 1305 },
  { name: "The reveal", at: 1965 },
];

describe("the chapters of a video", () => {
  it("start at nothing, and leave out any too short to have", () => {
    expect(chaptersFrom(940, all, "Before the game")).toEqual([
      "0:00 Before the game",
      "1:00 Night 1",
      "6:00 Voting",
      "17:05 The reveal",
    ]);
  });
  it("start with what was going on, if the game had begun", () => {
    expect(chaptersFrom(1200, all, "Before the game")[0]).toBe("0:00 Night 1");
    expect(chaptersFrom(9000, all, "Before the game")).toEqual(["0:00 The reveal"]);
  });
  it("count hours in all of them once there are any", () => {
    expect(chaptersFrom(1000 - 3600, all, "Before the game").slice(0, 2)).toEqual([
      "0:00:00 Before the game",
      "1:00:00 Night 1",
    ]);
  });
});
