import { useParams, useSearch } from "@tanstack/react-router";
import { instance } from "../instance";
import { OnlineOff, OnlineScreen } from "./OnlineScreen";
import { PlaceOnline } from "./PlaceOnline";
import { RoomScreen } from "./RoomScreen";

const off = () => instance.rooms.online === "off";

/** The space or group a new room is for, in the address of the screen that opens one. */
export interface PlaceInSearch {
  space?: string;
  group?: string;
}

/** Reads it. Anything else there is left out. */
export function placeInSearch({ space, group }: Record<string, unknown>): PlaceInSearch {
  if (typeof group === "string") return { group };
  return typeof space === "string" ? { space } : {};
}

/** What's at `/online`. */
export function OnlineRoute() {
  const { space, group } = placeInSearch(useSearch({ strict: false }));
  if (off()) return <OnlineOff />;
  if (group !== undefined) return <PlaceOnline key={group} place={{ group }} />;
  if (space !== undefined) return <PlaceOnline key={space} place={{ space }} />;
  return <OnlineScreen key="private" />;
}

/** What's at a room's invite link, `/online/$room`. */
export function RoomRoute() {
  const room = useParams({
    strict: false,
    select: (params: { room?: string }) => params.room ?? "",
  });
  return off() ? <OnlineOff /> : <RoomScreen key={room} room={room} />;
}

/** What's at a room's watch link, `/watch/$link`. */
export function WatchRoute() {
  const link = useParams({
    strict: false,
    select: (params: { link?: string }) => params.link ?? "",
  });
  return off() ? <OnlineOff /> : <RoomScreen key={link} room={link} watches />;
}
