import { Button } from "@hushfire/ui";
import { useTranslation } from "react-i18next";
import { Sure } from "../spaces/Sure";

/** Whether someone's games are kept, and changing that. */
export function KeepGames({ keeps, onKeep }: { keeps: boolean; onKeep: (keeps: boolean) => void }) {
  const { t } = useTranslation();
  return (
    <section className="spaces__part">
      <h2 className="hf-heading">{t("history.keep.title")}</h2>
      {keeps ? (
        <Sure
          lead={t("history.keep.on")}
          ask={t("history.keep.stop")}
          sure={t("history.keep.stopSure")}
          onSure={() => onKeep(false)}
        />
      ) : (
        <>
          <p>{t("history.keep.off")}</p>
          <div className="board__buttons">
            <Button onClick={() => onKeep(true)}>{t("history.keep.start")}</Button>
          </div>
        </>
      )}
    </section>
  );
}
