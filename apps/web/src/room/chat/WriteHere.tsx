import { Button } from "@hushfire/ui";
import { useId, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SayRefused, SeatId } from "../generated/protocol";
import { MOST_LETTERS, type Saying } from "./chat";
import { mentioning, type Mentionable } from "./mentions";

/** Who someone has chosen to whisper to, or `null` for nobody yet. */
export type WhisperingTo = { seat: SeatId; name: string } | null;

interface WriteHereProps {
  /** What the channel is called. */
  channel: string;
  /** What they've written and not sent. */
  draft: string;
  onDraft: (words: string) => void;
  /** Nothing can be sent now. */
  offline: boolean;
  /** Who will read it. */
  help: string;
  people: Mentionable;
  /** The roles they can claim. */
  roles: string[];
  /** What a role is called. */
  roleName: (role: string) => string;
  /** Who it can be to, if it's a whisper. */
  neighbours?: { seat: SeatId; name: string }[] | undefined;
  /** Who they've chosen of those, if they have. */
  whispering?: WhisperingTo | undefined;
  onWhispering?: (to: WhisperingTo) => void;
  send: (words: string, claim: string | undefined, to: SeatId | undefined) => Promise<Saying>;
}

/** Writing in a channel. What isn't sent stays, to be changed or tried again. */
export function WriteHere(props: WriteHereProps) {
  const { channel, draft, onDraft, offline, help, people, roles, roleName } = props;
  const { neighbours, whispering, onWhispering, send } = props;
  const { t } = useTranslation();
  const id = useId();
  const field = useRef<HTMLTextAreaElement>(null);
  const whom = useRef<HTMLSelectElement>(null);
  const [sending, setSending] = useState(false);
  const [problem, setProblem] = useState<SayRefused | "nobody">();
  const [claim, setClaim] = useState("");
  // A game that ends takes its roles with it.
  const claimed = roles.includes(claim) ? claim : undefined;
  const only = neighbours?.length === 1 ? neighbours[0] : undefined;
  const [first] = useState(only);
  const chosen = whispering === undefined ? first : whispering;
  // When whoever they chose isn't next to them any more, or someone else has their seat, they choose
  // again, so that what was meant for one never goes to another.
  const to = neighbours?.find(
    ({ seat, name }) => seat === chosen?.seat && name === chosen.name,
  )?.seat;
  const [caret, setCaret] = useState(0);
  // Where to go on typing once a name has been put in.
  const next = useRef<number>(undefined);
  useLayoutEffect(() => {
    if (next.current === undefined) return;
    field.current?.focus();
    field.current?.setSelectionRange(next.current, next.current);
    next.current = undefined;
  }, [draft]);
  const offered = mentioning(draft, caret, people);
  const mention = (from: number, name: string) => {
    const before = `${draft.slice(0, from)}@${name} `;
    next.current = before.length;
    setCaret(before.length);
    // A space that's there already isn't doubled.
    onDraft(before + draft.slice(caret).replace(/^ /, ""));
  };
  const submit = async () => {
    if (sending || offline) return;
    if (draft.trim() === "" && claimed === undefined) {
      setProblem("no-words");
      return;
    }
    if (neighbours && to === undefined) {
      setProblem("nobody");
      whom.current?.focus();
      return;
    }
    setSending(true);
    const outcome = await send(draft, claimed, to);
    setSending(false);
    setProblem(outcome === "sent" ? undefined : outcome);
    if (outcome === "sent") {
      onDraft("");
      setClaim("");
    }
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
      {neighbours ? (
        <div className="chat__claiming">
          <label htmlFor={`${id}-to`}>{t("chat.whisper.to")}</label>
          <select
            ref={whom}
            id={`${id}-to`}
            value={to ?? ""}
            aria-invalid={problem === "nobody"}
            aria-describedby={problem === "nobody" ? `${id}-problem` : undefined}
            onChange={({ target }) => {
              onWhispering?.(neighbours.find(({ seat }) => String(seat) === target.value) ?? null);
              setProblem(undefined);
            }}
          >
            <option value="">{t("chat.whisper.choose")}</option>
            {neighbours.map(({ seat, name }) => (
              <option key={seat} value={seat}>
                {name}
              </option>
            ))}
          </select>
        </div>
      ) : null}
      <label htmlFor={`${id}-words`}>{t("chat.write", { channel })}</label>
      <p id={`${id}-help`} className="hf-small board__muted">
        {help}
      </p>
      <textarea
        ref={field}
        id={`${id}-words`}
        rows={2}
        maxLength={MOST_LETTERS}
        value={draft}
        aria-invalid={problem !== undefined && problem !== "nobody"}
        aria-describedby={problem ? `${id}-help ${id}-problem` : `${id}-help`}
        onChange={(event) => {
          setCaret(event.target.selectionStart);
          onDraft(event.target.value);
        }}
        onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
        onKeyDown={(event) => {
          // Shift starts a new line. While a word is being composed, Enter chooses it.
          if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
          event.preventDefault();
          void submit();
        }}
      />
      <p className="hf-visually-hidden" aria-live="polite">
        {offered ? t("chat.mention.found", { count: offered.names.length }) : null}
      </p>
      {offered ? (
        <div className="board__buttons" role="group" aria-label={t("chat.mention.title")}>
          {offered.names.map((name) => (
            <Button key={name} onClick={() => mention(offered.from, name)}>
              @{name}
            </Button>
          ))}
        </div>
      ) : null}
      {roles.length > 0 ? (
        <div className="chat__claiming">
          <label htmlFor={`${id}-claim`}>{t("chat.claim.title")}</label>
          <select
            id={`${id}-claim`}
            value={claimed ?? ""}
            aria-describedby={`${id}-claim-help`}
            onChange={(event) => setClaim(event.target.value)}
          >
            <option value="">{t("chat.claim.none")}</option>
            {roles.map((role) => (
              <option key={role} value={role}>
                {roleName(role)}
              </option>
            ))}
          </select>
          <p id={`${id}-claim-help`} className="hf-small board__muted">
            {t("chat.claim.help")}
          </p>
        </div>
      ) : null}
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`chat.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary" aria-disabled={sending || offline}>
          {t("chat.send")}
        </Button>
      </div>
    </form>
  );
}
