import { askServer } from "../shared/ask";
import type { Answer } from "../spaces/api";
import type { FriendsView, Reach, SpaceRefusal } from "../spaces/generated/protocol";

async function ask<T>(path: string, body?: unknown): Promise<Answer<T>> {
  const answer = await askServer<T, Partial<SpaceRefusal>>(path, body);
  if (answer.ok) return answer;
  return { ok: false, reason: answer.refusal?.reason ?? "unavailable" };
}

/** This account's friends, those who asked, those it asked, and whom it played with lately. */
export const fetchFriends = () => ask<FriendsView>("/api/friends");
/** Who can reach this account, and who sees what it does. */
export const fetchReach = () => ask<Reach>("/api/account/reach");
/** Changes that. */
export const chooseReach = (reach: Reach) => ask<null>("/api/account/reach", reach);
/** Says yes to someone who asked, or ends whatever there is between them: friends, a question or an answer waited for. */
export const answerFriend = (id: string, act: "accept" | "remove") =>
  ask<null>(`/api/friends/${encodeURIComponent(id)}/${act}`, {});
