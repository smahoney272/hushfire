import { Button } from "@hushfire/ui";
import { useId, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Offered } from "../account/useOffered";
import { NameReview } from "../report/NameReview";
import { UsualPronouns } from "../shared/UsualPronouns";
import type { Introduction, JoinError } from "./generated/protocol";

/** Which field a refusal is about. The others are about the room. */
const fields: Partial<Record<JoinError, "name" | "pronouns">> = {
  "bad-name": "name",
  "name-taken": "name",
  "name-in-space": "name",
  "name-blocked": "name",
  impersonates: "name",
  "name-changed": "name",
  "pronouns-blocked": "pronouns",
};

/** The refusals the name check makes, which a moderator can look at again. */
const reviewed: readonly JoinError[] = ["name-blocked", "pronouns-blocked", "impersonates"];

interface IntroductionFormProps<T> {
  /** The button, such as "Join". */
  go: string;
  /** What they're called here already, if they are. */
  called?: string | undefined;
  /** What to start with otherwise, from their profile. */
  offered?: Offered;
  send: (who: Introduction) => Promise<{ joined: T } | { refused: JoinError }>;
  onJoined: (joined: T, name: string) => void;
  /** Takes a refusal this form shouldn't show itself. Returns whether it did. */
  onRefused?: (reason: JoinError) => boolean;
  /** Whether they'll only watch, so players aren't told their name. */
  watches?: boolean;
  /** Why it can't be sent as it is, from what else is asked. */
  blocked?: string | undefined;
  /** More to ask, after the name. */
  children?: ReactNode;
}

/** Asks what to call someone, to open or join a room, or because a moderator took their name. */
export function IntroductionForm<T>({
  go,
  called: known,
  offered,
  send,
  onJoined,
  onRefused,
  watches = false,
  blocked,
  children,
}: IntroductionFormProps<T>) {
  const { t } = useTranslation();
  const id = useId();
  // Until they write something, it's what their profile says, which can arrive after the form does.
  const [ownName, setName] = useState<string>();
  const [ownPronouns, setPronouns] = useState<string>();
  const name = ownName ?? known ?? offered?.name ?? "";
  const pronouns = ownPronouns ?? offered?.pronouns ?? "";
  const [problem, setProblem] = useState<{ why: JoinError; who: Introduction }>();
  const [sending, setSending] = useState(false);
  const [stopped, setStopped] = useState(false);

  const submit = async () => {
    if (sending) return;
    const called = name.trim();
    const given = pronouns.trim();
    const who = { name: called, ...(given ? { pronouns: given } : {}) };
    if (!called) {
      setProblem({ why: "bad-name", who });
      return;
    }
    setProblem(undefined);
    setStopped(blocked !== undefined);
    if (blocked !== undefined) return;
    setSending(true);
    const outcome = await send(who);
    setSending(false);
    if ("joined" in outcome) onJoined(outcome.joined, called);
    else if (!onRefused?.(outcome.refused)) setProblem({ why: outcome.refused, who });
  };

  const field = problem && fields[problem.why];
  const refused = field && problem.who[field];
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
        <div className="board__field">
          <label htmlFor={`${id}-name`}>{t("room.form.name")}</label>
          <p id={`${id}-help`} className="hf-small board__muted">
            {t(watches ? "room.watch.join.name" : "room.form.help")}
          </p>
          <input
            id={`${id}-name`}
            value={name}
            autoComplete="nickname"
            maxLength={24}
            required
            aria-describedby={`${id}-help${field === "name" ? ` ${id}-problem` : ""}`}
            aria-invalid={field === "name"}
            onChange={(event) => setName(event.target.value)}
          />
        </div>
        <div className="board__field">
          <label htmlFor={`${id}-pronouns`}>{t("room.form.pronouns")}</label>
          <input
            id={`${id}-pronouns`}
            value={pronouns}
            list={`${id}-usual`}
            autoComplete="off"
            maxLength={24}
            aria-describedby={field === "pronouns" ? `${id}-problem` : undefined}
            aria-invalid={field === "pronouns"}
            onChange={(event) => setPronouns(event.target.value)}
          />
          <UsualPronouns id={`${id}-usual`} />
        </div>
        {children}
        {problem ? (
          <p id={`${id}-problem`} role="alert" className="board__problem">
            {watches && problem.why === "already-here"
              ? t("room.watch.join.alreadyHere")
              : t(`room.refused.${problem.why}`)}
          </p>
        ) : null}
        {stopped && blocked !== undefined ? (
          <p role="alert" className="board__problem">
            {blocked}
          </p>
        ) : null}
        <div className="board__buttons">
          <Button type="submit" variant="primary">
            {go}
          </Button>
        </div>
      </form>
      {/* A form of its own, so it can't be inside the other. */}
      {field && refused && reviewed.includes(problem.why) ? (
        <NameReview key={`${field} ${refused}`} part={field} text={refused} />
      ) : null}
    </>
  );
}
