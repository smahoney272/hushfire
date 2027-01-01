import { Button } from "@hushfire/ui";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import { setInFeed, setLateHours, setListsGames } from "./api";
import type { SpaceNews } from "./News";
import { Part } from "./Part";
import { Sure } from "./Sure";
import type { Change } from "./usePlace";

interface ListingPartProps {
  at: string;
  on: boolean;
  /** Whether it's for teenagers only, whose games no other adult is shown. */
  teens: boolean;
  /** Whether they're in the instance's public feed, if it has one and they can be. */
  inFeed: boolean | undefined;
  /** How many hours before a game it's late to give up a seat. */
  late: number;
  news: SpaceNews | undefined;
  change: Change;
}

/** What a space can choose from. */
const hours = [2, 6, 12, 24, 48];

/** Whether games in a space can be listed for everyone, for whoever changes its settings. */
export function ListingPart({ at, on, teens, inFeed, late, news, change }: ListingPartProps) {
  const { t } = useTranslation();
  const id = useId();
  const set = (to: boolean, said: string) =>
    void change("listing", () => setListsGames(at, to), said);
  return (
    <Part at="listing" news={news} title={t("spaces.listing.title")}>
      <p>{t(on ? "spaces.listing.on" : "spaces.listing.off")}</p>
      {teens ? <p>{t("spaces.listing.teens")}</p> : null}
      {on ? (
        <>
          <div className="board__field">
            <label htmlFor={`${id}-late`}>{t("spaces.listing.late")}</label>
            <p id={`${id}-help`} className="hf-small board__muted">
              {t("spaces.listing.lateHelp")}
            </p>
            <select
              id={`${id}-late`}
              value={late}
              aria-describedby={`${id}-help`}
              onChange={(event) => {
                const chosen = Number(event.target.value);
                const said = t("spaces.listing.lateChanged");
                void change("listing", () => setLateHours(at, chosen), said);
              }}
            >
              {hours.map((each) => (
                <option key={each} value={each}>
                  {t("spaces.listing.lateHours", { hours: each })}
                </option>
              ))}
            </select>
          </div>
          {inFeed === undefined ? null : (
            <div className="board__field">
              <p>{t(inFeed ? "spaces.listing.feed.on" : "spaces.listing.feed.off")}</p>
              <div className="board__buttons">
                <Button
                  variant="secondary"
                  onClick={() => {
                    const said = t(
                      inFeed ? "spaces.listing.feed.stopped" : "spaces.listing.feed.started",
                    );
                    void change("listing", () => setInFeed(at, !inFeed), said);
                  }}
                >
                  {t(inFeed ? "spaces.listing.feed.stop" : "spaces.listing.feed.start")}
                </Button>
              </div>
            </div>
          )}
          <Sure
            lead={t("spaces.listing.stopLead")}
            ask={t("spaces.listing.stop")}
            sure={t("spaces.listing.stopSure")}
            onSure={() => set(false, t("spaces.listing.stopped"))}
          />
        </>
      ) : (
        <div className="board__buttons">
          <Button onClick={() => set(true, t("spaces.listing.started"))}>
            {t("spaces.listing.start")}
          </Button>
        </div>
      )}
    </Part>
  );
}
