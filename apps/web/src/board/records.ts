import type { Detail, FactValue, Text } from "@hushfire/engine";

/**
 * The labels of the Narrator's record prompts: claims, the madness ledger, statement verdicts
 * and the secret word. The standard library's `records::PROMPTS` lists the same.
 */
export const recordPrompts: readonly string[] = [
  "claim-who",
  "claim-role",
  "mad-who",
  "mad-about",
  "madness-verdict",
  "statement-who",
  "statement-true",
  "secret-word",
  "secret-word-said",
];

/**
 * The labels of the Narrator's prompts for starting a secret choice. The standard library's
 * `choices::NARRATOR_PROMPTS` lists them, with the close button that stays with the others.
 */
export const choicePrompts: readonly string[] = ["choice-kind", "choice-who"];

/** The seat facts the records keep, and the name each one's value has in its message. */
const recordFacts: Partial<Record<string, string>> = {
  claimed: "claimed",
  "mad-about": "about",
  "madness-verdict": "",
  "statement-verdict": "",
};

/** What the Narrator has recorded about a seat, as messages to word, in a steady order. */
export function seatRecords(facts: FactValue[]): Text[] {
  return Object.entries(recordFacts).flatMap(([fact, as]) => {
    const value = facts.find((f) => f.fact === fact)?.value;
    if (value === undefined || value === "nothing" || as === undefined) return [];
    // A verdict is a record of its day and its answer: each is a detail of the message.
    const details: Record<string, Detail> =
      typeof value === "object" && "map" in value ? value.map : { [as]: value };
    return [{ key: `record-${fact}`, details }];
  });
}
