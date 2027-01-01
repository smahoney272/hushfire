import { Button } from "@hushfire/ui";
import { useParams, useSearch } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useSheet } from "../game/useSheet";
import { createWording, gameTitle } from "../game/wording";
import { loadOnDevice, type LoadEngine } from "../shared/loadEngine";
import { usePageTitle } from "../shared/usePageTitle";
import { leaveOut } from "./leaveOut";
import { leftOutInSearch } from "./links";
import { RoleSheet } from "./RoleSheet";
import { TokenSheet } from "./TokenSheet";
import "./role-sheet.css";

/** The role sheet for the game in the address, such as `/roles/werewolf`. */
export function RoleSheetRoute() {
  const game = useParams({
    strict: false,
    select: (params: { game?: string }) => params.game ?? "",
  });
  const { without = "" } = leftOutInSearch(useSearch({ strict: false }));
  return <RoleSheetScreen key={game} game={game} without={without} />;
}

/**
 * A game's role sheet (docs/design/table.md section 7): every role it can use, what each does,
 * and the night order, for anyone at the table to read on their own phone or print. It's built on
 * this device from the game's pack, so it needs no seat and works offline once opened.
 */
export function RoleSheetScreen({
  game,
  without = "",
  load = loadOnDevice,
}: {
  game: string;
  /** The roles a changed setup leaves out, with commas between. */
  without?: string;
  load?: LoadEngine;
}) {
  const { t, i18n } = useTranslation();
  const { language } = i18n;
  const loaded = useSheet(game, { load });
  // A fetched game has its words only once it's loaded.
  const title = gameTitle(game, language);
  usePageTitle(t("roleSheet.title", { game: title }));
  const [large, setLarge] = useState(false);
  const [narrator, setNarrator] = useState(false);
  const [tokens, setTokens] = useState(false);

  const { sheet, wording } = useMemo(
    () => ({
      sheet:
        loaded.at === "ready"
          ? leaveOut(loaded.sheet, without.split(",").filter(Boolean))
          : undefined,
      wording: createWording(() => "", game, language),
    }),
    [loaded, game, language, without],
  );

  return (
    <div
      className={[
        "role-sheet",
        large ? "role-sheet--large" : "",
        tokens ? "role-sheet--tokens" : "",
      ].join(" ")}
    >
      <h1 className="hf-title">{t("roleSheet.title", { game: title })}</h1>
      {loaded.at === "loading" ? <p role="status">{t("roleSheet.loading")}</p> : null}
      {loaded.at === "failed" ? <p role="alert">{t("roleSheet.failed")}</p> : null}
      {loaded.at === "unknown" ? <p role="alert">{t("roleSheet.unknown")}</p> : null}
      {sheet ? (
        <>
          <p>{t("roleSheet.lead")}</p>
          {without === "" ? null : <p>{t("roleSheet.changed")}</p>}
          <fieldset className="role-sheet__options">
            <legend className="hf-subheading">{t("roleSheet.options.title")}</legend>
            <label className="role-sheet__option">
              <input
                type="checkbox"
                checked={large}
                onChange={(event) => setLarge(event.target.checked)}
              />
              {t("roleSheet.options.large")}
            </label>
            {tokens ? null : (
              <label className="role-sheet__option">
                <input
                  type="checkbox"
                  checked={narrator}
                  onChange={(event) => setNarrator(event.target.checked)}
                />
                {t("roleSheet.options.narrator")}
              </label>
            )}
            <label className="role-sheet__option">
              <input
                type="checkbox"
                checked={tokens}
                onChange={(event) => setTokens(event.target.checked)}
              />
              {t("roleSheet.options.tokens")}
            </label>
            <div>
              <Button onClick={() => window.print()}>{t("roleSheet.options.print")}</Button>
            </div>
          </fieldset>
          {tokens ? (
            <TokenSheet sheet={sheet} game={game} wording={wording} />
          ) : (
            <RoleSheet sheet={sheet} game={game} wording={wording} narrator={narrator} />
          )}
        </>
      ) : null}
    </div>
  );
}
