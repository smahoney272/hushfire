import { Button, useAnnounce } from "@hushfire/ui";
import { useEffect, useId, useRef } from "react";
import { useTranslation } from "react-i18next";
import type { Statement } from "../moderation/generated/protocol";
import { StatementText } from "../moderation/StatementText";
import type { Renaming } from "./connection";
import type { Introduction } from "./generated/protocol";
import { IntroductionForm } from "./IntroductionForm";
import "../moderation/moderation.css";

interface WarningsProps {
  warnings: Statement[];
  /** They've read one, so it isn't shown again. */
  onRead: (action: string) => void;
  /** Chooses another name, if that's what they're told to do. */
  rename: (who: Introduction) => Promise<Renaming>;
  /** They have another name now. */
  onRenamed: (name: string) => void;
}

/**
 * What moderators tell someone: warnings, or that they have to choose another name, which only this person is shown. The game goes on around them, so they
 * don't take the focus, and a screen reader hears that there's one.
 */
export function Warnings({ warnings, onRead, rename, onRenamed }: WarningsProps) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const id = useId();
  const latest = warnings.at(-1)?.action;
  const renaming = warnings.at(-1)?.kind === "force-rename";
  const heard = useRef<string>(undefined);
  useEffect(() => {
    if (latest && latest !== heard.current)
      announce(t(renaming ? "room.rename.announce" : "room.warning.announce"));
    heard.current = latest;
  }, [announce, latest, renaming, t]);
  return warnings.map((statement) => (
    <section
      key={statement.action}
      className="board__section room__keep"
      aria-labelledby={`${id}-${statement.action}`}
    >
      <h2 id={`${id}-${statement.action}`} className="hf-subheading">
        {t("room.warning.title")}
      </h2>
      <StatementText statement={statement} />
      <DecisionLink action={statement.action} />
      {statement.kind === "force-rename" ? (
        <>
          <p>{t("room.rename.lead")}</p>
          <IntroductionForm
            go={t("room.rename.go")}
            send={rename}
            onJoined={(_, name) => {
              announce(t("room.rename.done", { name }));
              onRenamed(name);
            }}
          />
        </>
      ) : (
        <div className="board__buttons">
          <Button onClick={() => onRead(statement.action)}>{t("room.warning.read")}</Button>
        </div>
      )}
    </section>
  ));
}

/** The page that shows an action whole, and takes an appeal. It opens beside the room. */
export function DecisionLink({ action }: { action: string }) {
  const { t } = useTranslation();
  return (
    <a
      className="moderation__open"
      href={`/decision/${action}`}
      target="_blank"
      rel="noopener noreferrer"
    >
      {t("room.warning.appeal")}
    </a>
  );
}
