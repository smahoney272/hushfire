import type { TemplateRan } from "../directory/generated/protocol";
import type { Moment } from "@hushfire/engine";
import { askServer } from "../shared/ask";
import type { Answer } from "../spaces/api";
import type {
  Chapter,
  GameThere,
  KeepsGames,
  RecapView,
  SharedRecap,
  SharingGame,
  SpaceStats,
  SpaceRefusal,
  YourGames,
} from "../spaces/generated/protocol";

async function ask<T>(path: string, body?: unknown): Promise<Answer<T>> {
  const answer = await askServer<T, Partial<SpaceRefusal>>(path, body);
  if (answer.ok) return answer;
  return { ok: false, reason: answer.refusal?.reason ?? "unavailable" };
}

const games = "/api/account/games";

/** The games this account has played or run. */
export const fetchGames = () => ask<YourGames>(games);
/** Says whether they're kept. Turning it off takes the account out of every one so far. */
export const keepGames = (keeps: boolean) => ask<null>(games, { keeps } satisfies KeepsGames);
/** Takes the account out of one. */
export const leaveGame = (id: string) => ask<null>(`${games}/${encodeURIComponent(id)}/leave`, {});
/** One of them, a moment at a time. */
export const fetchReplay = (id: string) =>
  ask<Moment[]>(`${games}/${encodeURIComponent(id)}/replay`);

/** When its phases began, for a video of it. */
export const fetchChapters = (id: string) =>
  ask<Chapter[]>(`${games}/${encodeURIComponent(id)}/chapters`);

/** How one of them went. */
export const fetchRecap = (id: string) =>
  ask<RecapView>(`${games}/${encodeURIComponent(id)}/recap`);

const there = (space: string) => `/api/spaces/${encodeURIComponent(space)}/games`;

/** The games in a space that its members can look back on. */
export const fetchGamesThere = (space: string) => ask<GameThere[]>(there(space));
/** How one of those went. */
export const fetchRecapThere = (space: string, id: string) =>
  ask<RecapView>(`${there(space)}/${encodeURIComponent(id)}/recap`);
/** The same, a moment at a time. */
export const fetchReplayThere = (space: string, id: string) =>
  ask<Moment[]>(`${there(space)}/${encodeURIComponent(id)}/replay`);
/** What a space's games add up to. */
export const fetchSpaceStats = (space: string) =>
  ask<SpaceStats>(`/api/spaces/${encodeURIComponent(space)}/stats`);

/** How the games someone listed from each template went. */
export const fetchTemplatesRan = () => ask<TemplateRan[]>("/api/account/templates");

/** Writes someone's note about a game they ran, or takes it out if it's empty. */
export const writeNote = (game: string, words: string) =>
  ask<null>(`${games}/${encodeURIComponent(game)}/note`, { words });

/** Makes the link of a game someone was in, or turns it off. */
export const shareGame = (game: string, shared: boolean) =>
  ask<null>(`${games}/${encodeURIComponent(game)}/share`, { shared } satisfies SharingGame);

const shared = (link: string) => `/api/recaps/${encodeURIComponent(link)}`;

/** How a game went, for anyone with its link. It names nobody, so every player is a seat number. */
export async function fetchShared(link: string): Promise<Answer<RecapView>> {
  const found = await ask<SharedRecap>(shared(link));
  if (!found.ok) return found;
  const nobody = { names: [], you: null, ran: false, sharing: null, notes: [] };
  return { ok: true, value: { ...found.value, ...nobody } };
}
/** The same, a moment at a time. */
export const fetchSharedReplay = (link: string) => ask<Moment[]>(`${shared(link)}/replay`);
