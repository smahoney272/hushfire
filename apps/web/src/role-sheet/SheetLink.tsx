import { useTranslation } from "react-i18next";
import { sheetPath } from "./links";
import "./role-sheet.css";

/**
 * A link that opens a game's role sheet in a new tab, so a player in a room keeps their place in
 * the game.
 */
export function SheetLink({
  game,
  leftOut,
}: {
  game: string;
  /** The roles a changed setup leaves out. */
  leftOut?: readonly string[] | undefined;
}) {
  const { t } = useTranslation();
  return (
    <p>
      <a
        href={sheetPath(game, leftOut)}
        target="_blank"
        rel="noopener"
        className="role-sheet__open"
      >
        {t("roleSheet.newTab")}
      </a>
    </p>
  );
}
