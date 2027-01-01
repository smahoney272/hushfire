import { Button } from "@hushfire/ui";
import { useId, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { NameReview } from "../report/NameReview";
import type { Answer } from "./api";
import type { SpaceRefused } from "./generated/protocol";
import { isAboutName, MOST_IN_A_NAME, NameField, reviewed } from "./NameField";

interface NameFormProps<T> {
  label: string;
  help: string;
  /** The button, such as "Join". */
  go: string;
  /** The longest it can be, unless it's a person's name. */
  most?: number;
  /** What it is now. */
  now?: string;
  send: (name: string) => Promise<Answer<T>>;
  onDone: (value: T, name: string) => void;
  /** Anything else to ask, under the name. */
  children?: ReactNode;
}

/** Asks what someone wants to be called in a space, to join it or to change it, or what to call something in it. */
export function NameForm<T>(props: NameFormProps<T>) {
  const { label, help, go, most, now = "", send, onDone, children } = props;
  const { t } = useTranslation();
  const id = useId();
  const [name, setName] = useState(now);
  const [problem, setProblem] = useState<{ why: SpaceRefused; name: string }>();
  const [sending, setSending] = useState(false);

  const submit = async () => {
    if (sending) return;
    const called = name.trim();
    if (!called) {
      setProblem({ why: "bad-name", name: called });
      return;
    }
    setProblem(undefined);
    setSending(true);
    const answer = await send(called);
    setSending(false);
    if (answer.ok) onDone(answer.value, called);
    else setProblem({ why: answer.reason, name: called });
  };
  return (
    <>
      <form
        className="board__start"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          void submit();
        }}
      >
        <NameField
          label={label}
          help={help}
          value={name}
          most={most ?? MOST_IN_A_NAME}
          autoComplete={most ? "off" : "nickname"}
          problem={isAboutName(problem?.why) ? `${id}-problem` : undefined}
          onChange={setName}
        />
        {children}
        {problem ? (
          <p id={`${id}-problem`} role="alert" className="board__problem">
            {t(`spaces.problem.${problem.why}`)}
          </p>
        ) : null}
        <div className="board__buttons">
          <Button type="submit" variant="primary" aria-disabled={sending}>
            {go}
          </Button>
        </div>
      </form>
      {/* A form of its own, so it can't be inside the other. */}
      {problem && !most && reviewed.includes(problem.why) ? (
        <NameReview key={problem.name} part="name" text={problem.name} />
      ) : null}
    </>
  );
}
