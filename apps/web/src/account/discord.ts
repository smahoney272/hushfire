import type { Answer } from "./api";
import type { Problem } from "./problem";

/** Sends the browser to Discord, or says why it can't go. */
export async function goToDiscord(
  start: () => Promise<Answer<{ url: string }>>,
): Promise<Problem | null> {
  const answer = await start();
  if (!answer.ok) return { reason: answer.reason, triesLeft: null };
  window.location.assign(answer.value.url);
  return null;
}
