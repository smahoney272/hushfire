import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TemplateRan } from "../directory/generated/protocol";
import { fetchTemplatesRan } from "./api";
import { Outcomes, useShares } from "./Outcomes";
import { Part } from "./Part";
import { Rows } from "./Rows";
import { useGameNames } from "./useGameNames";

/** How the games someone listed from each template went. Nothing's said if they haven't, or if it can't be fetched. */
export function RanTemplates() {
  const { t } = useTranslation();
  const [ran, setRan] = useState<TemplateRan[]>([]);
  useEffect(() => {
    void fetchTemplatesRan().then((answer) => {
      if (answer.ok) setRan(answer.value);
    });
  }, []);
  const names = useGameNames(ran);
  const shares = useShares();
  if (ran.length === 0) return null;
  return (
    <Part title={t("ran.templates.title")}>
      <p className="hf-small board__muted history__narrow">{t("ran.templates.help")}</p>
      {ran.map(({ name, game, listed, seats, taken, came, gave_up, absent, decided, won }, at) => {
        const all = came + gave_up + absent;
        return (
          <section key={at} className="history__setup">
            <h3 className="hf-label">{t("history.inGame", { name, game: names.title(game) })}</h3>
            <p>{t("ran.templates.listed", { count: listed })}</p>
            <Rows
              rows={[
                { key: "taken", what: <p>{t("ran.templates.taken")}</p>, ...shares(taken, seats) },
                ...(all === 0
                  ? []
                  : (
                      [
                        ["came", came],
                        ["gaveUp", gave_up],
                        ["absent", absent],
                      ] as const
                    ).map(([key, times]) => ({
                      key,
                      what: <p>{t(`spaceStats.became.${key}`)}</p>,
                      ...shares(times, all),
                    }))),
              ]}
            />
            {won.length > 0 ? (
              <>
                <h4 className="hf-label">{t("ran.templates.won")}</h4>
                <Outcomes
                  game={game}
                  decided={decided}
                  outcomes={won.map(({ side, games }) => ({ side, wins: games }))}
                  names={names}
                />
              </>
            ) : null}
          </section>
        );
      })}
    </Part>
  );
}
