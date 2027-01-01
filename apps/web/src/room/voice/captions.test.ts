import { describe, expect, it } from "vitest";
import { captionsOf, hearCaption, type Captioned } from "./captions";

const people = [{ id: 1, name: "Ana", seat: 0 }];
const proof = { at: 1, mark: "m" };

describe("captions on this device", () => {
  it("puts more of a phrase in place of what there was", () => {
    let seen: Captioned[] = [];
    seen = hearCaption(seen, { person: 1, phrase: 1, words: "I" }, people, 0);
    seen = hearCaption(seen, { person: 1, phrase: 1, words: "I think", proof }, people, 1);
    seen = hearCaption(seen, { person: 1, phrase: 2, words: "So" }, people, 2);
    // Their device started again, and its numbers with it.
    seen = hearCaption(seen, { person: 1, phrase: 1, words: "Back" }, people, 3);
    expect(seen.map(({ words }) => words)).toEqual(["I think", "So", "Back"]);
    expect(seen[0]?.name).toBe("Ana");
  });

  it("forgets them after ten minutes", () => {
    const seen = hearCaption([], { person: 1, phrase: 1, words: "Old", proof }, people, 0);
    const now = hearCaption(seen, { person: 1, phrase: 2, words: "New" }, people, 600_001);
    expect(now.map(({ words }) => words)).toEqual(["New"]);
  });

  it("has only whole phrases of the person a report is about", () => {
    let seen = hearCaption([], { person: 1, phrase: 1, words: "Whole", proof }, people, 0);
    seen = hearCaption(seen, { person: 1, phrase: 2, words: "Part" }, people, 0);
    seen = hearCaption(seen, { person: 2, phrase: 1, words: "Ben's", proof }, people, 0);
    const words = (found: Captioned[]) => found.map((c) => c.words);
    expect(words(captionsOf(seen, { person: 1 }))).toEqual(["Whole"]);
    expect(words(captionsOf(seen, { seat: 0 }))).toEqual(["Whole"]);
    expect(captionsOf(undefined, { seat: 0 })).toEqual([]);
  });
});
