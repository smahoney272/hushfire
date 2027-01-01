import { askServer } from "../shared/ask";
import type {
  Addressing,
  Befriending,
  ChoosingChannel,
  ComingGame,
  ChoosingRoles,
  DiscordChannel,
  DiscordRole,
  DiscordRolesView,
  DiscordServer,
  Doing,
  DefiningRole,
  GivingCustomRole,
  GivingRole,
  GroupView,
  InviteView,
  Joining,
  Leagues,
  MemberNote,
  MakingGroup,
  MakingSpace,
  MessageRefusal,
  MessageRefused,
  MySpaces,
  NamingRole,
  OnDiscord,
  Opened,
  KeepsFor,
  Recaps,
  SpaceEntered,
  SpaceRefusal,
  SpaceRefused,
  SpaceView,
  WritingTo,
} from "./generated/protocol";

/** What the server answered: what was asked for, or why not. */
export type Answer<T> = { ok: true; value: T } | { ok: false; reason: SpaceRefused };

async function ask<T>(path: string, body?: unknown): Promise<Answer<T>> {
  const answer = await askServer<T, Partial<SpaceRefusal>>(path, body);
  if (answer.ok) return answer;
  return { ok: false, reason: answer.refusal?.reason ?? "unavailable" };
}

/** Where the server has a space. What a space and a group have in common is asked by this. */
export const spaceAt = (space: string) => `/api/spaces/${encodeURIComponent(space)}`;
/** Where it has a group. */
export const groupAt = (group: string) => `/api/groups/${encodeURIComponent(group)}`;
const link = (invite: string) => `/api/invites/${encodeURIComponent(invite)}`;

/** The spaces the signed-in account is in. */
export const fetchSpaces = () => ask<MySpaces>("/api/spaces");
/** Makes a space. */
export const makeSpace = (making: MakingSpace) => ask<SpaceEntered>("/api/spaces", making);
/** One of them, as this account sees it. */
export const fetchSpace = (at: string) => ask<SpaceView>(at);
/** The leagues a space runs, asked for where a space or one of its groups is. */
export const fetchLeagues = (at: string) => ask<Leagues>(`${at}/leagues`);
/** Starts one. */
export const makeLeague = (at: string, name: string) => ask<null>(`${at}/leagues`, { name });
const league = (at: string, id: string) => `${at}/leagues/${encodeURIComponent(id)}`;
/** Has this account's games count in one from now on. */
export const joinLeague = (at: string, id: string) => ask<null>(`${league(at, id)}/join`, {});
/** Takes this account out of one, with its results. */
export const leaveLeague = (at: string, id: string) => ask<null>(`${league(at, id)}/leave`, {});
/** Starts the season after this one. */
export const nextSeason = (at: string, id: string, after: number) =>
  ask<null>(`${league(at, id)}/season`, { after });
/** Deletes one, with its standings. */
export const removeLeague = (at: string, id: string) => ask<null>(`${league(at, id)}/remove`, {});
/** Changes what this account is called in a space. */
export const renameMe = (at: string, name: string) => ask<null>(`${at}/me`, { name });

/** Asks someone to be friends, or says yes if they asked first. */
export const askToBeFriends = (whom: Befriending) => ask<null>("/api/friends/ask", whom);

/** What a member of a space lets this account see of them. Nothing, if it can't be asked. */
export async function fetchDoing(space: string, member: string): Promise<Doing | undefined> {
  const path = `/api/spaces/${encodeURIComponent(space)}/members/${encodeURIComponent(member)}/doing`;
  const answer = await askServer<Doing, Partial<SpaceRefusal>>(path);
  return answer.ok ? answer.value : undefined;
}

/** Finds the conversation with someone, or opens one. They see nothing until something's written. */
export async function openConversation(
  to: Addressing,
): Promise<{ id: string } | { reason: MessageRefused }> {
  const answer = await askServer<Opened, Partial<MessageRefusal>>("/api/messages", to);
  return answer.ok ? answer.value : { reason: answer.refusal?.reason ?? "unavailable" };
}

/** What a space's moderators noted about a member. */
export const fetchNotes = (at: string, member: string) =>
  ask<MemberNote[]>(`${at}/members/${encodeURIComponent(member)}/notes`);
/** Notes something about them. */
export const addNote = (at: string, member: string, words: string) =>
  ask<null>(`${at}/members/${encodeURIComponent(member)}/notes`, { words });
/** Removes one of those. */
export const removeNote = (at: string, note: string) =>
  ask<null>(`${at}/notes/${encodeURIComponent(note)}/remove`, {});

/** Finds what a space's moderators and a member wrote to each other, or opens it. The member sees nothing until something's written. */
export async function openTeamThread(
  at: string,
  member: string,
): Promise<{ id: string } | { reason: MessageRefused }> {
  const to: WritingTo = { member };
  const answer = await askServer<Opened, Partial<MessageRefusal>>(`${at}/team-messages`, to);
  return answer.ok ? answer.value : { reason: answer.refusal?.reason ?? "unavailable" };
}

/** Makes a group in a space. */
export const makeGroup = (space: string, making: MakingGroup) =>
  ask<SpaceEntered>(`${spaceAt(space)}/groups`, making);
