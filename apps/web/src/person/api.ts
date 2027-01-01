import { askServer } from "../shared/ask";
import type { Answer } from "../spaces/api";
import type { OwnShown, PersonView, Shows, SpaceRefusal } from "../spaces/generated/protocol";

async function ask<T>(path: string, body?: unknown): Promise<Answer<T>> {
  const answer = await askServer<T, Partial<SpaceRefusal>>(path, body);
  if (answer.ok) return answer;
  return { ok: false, reason: answer.refusal?.reason ?? "unavailable" };
}

/** Where two people know each other: a page has no other address. */
export type Knows = { friend: string } | { mate: string } | { space: string; member: string };

const part = encodeURIComponent;

function pathOf(knows: Knows): string {
  if ("friend" in knows) return `/api/friends/${part(knows.friend)}/profile`;
  if ("mate" in knows) return `/api/friends/played/${part(knows.mate)}/profile`;
  return `/api/spaces/${part(knows.space)}/members/${part(knows.member)}/profile`;
}

/** Someone's page, as this account may see it. */
export const fetchPerson = (knows: Knows) => ask<PersonView>(pathOf(knows));

const shown = "/api/account/shown";

/** What this account lets others see, and its page as a friend sees it. */
export const fetchShown = () => ask<OwnShown>(shown);
/** Changes that. */
export const chooseShown = (shows: Shows) => ask<null>(shown, shows);
