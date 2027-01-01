import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SayRefused } from "../generated/protocol";
import type { Saying } from "./chat";

/** The most characters a message can have, as the server has it. */
const MOST = 500;

interface ChangeWordsProps {
  /** What the message says now. */
  words: string;
  save: (words: string) => Promise<Saying>;
  /** They're done, or have thought better of it. */
  onDone: () => void;
}

/** Changing a message that's just been sent. It stays open if the change isn't made, to try again. */
export function ChangeWords({ words, save, onDone }: ChangeWordsProps) {
  const { t } = useTranslation();
  const id = useId();
  const field = useRef<HTMLTextAreaElement>(null);
  const [draft, setDraft] = useState(words);
  const [sending, setSending] = useState(false);
  const [problem, setProblem] = useState<SayRefused>();
  useEffect(() => field.current?.focus(), []);
  const submit = async () => {
    if (sending) return;
    if (draft.trim() === "") {
      setProblem("no-words");
      return;
    }
    setSending(true);
    const outcome = await save(draft);
    setSending(false);
    if (outcome === "sent") {
      onDone();
      return;
    }
    setProblem(outcome);
    field.current?.focus();
  };
  return (
    <form
      className="chat__write"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <label htmlFor={`${id}-words`}>{t("chat.edit.label")}</label>
      <textarea
        ref={field}
        id={`${id}-words`}
        rows={2}
        maxLength={MOST}
        value={draft}
        aria-invalid={problem !== undefined}
        aria-describedby={problem ? `${id}-problem` : undefined}
        onChange={(event) => setDraft(event.target.value)}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === "Escape") onDone();
          if (event.key !== "Enter" || event.shiftKey) return;
          event.preventDefault();
          void submit();
        }}
      />
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`chat.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary" aria-disabled={sending}>
          {t("chat.edit.save")}
        </Button>
        <Button onClick={onDone}>{t("chat.edit.cancel")}</Button>
      </div>
    </form>
  );
}
