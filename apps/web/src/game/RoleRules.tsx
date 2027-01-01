import type { Name } from "@hushfire/engine";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { LoadEngine } from "../shared/loadEngine";
import { Abilities, ExactSummary } from "./ExactRules";
import { useSheet } from "./useSheet";
import type { Wording } from "./wording";

interface RoleRulesProps {
  game: string;
  role: Name;
  wording: Wording;
  load?: LoadEngine | undefined;
}

/**
 * What a role does: its card's words, and exactly what it does a tap away. The exact rules are
 * worked out on this device when they're opened, and what's fetched for it is the same whichever role
 * it is. A role with no words of its own has them open.
 */
export function RoleRules({ game, role, wording, load }: RoleRulesProps) {
  const { t } = useTranslation();
  const help = wording.help("role", role);
  const [open, setOpen] = useState(!help);
  const loaded = useSheet(game, { ...(load ? { load } : {}), wanted: open });
  const abilities = loaded.at === "ready" ? loaded.sheet.exact.roles[role] : undefined;
  return (
    <>
      {help ? <p>{help}</p> : null}
      <details
        className="exact"
        open={open}
        onToggle={(event) => setOpen(event.currentTarget.open)}
      >
        <ExactSummary of={wording.name("role", role)} />
        {loaded.at === "loading" ? <p role="status">{t("exactRules.loading")}</p> : null}
        {loaded.at === "failed" || loaded.at === "unknown" ? (
          <p role="alert">{t("exactRules.failed")}</p>
        ) : null}
        {loaded.at === "ready" && !abilities ? <p>{t("exactRules.none")}</p> : null}
        {abilities ? <Abilities abilities={abilities} wording={wording} /> : null}
      </details>
    </>
  );
}
