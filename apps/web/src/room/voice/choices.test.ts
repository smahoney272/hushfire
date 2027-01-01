import { beforeEach, describe, expect, it } from "vitest";
import { loadChoices, loadLevels, usual, volumeOf } from "./choices";

describe("what's kept about voice", () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
  });

  it.each([
    "not json",
    "3",
    "null",
    '{"hold":"yes","behind":9,"key":{"code":4},"seats":1,"blur":"no","silent":1}',
  ])("survives damage: %s", (text) => {
    localStorage.setItem("hushfire.voice.v1", text);
    expect(loadChoices()).toEqual(usual);
  });

  it("keeps each room's own levels, and nothing out of range", () => {
    sessionStorage.setItem(
      "hushfire.voice.a.v1",
      '{"volumes":{"1":0.5,"2":40,"3":"loud"},"muted":[4,"5"]}',
    );
    expect(loadLevels("a")).toEqual({ volumes: { 1: 0.5 }, muted: [4], hidden: [] });
    expect(loadLevels("b")).toEqual({ volumes: {}, muted: [], hidden: [] });
  });

  it("makes someone muted silent however loud they were", () => {
    const levels = { volumes: { 1: 2 }, muted: [1], hidden: [2] };
    expect([1, 2].map((id) => volumeOf(levels, id))).toEqual([0, 1]);
  });
});
