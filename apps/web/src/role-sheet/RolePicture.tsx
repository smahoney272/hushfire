import type { Name } from "@hushfire/engine";
import { useState } from "react";
import { wordsOf } from "../game/library";
import type { Wording } from "../game/wording";
import { RoleMark } from "./RoleMark";

/** A role's picture from a pack an operator installed (ADR 0109), or a mark made from its name. */
export function RolePicture({
  game,
  role,
  wording,
  group = 0,
}: {
  game: string;
  role: Name;
  wording: Wording;
  /** Which group of roles it's in, from 0, for a mark's shape. */
  group?: number;
}) {
  const [missing, setMissing] = useState<string>();
  const found = wordsOf(game);
  const file = found?.words.pictures?.[role];
  const mark = <RoleMark name={wording.name("role", role)} group={group} />;
  if (!found || file === undefined) return mark;
  const from = `/api/packs/${encodeURIComponent(found.fingerprint)}/art/${encodeURIComponent(file)}`;
  // A space's own pack has none to fetch, and neither does a device that's offline.
  if (missing === from) return mark;
  const described = wording.optional(`art-${file.replace(/\.[a-z]+$/, "")}`) ?? "";
  return (
    <img
      className="role-sheet__picture"
      src={from}
      alt={described}
      onError={() => setMissing(from)}
    />
  );
}
