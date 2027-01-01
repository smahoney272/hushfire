import { expect, test } from "vitest";
import { difference } from "./difference";

test("two texts that are the same have no difference", () => {
  expect(difference("the same", "the same")).toBeNull();
});

test("the first difference is shown with what's around it", () => {
  expect(difference("seat 1 is alive", "seat 1 is dead", 3)).toEqual({ a: "is ali", b: "is dea" });
  expect(difference("short", "shorter", 2)).toEqual({ a: "rt", b: "rter" });
});
