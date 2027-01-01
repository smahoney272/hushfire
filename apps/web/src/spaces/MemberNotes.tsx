import { Button } from "@hushfire/ui";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useWhen } from "../shared/useWhen";
import { addNote, fetchNotes, removeNote } from "./api";
import type { MemberNote, SpaceRefused } from "./generated/protocol";

/** The most characters in one. */
const MOST = 500;

interface MemberNotesProps {
  /** Where the server has the space. */
  at: string;
  member: string;
  name: string;
}

/** What the space's moderators noted about a member, for each other (ADR 0181). The member is never told. */
export function MemberNotes(props: MemberNotesProps) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return (
    <details className="spaces__manage" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>{t("spaces.notes.title", { name: props.name })}</summary>
      {/* There's one for every member, so nothing is asked for until it's wanted. */}
      {open ? <Notes {...props} /> : null}
    </details>
  );
}

function Notes({ at, member, name }: MemberNotesProps) {
  const { t } = useTranslation();
  const id = useId();
  const when = useWhen();
  const field = useRef<HTMLTextAreaElement>(null);
  const [notes, setNotes] = useState<MemberNote[]>();
  const [words, setWords] = useState("");
  const [problem, setProblem] = useState<SpaceRefused>();
  const [said, setSaid] = useState("");
  const [busy, setBusy] = useState(false);

  const load = useCallback(
    () =>
      fetchNotes(at, member).then((answer) => {
        if (answer.ok) setNotes(answer.value);
        else setProblem(answer.reason);
      }),
    [at, member],
  );
  useEffect(() => {
    void load();
  }, [load]);

  const change = async (asked: ReturnType<typeof addNote>, done: string) => {
    setBusy(true);
    setSaid("");
    const answer = await asked;
    setProblem(answer.ok ? undefined : answer.reason);
    if (answer.ok) {
      await load();
      setSaid(done);
    }
    setBusy(false);
    return answer.ok;
  };
  const wrong = problem === "bad-member-note";
  return (
    <>
      <p className="hf-small board__muted">{t("spaces.notes.who", { name })}</p>
      {notes?.length === 0 ? <p>{t("spaces.notes.none")}</p> : null}
      {notes && notes.length > 0 ? (
        <ul className="spaces__list">
          {notes.map((note) => (
            <li key={note.id}>
              <p className="spaces__note">{note.words}</p>
              <p className="hf-small board__muted">
                {note.by === null
                  ? t("spaces.notes.bySomeone", { when: when(note.at) })
                  : t("spaces.notes.by", { name: note.by, when: when(note.at) })}
              </p>
              <div className="board__buttons">
                <Button
                  aria-label={t("spaces.notes.removeOne", { words: note.words })}
                  onClick={() => {
                    if (busy) return;
                    void change(removeNote(at, note.id), t("spaces.notes.removed")).then((gone) => {
                      // The button they pressed is gone.
                      if (gone) field.current?.focus();
                    });
                  }}
                >
                  {t("spaces.notes.remove")}
                </Button>
              </div>
            </li>
          ))}
        </ul>
      ) : null}
      <form
        className="board__start"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          if (busy) return;
          if (words.trim() === "") {
            setProblem("bad-member-note");
            return;
          }
          void change(addNote(at, member, words), t("spaces.notes.added")).then((added) => {
            if (added) setWords("");
          });
        }}
      >
        <div className="board__field">
          <label htmlFor={`${id}-words`}>{t("spaces.notes.label")}</label>
          <p id={`${id}-help`} className="hf-small board__muted">
            {t("spaces.notes.help", { count: MOST })}
          </p>
          <textarea
            ref={field}
            id={`${id}-words`}
            rows={3}
            maxLength={MOST}
            value={words}
            aria-describedby={wrong ? `${id}-help ${id}-problem` : `${id}-help`}
            aria-invalid={wrong || undefined}
            onChange={(event) => setWords(event.target.value)}
          />
        </div>
        {problem ? (
          <p id={`${id}-problem`} role="alert" className="board__problem">
            {t(`spaces.problem.${problem}`)}
          </p>
        ) : null}
        <p role="status" className="hf-small">
          {said}
        </p>
        <div className="board__buttons">
          <Button type="submit" aria-disabled={busy}>
            {t("spaces.notes.go")}
          </Button>
        </div>
      </form>
    </>
  );
}
