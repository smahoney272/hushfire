import { Button } from "@hushfire/ui";
import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { MOST_LETTERS } from "../room/chat/chat";
import type { MessageRefused } from "../spaces/generated/protocol";
import type { Answer } from "./api";

interface WriteDirectProps {
  label: string;
  /** Who can read it, and when it can't be sent. */
  help: string;
  send: (words: string) => Promise<Answer<null>>;
  /** Shows what was sent. */
  onSent: () => Promise<void>;
}

/** Writing to someone. What isn't sent stays, to be changed or tried again. */
export function WriteDirect({ label, help, send, onSent }: WriteDirectProps) {
  const { t } = useTranslation();
  const id = useId();
  const field = useRef<HTMLTextAreaElement>(null);
  const [words, setWords] = useState("");
  const [sending, setSending] = useState(false);
  const [problem, setProblem] = useState<MessageRefused>();
  const submit = async () => {
    if (sending) return;
    if (words.trim() === "") {
      setProblem("no-words");
      return;
    }
    setSending(true);
    const answer = await send(words);
    setProblem(answer.ok ? undefined : answer.reason);
    if (answer.ok) {
      setWords("");
      await onSent();
    }
    setSending(false);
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
      <label htmlFor={id}>{label}</label>
      <p id={`${id}-help`} className="hf-small board__muted">
        {help}
      </p>
      <textarea
        ref={field}
        id={id}
        rows={3}
        maxLength={MOST_LETTERS}
        value={words}
        aria-invalid={problem !== undefined}
        aria-describedby={problem ? `${id}-help ${id}-problem` : `${id}-help`}
        onChange={(event) => setWords(event.target.value)}
        onKeyDown={(event) => {
          // Shift starts a new line. While a word is being composed, Enter chooses it.
          if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
          event.preventDefault();
          void submit();
        }}
      />
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`messages.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary" aria-disabled={sending}>
          {t("chat.send")}
        </Button>
      </div>
    </form>
  );
}
