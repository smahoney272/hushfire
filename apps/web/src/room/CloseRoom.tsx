import { Button } from "@hushfire/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";

/** Closing the room for everyone. It takes a second tap. */
export function CloseRoom({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation();
  const [asking, setAsking] = useState(false);
  return (
    <div className="board__leave">
      {asking ? (
        <>
          <p role="alert">{t("room.close.sure")}</p>
          <div className="board__buttons">
            <Button onClick={onClose}>{t("room.close.yes")}</Button>
            <Button variant="primary" onClick={() => setAsking(false)}>
              {t("room.close.no")}
            </Button>
          </div>
        </>
      ) : (
        <Button onClick={() => setAsking(true)}>{t("room.close.ask")}</Button>
      )}
    </div>
  );
}
