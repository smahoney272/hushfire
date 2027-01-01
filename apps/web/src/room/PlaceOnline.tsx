import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import { fetchGroup, fetchSpace, groupAt, spaceAt, type Answer } from "../spaces/api";
import type { GroupView, SpaceView } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import type { RoomPlace } from "./generated/protocol";
import { OnlineScreen } from "./OnlineScreen";

/** Opens a room in a space or a group, for someone who runs games there or is learning to. */
export function PlaceOnline({ place }: { place: RoomPlace }) {
  const { t } = useTranslation();
  usePageTitle(t("room.title"));
  const [view, setView] = useState<Answer<SpaceView | GroupView>>();
  const space = "space" in place ? place.space : undefined;
  const group = "group" in place ? place.group : undefined;
  const load = useCallback(() => {
    const asked =
      group === undefined ? fetchSpace(spaceAt(space ?? "")) : fetchGroup(groupAt(group));
    void asked.then(setView);
  }, [space, group]);
  useEffect(load, [load]);

  if (view?.ok && view.value.opens_rooms) {
    const { name, me, members, audience, games, packs } = view.value;
    const called = members.find(({ id }) => id === me)?.name;
    return <OnlineScreen place={{ at: place, name, called, audience, games, packs }} />;
  }
  return (
    <div className="board">
      <h1 className="hf-title">{t("room.title")}</h1>
      {view ? (
        <SpaceProblem reason={view.ok ? "not-allowed" : view.reason} onRetry={load} />
      ) : (
        <p role="status">{t("spaces.loading")}</p>
      )}
    </div>
  );
}
