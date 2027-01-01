import type { Answer, Refused } from "./api";

/** What went wrong, as the person is told it. */
export interface Problem {
  reason: Refused;
  triesLeft: number | null;
}

/** The problem in an answer that says no. */
export const problemOf = (answer: Answer<unknown> & { ok: false }): Problem => ({
  reason: answer.reason,
  triesLeft: answer.triesLeft,
});
