import { describe, expect, it } from "vitest";
import { cutMentions, isMentioned, mentioning, whoIsHere } from "./mentions";

const names = ["Ana", "Ana Maria", "Ben", "Zoë"];
const cut = (words: string) =>
  cutMentions(words, names).map(({ text, mentions }) => (mentions ? `[${text}]` : text));

describe("who a message mentions", () => {
  it.each([
    ["nobody here", ["nobody here"]],
    ["@Ben did it", ["[@Ben]", " did it"]],
    ["I trust @ana, not @ZOË", ["I trust ", "[@ana]", ", not ", "[@ZOË]"]],
    ["@Ana Maria and @Ana", ["[@Ana Maria]", " and ", "[@Ana]"]],
    ["@Benjamin", ["@Benjamin"]],
    ["ask me@ben.example", ["ask me@ben.example"]],
    ["@@Ben", ["@", "[@Ben]"]],
    ["", []],
  ])("is cut out of %j", (words, pieces) => {
    expect(cut(words)).toEqual(pieces);
    expect(cut(words).join("").replace(/[[\]]/g, "")).toBe(words);
  });

  it("counts only a whole name as this person's", () => {
    const ana = { names, you: "Ana" };
    expect(isMentioned("@Ana?", ana)).toBe(true);
    expect(isMentioned("@Ana Maria?", ana)).toBe(false);
    expect(isMentioned("@Ana?", { names, you: undefined })).toBe(false);
  });
});

describe("the names offered while someone writes", () => {
  const offered = (draft: string, caret = draft.length) =>
    mentioning(draft, caret, { names, you: "Ben" });

  it("are everyone else's after an @, and then those that start the same", () => {
    expect(offered("I think @")).toEqual({ from: 8, names: ["Ana", "Ana Maria", "Zoë"] });
    expect(offered("@an")?.names).toEqual(["Ana", "Ana Maria"]);
    expect(offered("@Ana M")?.names).toEqual(["Ana Maria"]);
  });

  it("are none once a name is finished, or where there's no @ to finish", () => {
    for (const draft of ["", "Ana", "@Zoë", "@Zoë did", "@nobody", "me@", "@ben"]) {
      expect(offered(draft), draft).toBeUndefined();
    }
    expect(offered("@an", 0)).toBeUndefined();
  });

  it("go by where they're typing, and not the end", () => {
    expect(offered("@z did it", 2)).toEqual({ from: 0, names: ["Zoë"] });
  });
});

describe("who can be mentioned", () => {
  const nia = { id: 0, name: "Nia" };
  const ana = { id: 1, name: "Ana" };

  it("is everyone in the lobby", () => {
    const lobby = { you: 1, narrator: nia, players: [ana, { id: 2, name: "Ben" }] };
    const here = whoIsHere({ lobby }, [], undefined);
    expect(here).toEqual({ names: ["Nia", "Ana", "Ben"], you: "Ana" });
  });

  it("is everyone this person can see in a game, once each", () => {
    const seated = ["Ana", "Ben"];
    seated[3] = "Dee";
    expect(whoIsHere({}, seated, 1)).toEqual({ names: ["Ana", "Ben", "Dee"], you: "Ben" });
    const narrators = { you: 0, people: [nia] };
    const waiting = [{ id: 5, name: "Gus" }];
    expect(whoIsHere({ narrators, waiting }, ["Ana"], undefined)).toEqual({
      names: ["Nia", "Gus", "Ana"],
      you: "Nia",
    });
  });
});
