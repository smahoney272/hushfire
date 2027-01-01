import { Button } from "@hushfire/ui";
import { useId, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { ModerationRefused } from "./generated/protocol";

interface ReasonFormProps {
  label: string;
  /** Who reads what they write. */
  help: string;
  /** The button, such as "Close the case". */
  go: string;
  /** The most characters they can write. */
  most?: number;
  /** Words to start from, offered with a button. */
  usual?: string | undefined;
  /** Fields before the reason. */
  before?: ReactNode;
  /** Fields after it. */
  after?: ReactNode;
  /** Does it, and says why it couldn't, if it couldn't. */
  send: (reason: string) => Promise<ModerationRefused | undefined>;
}

/** Something that needs a reason: what to do, why, and what became of it. */
export function ReasonForm(props: ReasonFormProps) {
  const { label, help, go, most = 1000, usual, before, after, send } = props;
  const { t } = useTranslation();
  const id = useId();
  const [reason, setReason] = useState("");
  const [problem, setProblem] = useState<ModerationRefused>();
  const [busy, setBusy] = useState(false);
  const wrong = problem === "no-reason" || problem === "too-long";

  const submit = async () => {
    if (reason.trim() === "") {
      setProblem("no-reason");
      return;
    }
    setBusy(true);
    const refused = await send(reason.trim());
    setBusy(false);
    setProblem(refused);
    if (!refused) setReason("");
  };

  return (
    <form
      className="board__start"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        if (!busy) void submit();
      }}
    >
      {before}
      <div className="board__field">
        <label htmlFor={`${id}-reason`}>{label}</label>
        <p id={`${id}-help`} className="hf-small board__muted">
          {help}
        </p>
        <textarea
          id={`${id}-reason`}
          rows={3}
          maxLength={most}
          required
          value={reason}
          aria-invalid={wrong}
          aria-describedby={`${id}-help${wrong ? ` ${id}-problem` : ""}`}
          onChange={(event) => setReason(event.target.value)}
        />
      </div>
      {after}
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`moderation.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary" aria-disabled={busy}>
          {go}
        </Button>
        {usual ? (
          <Button onClick={() => setReason(usual)}>{t("moderation.act.usual")}</Button>
        ) : null}
      </div>
    </form>
  );
}
