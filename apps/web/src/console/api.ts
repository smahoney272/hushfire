import { askServer } from "../shared/ask";
import type {
  Announcing,
  Appointing,
  ChangingCountry,
  ChangingSafety,
  ChangingWords,
  ConsoleCountries,
  ConsoleRefusal,
  ConsoleSafeguarding,
  ConsoleSafety,
  Dashboard,
  FillingIn,
  GameOffer,
  GivingOwner,
  LogPage,
  MonthCount,
  Notices,
  OwnerlessSpace,
  PlaceLog,
  PlanningRestart,
  PublisherRow,
  TeamRow,
  Trusting,
  UpdateCheck,
  Vetting,
} from "./generated/protocol";

/** What the server answered: what was asked for, or why not. */
export type Answer<T> = { ok: true; value: T } | { ok: false; refusal: ConsoleRefusal };

async function ask<T>(path: string, body?: unknown): Promise<Answer<T>> {
  const answer = await askServer<T, Partial<ConsoleRefusal>>(path, body);
  if (answer.ok) return answer;
  const { reason = "unavailable", loosens = [] } = answer.refusal ?? {};
  return { ok: false, refusal: { reason, loosens } };
}

/** How the instance is doing. */
export const fetchDashboard = () => ask<Dashboard>("/api/console");
/** Whether there's a newer release. */
export const fetchUpdate = () => ask<UpdateCheck>("/api/console/update");
/** Everyone in the instance's team. */
export const fetchTeam = () => ask<TeamRow[]>("/api/console/team");
/** Makes someone a moderator or an auditor, or takes them out. */
export const changeTeam = (change: Appointing) => ask<null>("/api/console/team", change);
const page = (before?: number) => (before === undefined ? "" : `?before=${before}`);
/** The audit log's latest entries, or those before one. */
export const fetchLog = (before?: number) => ask<LogPage>(`/api/console/log${page(before)}`);
/** The same from the log of the space or the group at a path on the server. */
export const fetchPlaceLog = (at: string, before?: number) =>
  ask<PlaceLog>(`${at}/log${page(before)}`);
/** The spaces with no owner, and who could be one. */
export const fetchOwnerless = () => ask<OwnerlessSpace[]>("/api/console/spaces");
/** Makes a member the owner of one. */
export const giveOwner = (space: string, giving: GivingOwner) =>
  ask<null>(`/api/console/spaces/${encodeURIComponent(space)}/owner`, giving);
/** Every game the instance has, and whether it's offered. */
export const fetchGames = () => ask<GameOffer[]>("/api/console/games");
/** Offers games or stops. */
export const changeGames = (changes: GameOffer[]) => ask<null>("/api/console/games", changes);
/** What everyone is told now. */
export const fetchNotices = () => ask<Notices>("/api/console/notices");
/** Announces something to everyone, or removes what's there. */
export const announce = (what: Announcing) => ask<null>("/api/console/announcement", what);
/** Warns everyone of a restart, or calls it off. */
export const planRestart = (when: PlanningRestart) => ask<null>("/api/console/restart", when);
/** The safety settings, to change them. */
export const fetchConsoleSafety = () => ask<ConsoleSafety>("/api/console/safety");
/** What teens-only spaces need, and who's been vetted. */
export const fetchSafeguarding = () => ask<ConsoleSafeguarding>("/api/console/safeguarding");
/** Fills in the checklist. */
export const saveChecklist = (list: FillingIn) => ask<null>("/api/console/safeguarding", list);
/** Records when someone was vetted, or that they no longer are. */
export const recordVetting = (vetting: Vetting) => ask<null>("/api/console/vetted", vetting);
/** Changes them, on every server at once. */
export const changeSafety = (change: ChangingSafety) => ask<null>("/api/console/safety", change);

/** What's stricter for the people from some countries. */
export const fetchCountries = () => ask<ConsoleCountries>("/api/console/countries");
/** Changes it for one country. */
export const changeCountry = (change: ChangingCountry) =>
  ask<null>("/api/console/countries", change);

/** Changes the words moderators can start a statement of reasons from. */
export const changeWords = (change: ChangingWords) => ask<null>("/api/console/words", change);
/** What was reported and decided in each month that has ended. */
export const fetchCounts = () => ask<MonthCount[]>("/api/console/transparency");

/** Everyone an operator trusts to publish packs without waiting. */
export const fetchPublishers = () => ask<PublisherRow[]>("/api/console/publishers");
/** Trusts someone, or stops. */
export const trustPublisher = (change: Trusting) => ask<null>("/api/console/publishers", change);
