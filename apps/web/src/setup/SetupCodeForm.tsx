import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SetupRefused } from "./generated/protocol";

/** Asks for the code from the server's log. `onSubmit` says why it was refused, if it was. */
export function SetupCodeForm({
  onSubmit,
}: {
  onSubmit: (code: string) => Promise<SetupRefused | undefined>;
}) {
  const { t } = useTranslation();
  const id = useId();
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<SetupRefused>();
  return (
    <form
      className="board__start"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        if (busy) return;
        setBusy(true);
        void onSubmit(code.trim()).then((refused) => {
          setProblem(refused);
          setBusy(false);
        });
      }}
    >
      <div className="board__field">
        <label htmlFor={`${id}-code`}>{t("setup.code.label")}</label>
        <p id={`${id}-help`} className="hf-small board__muted">
          {t("setup.code.help")}
        </p>
        <input
          id={`${id}-code`}
          value={code}
          autoComplete="off"
          autoCapitalize="characters"
          spellCheck={false}
          required
          aria-invalid={problem !== undefined}
          aria-describedby={`${id}-help${problem ? ` ${id}-problem` : ""}`}
          onChange={(event) => setCode(event.target.value)}
        />
      </div>
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`setup.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary" aria-disabled={busy}>
          {t("setup.code.go")}
        </Button>
      </div>
    </form>
  );
}
