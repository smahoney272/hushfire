import type { TFunction } from "i18next";
import type { Only, Pattern, Rule, Then, When } from "../generated/maker";

/** What can set a rule off, with whoever dies said at once. */
export const whens = ["dies-me", "dies-neighbour", "dies-other", "night", "left"] as const;
export type WhenKind = (typeof whens)[number];
export const hows = ["any", "voted-out", "killed"] as const;
export const onlys = ["side", "at-most", "at-least"] as const;
/**
 * Everything a rule can do. The server's `Then` is the list of them, so one added there doesn't compile here until
 * the form has it.
 */
const starts: Record<Then["is"], (team: string) => Then> = {
  "learn-role": () => ({ is: "learn-role" }),
  vision: () => ({ is: "vision" }),
  count: (team) => ({ is: "count", team }),
  "kill-neighbours": () => ({ is: "kill-neighbours" }),
  guard: () => ({ is: "guard" }),
  join: (team) => ({ is: "join", team }),
  win: () => ({ is: "win" }),
  lose: () => ({ is: "lose" }),
};
const thens = Object.keys(starts) as Then["is"][];
/** The numbers of living players a rule can ask about. */
export const numbers = Array.from({ length: 19 }, (_, at) => at + 2);

export const newRule = (): Pattern => ({
  is: "rule",
  when: { is: "dies", who: "me", how: "voted-out" },
  only: [],
  then: { is: "win" },
  once: false,
});

export const whenKind = (when: When): WhenKind =>
  when.is === "dies" ? `dies-${when.who}` : when.is;

/** What goes with what, as the server's `Rule::is_sound` has it. */
const someoneElseDies = (when: When) => when.is === "dies" && when.who !== "me";
export const onlysFor = (when: When) =>
  onlys.filter((only) => only !== "side" || someoneElseDies(when));
export const thensFor = (when: When) =>
  thens.filter((then) => {
    if (then === "learn-role") return someoneElseDies(when);
    if (then === "guard") return when.is === "night";
    if (then === "vision" || then === "count" || then === "join")
      return !(when.is === "dies" && when.who === "me");
    return true;
  });

export const thenOf = (is: Then["is"], team: string): Then => starts[is](team);
export const onlyOf = (is: Only["is"], team: string): Only =>
  is === "side" ? { is, team } : { is, living: 5 };

/** The rule set off by something else, without what no longer goes with that. */
export function withWhen(rule: Rule, kind: WhenKind): Rule {
  const how = rule.when.is === "dies" ? rule.when.how : "any";
  const when: When =
    kind === "night"
      ? { is: "night" }
      : kind === "left"
        ? { is: "left", living: 5 }
        : { is: "dies", who: who(kind), how };
  const only = rule.only.filter(({ is }) => onlysFor(when).includes(is));
  const then: Then = thensFor(when).includes(rule.then.is) ? rule.then : { is: "win" };
  return { ...rule, when, only, then };
}

const who = (kind: "dies-me" | "dies-neighbour" | "dies-other") =>
  kind === "dies-me" ? "me" : kind === "dies-neighbour" ? "neighbour" : "other";

/** The rule for a game with other teams. */
export function withTeams(rule: Rule, fits: (team: string) => string): Rule {
  const only = rule.only.map((one) => ("team" in one ? { ...one, team: fits(one.team) } : one));
  const then = "team" in rule.then ? { ...rule.then, team: fits(rule.then.team) } : rule.then;
  return { ...rule, only, then };
}

/** A rule in a sentence, for its card. */
export function sayRule(t: TFunction, rule: Rule, teamName: (team: string) => string): string {
  const { when, only, then, once } = rule;
  const start =
    when.is === "dies"
      ? t(`maker.rule.when.dies-${when.who}_${when.how}`)
      : when.is === "left"
        ? t("maker.rule.when.left", { number: String(when.living) })
        : t("maker.rule.when.night");
  const conditions = only.map((one) =>
    one.is === "side"
      ? t("maker.rule.only.side", { team: teamName(one.team) })
      : t(`maker.rule.only.${one.is}`, { number: String(one.living) }),
  );
  const end =
    "team" in then
      ? t(`maker.rule.then.${then.is}`, { team: teamName(then.team) })
      : t(`maker.rule.then.${then.is}`);
  const [one = "", two = ""] = conditions;
  const said = t(
    `maker.rule.says_${conditions.length === 2 ? "two" : conditions.length === 1 ? "one" : "none"}`,
    {
      when: start,
      one,
      two,
      then: end,
    },
  );
  return once && when.is !== "left" ? t("maker.rule.sayOnce", { said }) : said;
}
