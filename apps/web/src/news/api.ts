import type { NewsByEmail, NewsChoices, NewsItem } from "../directory/generated/protocol";
import { askServer } from "../shared/ask";
import type { Answer } from "../spaces/api";
import type { SpaceRefusal } from "../spaces/generated/protocol";

/** What's happened that this account would want to know, the latest first, or nothing if that can't be fetched. */
export async function fetchNews(): Promise<NewsItem[] | undefined> {
  const answer = await askServer<unknown, unknown>("/api/news");
  // Something else on the network can answer in the server's place.
  return answer.ok && Array.isArray(answer.value) ? (answer.value as NewsItem[]) : undefined;
}

/** Says this account has seen these. */
export const sayNewsSeen = (ids: string[]) => askServer<null, unknown>("/api/news/seen", { ids });

async function ask<T>(path: string, body?: unknown): Promise<Answer<T>> {
  const answer = await askServer<T, Partial<SpaceRefusal>>(path, body);
  if (answer.ok) return answer;
  return { ok: false, reason: answer.refusal?.reason ?? "unavailable" };
}

/** Which news this account wants by email. */
export const fetchNewsChoices = () => ask<NewsByEmail>("/api/news/choices");
/** Changes that. */
export const chooseNews = (choices: NewsChoices) => ask<null>("/api/news/choices", choices);
/** Stops the emails that have this key in their links, whoever is signed in. */
export const stopNews = (key: string) => ask<null>(`/api/news/stop/${encodeURIComponent(key)}`, {});
