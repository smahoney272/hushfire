import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { OwnPage, WillPage, SayRefused } from "../generated/protocol";
import { MOST_LETTERS, type Saying } from "./chat";

interface PagesProps {
  /** What this player can write to be read once someone's dead, and what each says so far. */
  pages: OwnPage[];
  offline: boolean;
  keep: (page: WillPage, words: string) => Promise<Saying>;
}

/** One page, which is kept when they say so. */
function OnePage({ own, offline, keep }: Omit<PagesProps, "pages"> & { own: OwnPage }) {
  const { page, words } = own;
  const { t } = useTranslation();
  const id = useId();
  // What they've written and not kept.
  const [draft, setDraft] = useState<string>();
  const [saving, setSaving] = useState(false);
  const [outcome, setOutcome] = useState<"kept" | SayRefused>();
  const problem = outcome === "kept" ? undefined : outcome;
  const shown = draft ?? words;
  const save = async () => {
    if (saving || offline) return;
    setSaving(true);
    const now = await keep(page, shown);
    setSaving(false);
    setOutcome(now === "sent" ? "kept" : now);
  };
  return (
    <form
      className="chat__write"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <label htmlFor={`${id}-words`}>{t(`chat.pages.${page}.label`)}</label>
      <p id={`${id}-help`} className="hf-small board__muted">
        {t(`chat.pages.${page}.help`)}
      </p>
      <textarea
        id={`${id}-words`}
        rows={3}
        maxLength={MOST_LETTERS}
        value={shown}
        aria-invalid={problem !== undefined}
        aria-describedby={problem ? `${id}-help ${id}-problem` : `${id}-help`}
        onChange={(event) => {
          setDraft(event.target.value);
          setOutcome(undefined);
        }}
      />
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`chat.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" aria-disabled={saving || offline}>
          {t(`chat.pages.${page}.save`)}
        </Button>
      </div>
      <p className="hf-small" aria-live="polite">
        {outcome === "kept" ? t("chat.pages.kept") : null}
      </p>
    </form>
  );
}

/** A player's will, and any notes they'd leave, which only they can read for now. */
export function Pages({ pages, offline, keep }: PagesProps) {
  const { t } = useTranslation();
  return (
    <details className="chat__more">
      <summary>{t("chat.pages.title")}</summary>
      <p className="hf-small board__muted">{t("chat.pages.help")}</p>
      {pages.map((own) => (
        <OnePage key={own.page} own={own} offline={offline} keep={keep} />
      ))}
    </details>
  );
}
