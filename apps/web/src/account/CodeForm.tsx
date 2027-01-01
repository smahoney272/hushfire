import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Problem } from "./problem";
import { ProblemText } from "./ProblemText";

/** A code from an email, or a recovery code. */
export function CodeForm({
  label,
  problem,
  onSubmit,
}: {
  label: string;
  problem: Problem | null;
  onSubmit: (code: string) => Promise<void>;
}) {
  const { t } = useTranslation();
  const id = useId();
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  return (
    <form
      className="account__form"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        setBusy(true);
        void onSubmit(code.trim()).finally(() => setBusy(false));
      }}
    >
      <div className="board__field">
        <label htmlFor={`${id}-code`}>{label}</label>
        <input
          id={`${id}-code`}
          className="account__code"
          value={code}
          autoComplete="one-time-code"
          autoCapitalize="characters"
          spellCheck={false}
          required
          aria-invalid={problem !== null}
          aria-describedby={problem ? `${id}-problem` : undefined}
          onChange={(event) => setCode(event.target.value)}
        />
      </div>
      <ProblemText id={`${id}-problem`} problem={problem} />
      <div className="board__buttons">
        <Button type="submit" variant="primary" disabled={busy}>
          {t("account.code.go")}
        </Button>
      </div>
    </form>
  );
}
