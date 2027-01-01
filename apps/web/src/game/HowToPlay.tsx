import { useTranslation } from "react-i18next";
import { createWording } from "./wording";

/** What someone who's never played needs to know before a game: what its pack says, then what's true of every game. */
export function HowToPlay({ game, narrated }: { game: string; narrated: boolean }) {
  const { t, i18n } = useTranslation();
  const about = createWording(() => "", game, i18n.language).help("pack", "name");
  return (
    <details className="board__more">
      <summary>{t("game.primer.title")}</summary>
      {about ? <p>{about}</p> : null}
      <ul>
        <li>{t("game.primer.role")}</li>
        <li>{t("game.primer.asked")}</li>
        <li>{t(narrated ? "game.primer.narrated" : "game.primer.rules")}</li>
        <li>{t("game.primer.kind")}</li>
      </ul>
    </details>
  );
}
