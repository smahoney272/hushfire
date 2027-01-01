import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchLeagues, groupAt, spaceAt } from "../spaces/api";
import type { LeagueView } from "../spaces/generated/protocol";
import type { RoomPlace } from "./generated/protocol";

interface LeagueChoiceProps {
  place: RoomPlace;
  league: string | undefined;
  onChange: (league: string | undefined) => void;
}

/** Which of the space's leagues a new room's games count in, if it has any (docs/adr/0145-leagues.md). */
export function LeagueChoice({ place, league, onChange }: LeagueChoiceProps) {
  const { t } = useTranslation();
  const id = useId();
  const [leagues, setLeagues] = useState<LeagueView[]>([]);
  const at = "space" in place ? spaceAt(place.space) : groupAt(place.group);
  useEffect(() => {
    // Without them the room still opens. Its games just don't count.
    void fetchLeagues(at).then((answer) => setLeagues(answer.ok ? answer.value.leagues : []));
  }, [at]);
  if (leagues.length === 0) return null;
  return (
    <div className="board__field">
      <label htmlFor={id}>{t("room.league.label")}</label>
      <p id={`${id}-help`} className="hf-small board__muted">
        {t("room.league.help")}
      </p>
      <select
        id={id}
        value={league ?? ""}
        aria-describedby={`${id}-help`}
        onChange={(event) => onChange(event.target.value || undefined)}
      >
        <option value="">{t("room.league.none")}</option>
        {leagues.map((one) => (
          <option key={one.id} value={one.id}>
            {one.name}
          </option>
        ))}
      </select>
    </div>
  );
}
