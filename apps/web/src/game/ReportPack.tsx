import { useTranslation } from "react-i18next";
import { wordsOf } from "./library";
import { gameTitle } from "./wording";

/** A way to report a game's pack, in a window of its own. Nothing for a game that comes with the app. */
export function ReportPack({ game }: { game: string }) {
  const { t, i18n } = useTranslation();
  const from = wordsOf(game)?.fingerprint;
  if (from === undefined) return null;
  return (
    <p className="hf-small">
      <a href={`/report?pack=${encodeURIComponent(from)}`} target="_blank" rel="noopener">
        {t("game.report", { game: gameTitle(game, i18n.language) })}
      </a>
    </p>
  );
}