/** A group, as this account sees it. */
export const fetchGroup = (at: string) => ask<GroupView>(at);
/** Joins a group that needs no link. */
export const joinGroup = (at: string) => ask<null>(`${at}/join`, {});
/** Changes how people get into a group. */
export const setJoining = (at: string, joining: Joining) => ask<null>(`${at}/joining`, { joining });

/** The listed games a space has coming up that this person can be shown, the featured ones first. */
export const fetchComing = (at: string) => ask<ComingGame[]>(`${at}/coming`);

/** Says whether the games listed in a space are in the instance's public feed. */
export const setInFeed = (at: string, on: boolean) => ask<null>(`${at}/in-feed`, { on });

/** Where a space's listed games are posted on Discord. */
export const fetchOnDiscord = (at: string) => ask<OnDiscord>(`${at}/discord`);
/** The Discord servers this account manages that our bot is on, or nothing if it has no Discord account here. */
export const fetchServers = (at: string) => ask<DiscordServer[] | null>(`${at}/discord/servers`);
/** The channels of one of them. */
export const fetchChannels = (at: string, server: string) =>
  ask<DiscordChannel[]>(`${at}/discord/servers/${encodeURIComponent(server)}`);
/** Has the space's listed games posted to one. */
export const postToDiscord = (at: string, where: ChoosingChannel) =>
  ask<null>(`${at}/discord`, where);
/** Has them posted nowhere. */
export const stopDiscord = (at: string) => ask<null>(`${at}/discord/stop`, {});

/** How a space's roles follow a Discord server's, as this person may see it. */
export const fetchDiscordRoles = (at: string) => ask<DiscordRolesView>(`${at}/discord-roles`);
/** The Discord servers where this account manages roles and our bot is, or nothing if it has no Discord account here. */
export const fetchRoleServers = (at: string) =>
  ask<DiscordServer[] | null>(`${at}/discord-roles/servers`);
/** The roles of one of them. */
export const fetchRolesOn = (at: string, server: string) =>
  ask<DiscordRole[]>(`${at}/discord-roles/servers/${encodeURIComponent(server)}`);
/** Has the space's roles follow some of those. */
export const followDiscord = (at: string, choosing: ChoosingRoles) =>
  ask<null>(`${at}/discord-roles`, choosing);
/** Has them follow nothing. */
export const stopFollowing = (at: string) => ask<null>(`${at}/discord-roles/stop`, {});
/** Says whether this person's roles follow. */
export const setMineFollow = (at: string, on: boolean) =>
  ask<null>(`${at}/discord-roles/mine`, { on });

/** Says whether games in a space can be listed for everyone. */
export const setListsGames = (at: string, on: boolean) => ask<null>(`${at}/lists-games`, { on });

/** Says how many hours before a listed game it's late to give up a seat. */
export const setLateHours = (at: string, hours: number) => ask<null>(`${at}/late-hours`, { hours });

/** Changes who can look back on the space's games. */
export const chooseRecaps = (at: string, who: Recaps) => ask<null>(`${at}/recaps`, { who });

/** Changes how many days the space keeps things for. */
export const setKeeps = (at: string, to: KeepsFor) => ask<null>(`${at}/keeping`, to);

/** Changes the place's name. */
export const renamePlace = (at: string, name: string) => ask<null>(`${at}/name`, { name });
/** Makes a new link into the place, or stops there being one. */
export const setInvite = (at: string, open: boolean) => ask<null>(`${at}/invite`, { open });
/** Gives a member a role, or takes it away. */
export const giveRole = (at: string, giving: GivingRole) => ask<null>(`${at}/roles`, giving);
/** Gives a member a role the space made, or takes it away. */
export const giveCustomRole = (at: string, giving: GivingCustomRole) =>
  ask<null>(`${at}/give-custom`, giving);
/** Makes a role of the space's own. */
export const makeRole = (at: string, role: DefiningRole) => ask<null>(`${at}/custom-roles`, role);
/** Changes what one of them is called and does. */
export const editRole = (at: string, id: string, role: DefiningRole) =>
  ask<null>(`${at}/custom-roles/${encodeURIComponent(id)}`, role);
/** Deletes one of them, and takes it from everyone who has it. */
export const deleteRole = (at: string, id: string) =>
  ask<null>(`${at}/custom-roles/${encodeURIComponent(id)}/delete`, {});
/** Changes what the space calls a built-in role. */
export const nameRole = (at: string, naming: NamingRole) => ask<null>(`${at}/role-names`, naming);
/** Takes a member out. */
export const removeMember = (at: string, member: string) => ask<null>(`${at}/remove`, { member });
/** Leaves the place. */
export const leavePlace = (at: string) => ask<null>(`${at}/leave`, {});
/** Deletes the place for good. */
export const deletePlace = (at: string) => ask<null>(`${at}/delete`, {});

/** What an invite link leads to. */
export const fetchInvite = (invite: string) => ask<InviteView>(link(invite));
/** Joins what it leads to: a space under a name, or a group. */
export const followInvite = (invite: string, name: string | null) =>
  ask<SpaceEntered>(link(invite), { name });
