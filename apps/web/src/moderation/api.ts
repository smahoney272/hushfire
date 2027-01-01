import type {
  Agreeing,
  Acting,
  AllowingName,
  Appealing,
  Banning,
  Block,
  CaseView,
  Deciding,
  Desk,
  FullRecord,
  KnownNames,
  Holding,
  ModerationRefusal,
  ModerationRefused,
  PlaceDesk,
  Referring,
  ReportProgress,
  Statement,
  StatementWords,
} from "./generated/protocol";

/** What the server answered: what was asked for, or why not. */
export type Answer<T> = { ok: true; value: T } | { ok: false; reason: ModerationRefused };

/** Asks the server something about moderation, as whoever is signed in. */
async function ask<T>(
  path: string,
  body?: unknown,
  method = body === undefined ? "GET" : "POST",
): Promise<Answer<T>> {
  try {
    const response = await fetch(path, {
      method,
      credentials: "same-origin",
      headers: body === undefined ? {} : { "content-type": "application/json" },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
    const text = await response.text();
    const parsed: unknown = text ? JSON.parse(text) : null;
    if (response.ok) return { ok: true, value: parsed as T };
    const reason = (parsed as Partial<ModerationRefusal> | null)?.reason;
    // A link that was cut short isn't an id at all, which the server says without a reason.
    const missing = response.status === 404 || response.status === 400;
    return { ok: false, reason: reason ?? (missing ? "not-found" : "unavailable") };
  } catch {
    // No connection, or something other than the server answered.
    return { ok: false, reason: "unavailable" };
  }
}

const part = encodeURIComponent;

/** Whom the signed-in account has blocked, and undoing one of them. */
export const fetchBlocks = () => ask<Block[]>("/api/account/blocks");
export const undoBlock = (id: string) =>
  ask<null>(`/api/account/blocks/${part(id)}`, undefined, "DELETE");

/** What's waiting for the team. */
export const fetchDesk = () => ask<Desk>("/api/moderation");

/** What's waiting in a space or a group, for whoever moderates it. */
export const fetchPlaceDesk = ({ id, group }: { id: string; group: boolean }) =>
  ask<PlaceDesk>(`/api/${group ? "groups" : "spaces"}/${part(id)}/moderation`);

/** A case and its evidence. The server logs that it was read. */
export const fetchCase = (id: string) => ask<CaseView>(`/api/moderation/cases/${part(id)}`);

/** What can be done with a case. */
export const claimCase = (id: string) =>
  ask<CaseView>(`/api/moderation/cases/${part(id)}/claim`, {});
export const releaseCase = (id: string) =>
  ask<CaseView>(`/api/moderation/cases/${part(id)}/release`, {});
/** Bans a member from the space or the group at a path on the server. */
export const banFrom = (at: string, banning: Banning) => ask<null>(`${at}/bans`, banning);
/** Passes a case up from a space or a group. Whoever did may not be able to see it any more. */
export const passUp = (id: string, reason: string) =>
  ask<null>(`/api/moderation/cases/${part(id)}/up`, { reason });
export const act = (id: string, acting: Acting) =>
  ask<CaseView>(`/api/moderation/cases/${part(id)}/actions`, acting);
export const closeCase = (id: string, reason: string) =>
  ask<CaseView>(`/api/moderation/cases/${part(id)}/close`, { reason });
/** Lets everyone here use what the name check found, or no longer does. */
export const allowName = (id: string, allowing: AllowingName) =>
  ask<CaseView>(`/api/moderation/cases/${part(id)}/name`, allowing);
export const holdCase = (id: string, holding: Holding) =>
  ask<CaseView>(`/api/moderation/cases/${part(id)}/hold`, holding);

/** Everything in a case, to save as a file and hand over. The server logs it, and why. */
export const downloadEvidence = (id: string, reason: string) =>
  ask<Record<string, unknown>>(`/api/moderation/cases/${part(id)}/evidence`, { reason });
/** Records whom a case was reported to outside, which holds it too. */
export const referCase = (id: string, referring: Referring) =>
  ask<CaseView>(`/api/moderation/cases/${part(id)}/referrals`, referring);

/** The whole game a case came from. The server logs that it was read, and why. */
export const openRecord = (id: string, reason: string) =>
  ask<FullRecord>(`/api/moderation/cases/${part(id)}/record`, { reason });

/** Opens the names whoever a case is about goes by, and those they did. Why goes in the audit log. */
export const openNames = (id: string, reason: string) =>
  ask<KnownNames>(`/api/moderation/cases/${part(id)}/names`, { reason });

/** Ends an action early. */
export const liftAction = (action: string, reason: string) =>
  ask<null>(`/api/moderation/actions/${part(action)}/lift`, { reason });

/** Decides an appeal. */
export const decideAppeal = (action: string, deciding: Deciding) =>
  ask<null>(`/api/moderation/appeals/${part(action)}`, deciding);

/** The words an operator chose to start statements of reasons from, in a language. */
export const fetchWords = (language: string) =>
  ask<StatementWords[]>(`/api/moderation/words?language=${part(language)}`);

/** Agrees that someone is as old as they say, or doesn't. */
export const answerAge = (account: string, answer: Agreeing) =>
  ask<null>(`/api/moderation/ages/${part(account)}`, answer);

/** What was done and why, for whoever has the action's link. */
export const fetchStatement = (action: string) => ask<Statement>(`/api/actions/${part(action)}`);

/** Appeals against an action. */
export const sendAppeal = (action: string, appeal: Appealing) =>
  ask<Statement>(`/api/actions/${part(action)}/appeal`, appeal);

/** How a report stands, for whoever has its link. */
export const fetchProgress = (report: string) =>
  ask<ReportProgress>(`/api/reports/${part(report)}`);

/** What was done to the signed-in account, the latest first. */
export const fetchMyActions = () => ask<Statement[]>("/api/account/actions");

/** Says the account's owner has seen what was done. */
export const seeAction = (action: string) =>
  ask<null>(`/api/account/actions/${part(action)}/seen`, {});

/** The reports the signed-in account made, the latest first. */
export const fetchMyReports = () => ask<ReportProgress[]>("/api/account/reports");
