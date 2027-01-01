import { Link, useLocation } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { fetchProgress } from "./api";

/** Says on every page but the setup's own that the instance isn't open yet, until it is. */
export function SetupNotice() {
  const { t } = useTranslation();
  const here = useLocation({ select: (location) => location.pathname });
  // An instance without accounts has nothing to set up. An open one never closes.
  const [closed, setClosed] = useState<boolean | undefined>(
    instance.accounts.methods.length > 0 ? undefined : false,
  );
  useEffect(() => {
    if (closed === false) return;
    let live = true;
    void fetchProgress().then((answer) => {
      if (live && answer.ok) setClosed(!answer.value.open);
    });
    return () => {
      live = false;
    };
  }, [closed, here]);

  if (!closed || here === "/setup") return null;
  return (
    <div className="shell__update hf-paper">
      <p>{t("setup.notice", { name: instance.identity.name })}</p>
      <Link to="/setup" className="hf-button hf-button--secondary">
        {t("setup.noticeGo")}
      </Link>
    </div>
  );
}
