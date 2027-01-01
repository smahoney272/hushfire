import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Problem } from "./problem";
import { ProblemText } from "./ProblemText";

/** An email address, sent somewhere. */
export function AddressForm({
  problem,
  submitLabel,
  onSubmit,
}: {
  problem: Problem | null;
  submitLabel?: string;
  onSubmit: (address: string) => Promise<void>;
}) {
  const { t } = useTranslation();
  const id = useId();
  const [address, setAddress] = useState("");
  const [busy, setBusy] = useState(false);
  return (
    <form
      className="account__form"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        setBusy(true);
        void onSubmit(address.trim()).finally(() => setBusy(false));
      }}
    >
      <div className="board__field">
        <label htmlFor={`${id}-address`}>{t("account.address.label")}</label>
        <input
          id={`${id}-address`}
          type="email"
          value={address}
          autoComplete="email"
          spellCheck={false}
          required
          aria-invalid={problem !== null}
          aria-describedby={problem ? `${id}-problem` : undefined}
          onChange={(event) => setAddress(event.target.value)}
        />
      </div>
      <ProblemText id={`${id}-problem`} problem={problem} />
      <div className="board__buttons">
        <Button type="submit" variant="primary" disabled={busy}>
          {submitLabel ?? t("account.address.send")}
        </Button>
      </div>
    </form>
  );
}
