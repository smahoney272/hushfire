import { introduce } from "../room/api";
import type { Introduction } from "../room/generated/protocol";
import { askServer } from "../shared/ask";
import { groupAt, spaceAt, type Answer } from "../spaces/api";
import type { SpaceRefusal } from "../spaces/generated/protocol";
import type {
  CalendarLink,
  Directory,
  Follow,
  FollowWhat,
  HostView,
  HostWords,
  Invitations,
  Listed,
  Listing,
  ListingView,
  OwnHostWords,
  OwnRecord,
  SavedSearch,
  Saving,
  Search,
  SeatView,
  SeriesView,
  KeepingTemplate,
  Templates,
  Taken,
  TakingSeat,
} from "./generated/protocol";

/** Where a listed game is played. */
export type ListingPlace = { space: string } | { group: string };

async function ask<T>(path: string, body?: unknown): Promise<Answer<T>> {
  const answer = await askServer<T, Partial<SpaceRefusal>>(path, body);
  if (answer.ok) return answer;
  return { ok: false, reason: answer.refusal?.reason ?? "unavailable" };
}

const at = (listing: string) => `/api/listings/${encodeURIComponent(listing)}`;

/** Games this account could join that are what it wants. In the body, so no address says what that is. */
export const findListings = (search: Search) => ask<Directory>("/api/listings/find", search);
/** The searches this account saved. */
export const fetchSearches = () => ask<SavedSearch[]>("/api/searches");
/** Saves one. */
export const saveSearch = (search: Saving) => ask<Listed>("/api/searches", search);
/** Does something to one: says it's been looked at, deletes it, or stops its calendar link. */
export const actOnSearch = (id: string, act: "seen" | "remove" | "unlink") =>
  ask<null>(`/api/searches/${encodeURIComponent(id)}/${act}`, {});
/** Whether new games one finds are in this account's news. */
export const tellOfSearch = (id: string, on: boolean) =>
  ask<null>(`/api/searches/${encodeURIComponent(id)}/tells`, { on });
/** Follows whoever runs a game, in its space, or all that space's games, or stops. */
export const followFrom = (id: string, what: FollowWhat, on: boolean) =>
  ask<null>(`${at(id)}/follow`, { what, on });
/** What this account follows. */
export const fetchFollows = () => ask<Follow[]>("/api/follows");
/** Stops following one. */
export const stopFollowing = (id: string) =>
  ask<null>(`/api/follows/${encodeURIComponent(id)}/remove`, {});
/** Gives one a new calendar link, in place of any it had. */
export const linkSearch = (id: string) =>
  ask<CalendarLink>(`/api/searches/${encodeURIComponent(id)}/link`, {});
/** One listing. */
export const fetchListing = (listing: string) => ask<ListingView>(at(listing));
/** Whoever runs a listed game, in its space. */
export const fetchHost = (listing: string) => ask<HostView>(`${at(listing)}/host`);
/** What this account says about itself where it runs games. */
export const fetchHostWords = (space: string) => ask<OwnHostWords>(`${spaceAt(space)}/host`);
/** Changes it. */
export const writeHostWords = (space: string, words: HostWords) =>
  ask<null>(`${spaceAt(space)}/host`, words);
const templatesAt = (place: ListingPlace) =>
  `${"space" in place ? spaceAt(place.space) : groupAt(place.group)}/templates`;

/** Lists a game. */
export const makeListing = (place: ListingPlace, listing: Listing) =>
  ask<Listed>(
    `${"space" in place ? spaceAt(place.space) : groupAt(place.group)}/listings`,
    listing,
  );
/** Changes what one says. */
export const changeListing = (id: string, listing: Listing) => ask<null>(at(id), listing);
/** What this account can start a listing from in a place. */
export const fetchTemplates = (place: ListingPlace) => ask<Templates>(templatesAt(place));
/** Keeps what a listing says, for itself or for whoever runs the space's games. */
export const keepTemplate = (place: ListingPlace, template: KeepingTemplate) =>
  ask<null>(templatesAt(place), template);
/** Deletes one. */
export const removeTemplate = (id: string) =>
  ask<null>(`/api/templates/${encodeURIComponent(id)}/remove`, {});
/** The games this account runs that repeat. */
export const fetchSeries = () => ask<SeriesView[]>("/api/series");
/** Lists no more of one. */
export const stopSeries = (id: string) =>
  ask<null>(`/api/series/${encodeURIComponent(id)}/stop`, {});
/** Keeps no more chairs for one of its regulars. */
export const removeRegular = (id: string, regular: string) =>
  ask<null>(
    `/api/series/${encodeURIComponent(id)}/regulars/${encodeURIComponent(regular)}/remove`,
    {},
  );
/** Takes one down. */
export const removeListing = (id: string) => ask<null>(`${at(id)}/remove`, {});

/** Goes into a game's room, and opens it first for whoever runs the game. */
export const enterGame = (id: string, who: Introduction) => introduce(`${at(id)}/room`, who);

/** The games this account runs, has a seat in, waits for or asked for one. */
export const fetchOwnSeats = () => ask<ListingView[]>("/api/seats");
/** Takes a seat, asks for one, or waits for one if there's none. */
export const takeSeat = (id: string, seat: TakingSeat) => ask<Taken>(`${at(id)}/seat`, seat);
/** Takes the seat this account is offered. */
export const takeOffer = (id: string) => ask<Taken>(`${at(id)}/take-offer`, {});
/** Has this account stand by for a game it's in line for, or not any more. */
export const standBy = (id: string, on: boolean) => ask<null>(`${at(id)}/standby`, { on });
/** Says this account is still coming to a game it has a seat in. */
export const stillComing = (id: string) => ask<null>(`${at(id)}/coming`, {});
/** Gives up this account's seat or the one it's offered, stops waiting, or takes back that it asked. */
export const leaveSeat = (id: string) => ask<null>(`${at(id)}/leave`, {});
/** This account isn't a regular any more. */
export const stopRegular = (id: string) => ask<null>(`${at(id)}/stop-regular`, {});
/** Who can be invited to a game and its link, for whoever runs it. */
export const fetchInvitations = (id: string) => ask<Invitations>(`${at(id)}/invitations`);
/** Invites one of the space's members. */
export const inviteTo = (id: string, member: string) => ask<null>(`${at(id)}/invite`, { member });
/** Gives a game a new link in place of any it had, or stops it. */
export const linkListing = (id: string, open: boolean) => ask<null>(`${at(id)}/link`, { open });
/** Follows a game's link, which shows it to this account from then on. */
export const followLink = (id: string, invite: string) =>
  ask<null>(`${at(id)}/invited/${encodeURIComponent(invite)}`, {});
/** Who has a seat, who waits and who asked, for whoever runs the game. */
export const fetchSeats = (id: string) => ask<SeatView[]>(`${at(id)}/seats`);
/** Says whether it counts that someone didn't come. */
export const sayTurnout = (id: string, seat: string, counts: boolean) =>
  ask<null>(`${at(id)}/seats/${encodeURIComponent(seat)}/turnout`, { counts });
/** Whether this account comes to the games it has a seat in. */
export const fetchRecord = () => ask<OwnRecord>("/api/record");
/** Says yes or no to someone who asked, takes a seat back, or keeps someone one each time. */
export const answerSeat = (id: string, seat: string, act: "accept" | "refuse" | "regular") =>
  ask<null>(`${at(id)}/seats/${encodeURIComponent(seat)}/${act}`, {});

/** Says whether the space or group a game is in features it. */
export const featureListing = (id: string, on: boolean) =>
  ask<null>(`/api/listings/${encodeURIComponent(id)}/featured`, { on });
