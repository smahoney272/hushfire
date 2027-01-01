import { useParams } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePacks } from "../game/library";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import { fetchGroup, fetchSpace, groupAt, spaceAt, type Answer } from "../spaces/api";
import type { GroupView, SpaceView } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import type { ListingPlace } from "./api";
import { ListingForm } from "./ListingForm";
import { NoDirectory } from "./NoDirectory";
import "../board/board.css";

/** What's at `/spaces/$space/list-game` and `/groups/$group/list-game`. */
export function MakeListingRoute() {
  const { space, group } = useParams({
    strict: false,
    select: (params: { space?: string; group?: string }) => params,
  });
  if (instance.rooms.online !== "public") return <NoDirectory />;
  const place = group === undefined ? { space: space ?? "" } : { group };
  return <MakeListingScreen key={group ?? space} place={place} />;
}

/** Lists a game in a space or a group, for someone who runs games there. */
function MakeListingScreen({ place }: { place: ListingPlace }) {
  const { t } = useTranslation();
  const [view, setView] = useState<Answer<SpaceView | GroupView>>();
  const space = "space" in place ? place.space : undefined;
  const group = "group" in place ? place.group : undefined;
  const load = useCallback(() => {
    const asked =
      group === undefined ? fetchSpace(spaceAt(space ?? "")) : fetchGroup(groupAt(group));
    void asked.then(setView);
  }, [space, group]);
  useEffect(load, [load]);
  const packs = usePacks(view?.ok ? view.value.packs : []);
  usePageTitle(t("directory.form.title"));

  if (view?.ok && view.value.runs_games && view.value.lists_games && packs.at !== "fetching") {
    const { name, audience, games, in_feed: inFeed } = view.value;
    const onDiscord = view.value.on_discord === true;
    return <ListingForm place={{ at: place, name, audience, games, inFeed, onDiscord }} />;
  }
  const refused = !view?.ok
    ? view?.reason
    : !view.value.runs_games
      ? "not-allowed"
      : view.value.lists_games
        ? undefined
        : "lists-no-games";
  return (
    <div className="board">
      <h1 className="hf-title">{t("directory.form.title")}</h1>
      {refused ? (
        <SpaceProblem reason={refused} onRetry={load} />
      ) : (
        <p role="status">{t("spaces.loading")}</p>
      )}
    </div>
  );
}
