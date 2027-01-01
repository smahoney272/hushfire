import { sendMessageReport, sendTeamMessageReport } from "../report/api";
import type { Category } from "../report/generated/protocol";
import type { Reporting } from "../report/ReportForm";
import { askServer } from "../shared/ask";
import type {
  Conversation,
  ConversationView,
  MessageRefusal,
  MessageRefused,
  Reading,
  Sending,
  TeamThread,
  TeamThreadView,
} from "../spaces/generated/protocol";

/** What the server answered: what was asked for, or why not. */
export type Answer<T> = { ok: true; value: T } | { ok: false; reason: MessageRefused };

async function askAt<T>(path: string, body?: unknown): Promise<Answer<T>> {
  const answer = await askServer<T, Partial<MessageRefusal>>(path, body);
  if (answer.ok) return answer;
  return { ok: false, reason: answer.refusal?.reason ?? "unavailable" };
}
const ask = <T>(path: string, body?: unknown) => askAt<T>(`/api/messages${path}`, body);
const at = (conversation: string) => `/${encodeURIComponent(conversation)}`;

/** Someone's conversations, the last written in first. */
export const fetchConversations = () => ask<Conversation[]>("");
/** One of them, with its last messages or those before one. */
export const fetchConversation = (id: string, before?: string) =>
  ask<ConversationView>(`${at(id)}${before ? `?before=${encodeURIComponent(before)}` : ""}`);
/** Sends a message. */
export const sendMessage = (id: string, sending: Sending) => ask<null>(`${at(id)}/send`, sending);
/** Says how far they've read. The other isn't told. */
export const sayRead = (id: string, reading: Reading) => ask<null>(`${at(id)}/read`, reading);
/** Lets a stranger go on writing, deletes what's there for this account only, or blocks the other. */
export const doTo = (id: string, act: "answer" | "clear" | "block") =>
  ask<null>(`${at(id)}/${act}`, {});
/** Takes back a message of their own. */
export const takeBack = (id: string, message: string) =>
  ask<null>(`${at(id)}/of/${encodeURIComponent(message)}/take-back`, {});
/** Reports a message to the instance's team. */
export const report = (
  id: string,
  message: string,
  category: Category,
  words: string,
): Promise<Reporting> => sendMessageReport(id, message, { category, words });

const teamAt = (thread: string) => `/api/team-messages/${encodeURIComponent(thread)}`;

/** Whom a space's moderators have written to, the last written in first. */
export const fetchTeamThreads = (space: string) =>
  askAt<TeamThread[]>(`/api/spaces/${encodeURIComponent(space)}/team-messages`);
/** What a space's moderators and a member wrote, with the last messages or those before one. */
export const fetchTeamThread = (id: string, before?: string) =>
  askAt<TeamThreadView>(`${teamAt(id)}${before ? `?before=${encodeURIComponent(before)}` : ""}`);
/** Writes as the moderators, or answers them. */
export const sendTeamMessage = (id: string, sending: Sending) =>
  askAt<null>(`${teamAt(id)}/send`, sending);
/** Says how far they've read. The other side isn't told. */
export const sayTeamRead = (id: string, reading: Reading) =>
  askAt<null>(`${teamAt(id)}/read`, reading);
/** Takes back a message of their own. */
export const takeTeamMessageBack = (id: string, message: string) =>
  askAt<null>(`${teamAt(id)}/of/${encodeURIComponent(message)}/take-back`, {});
/** Reports what a moderator wrote to the instance's team. */
export const reportTeamMessage = (
  id: string,
  message: string,
  category: Category,
  words: string,
): Promise<Reporting> => sendTeamMessageReport(id, message, { category, words });
