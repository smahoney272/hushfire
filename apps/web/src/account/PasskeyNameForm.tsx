import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Problem } from "./problem";
import { ProblemText } from "./ProblemText";

/** A name for a new passkey, then making it. */
export function PasskeyNameForm({
  problem,
  submitLabel,
  onSubmit,
}: {
  problem: Problem | null;
  submitLabel: string;
  onSubmit: (name: string) => Promise<void>;
}) {
  const { t } = useTranslation();
  const id = useId();
  const [name, setName] = useState(() => t("account.passkey.defaultName"));
  const [busy, setBusy] = useState(false);
  return (
    <form
      className="account__form"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        setBusy(true);
        void onSubmit(name.trim()).finally(() => setBusy(false));
      }}
    >
      <div className="board__field">
        <label htmlFor={`${id}-name`}>{t("account.passkey.name")}</label>
        <input
          id={`${id}-name`}
          value={name}
          maxLength={64}
          required
          autoComplete="off"
          aria-invalid={problem !== null}
          aria-describedby={`${id}-hint${problem ? ` ${id}-problem` : ""}`}
          onChange={(event) => setName(event.target.value)}
        />
        <p id={`${id}-hint`} className="hf-small board__muted">
          {t("account.passkey.nameHint")}
        </p>
      </div>
      <ProblemText id={`${id}-problem`} problem={problem} />
      <div className="board__buttons">
        <Button type="submit" variant="primary" disabled={busy}>
          {submitLabel}
        </Button>
      </div>
    </form>
  );
}
