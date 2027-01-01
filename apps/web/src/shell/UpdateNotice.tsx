import { Button, useAnnounce } from "@hushfire/ui";
import { useRegisterSW } from "virtual:pwa-register/react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

/**
 * Says when a new version has downloaded, and changes to it only when asked. Otherwise it's used
 * the next time the app opens, so nothing is replaced in the middle of a game.
 */
export function UpdateNotice() {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const {
    needRefresh: [ready, setReady],
    updateServiceWorker,
  } = useRegisterSW();
  const [updating, setUpdating] = useState(false);
  const message = updating ? t("update.updating") : t("update.ready");

  useEffect(() => {
    if (ready) announce(message);
  }, [announce, message, ready]);

  if (!ready) return null;
  return (
    <div className="shell__update hf-paper">
      <p>{message}</p>
      <div className="shell__update-actions">
        <Button
          variant="primary"
          disabled={updating}
          onClick={() => {
            setUpdating(true);
            void updateServiceWorker(true);
          }}
        >
          {t("update.now")}
        </Button>
        <Button disabled={updating} onClick={() => setReady(false)}>
          {t("update.later")}
        </Button>
      </div>
    </div>
  );
}
