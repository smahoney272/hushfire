import { askServer } from "../shared/ask";
import type {
  FinishingSetup,
  SetupChoices,
  SetupProgress,
  SetupRefusal,
  SetupRefused,
} from "./generated/protocol";

/** What the server answered: what was asked for, or why not. */
export type Answer<T> = { ok: true; value: T } | { ok: false; reason: SetupRefused };

async function ask<T>(path: string, body?: unknown): Promise<Answer<T>> {
  const answer = await askServer<T, Partial<SetupRefusal>>(path, body);
  return answer.ok ? answer : { ok: false, reason: answer.refusal?.reason ?? "unavailable" };
}

/** Whether the instance is open, and how far this browser has got in opening it. */
export const fetchProgress = () => ask<SetupProgress>("/api/setup");
/** Gives the code from the server's log. */
export const giveCode = (code: string) => ask<null>("/api/setup/code", { code });
/** Makes the signed-in account an operator. */
export const becomeOperator = () => ask<null>("/api/setup/operator", {});
/** The safety settings to choose between. */
export const fetchChoices = () => ask<SetupChoices>("/api/setup/choices");
/** Opens the instance. */
export const finishSetup = (chosen: FinishingSetup) => ask<null>("/api/setup/finish", chosen);
