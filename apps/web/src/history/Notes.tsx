import { Button, useAnnounce } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { ReportThing } from "../report/ReportThing";
import { sendNoteReport } from "../report/api";
import type { Answer } from "../spaces/api";
import type { RecapNote, SpaceRefused } from "../spaces/generated/protocol";

/** The longest note, in characters. The server counts them again. */
const most = 1000;

interface NotesProps {
  notes: readonly RecapNote[];
  /** Writes theirs, or takes it out if it's empty. It's only given to whoever ran the game. */
  onWrite?: ((words: string) => Promise<Answer<null>>) | undefined;
}

/** What the game's Narrators wrote about it since, and writing one (ADR 0156). */
export function Notes({ notes, onWrite }: NotesProps) {
  const { t } = useTranslation();
  if (notes.length === 0 && !onWrite) return null;
  const mine = notes.find((note) => note.mine);
  return (
    <section className="spaces__part" aria-labelledby="recap-notes">
      <h2 id="recap-notes" className="hf-heading">
        {t("recap.notes.title")}
      </h2>
      {notes.map(({ id, words, mine: own, hidden }) => (
        <div key={id} className="history__narrow">
          <p className="history__note">{words}</p>
          {hidden ? <p className="hf-small">{t("recap.notes.hidden")}</p> : null}
          {own ? null : (
            <ReportThing
              title={t("recap.notes.report")}
              lead={t("recap.notes.reportLead")}
              send={(category, said) => sendNoteReport(id, { category, words: said })}
            />
          )}
        </div>
      ))}
      {onWrite && !mine?.hidden ? (
        <WriteNote key={mine?.words} now={mine?.words ?? ""} onWrite={onWrite} />
      ) : null}
    </section>
  );
}

function WriteNote({
  now,
  onWrite,
}: {
  now: string;
  onWrite: (words: string) => Promise<Answer<null>>;
}) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const id = useId();
  const [words, setWords] = useState(now);
  const [problem, setProblem] = useState<SpaceRefused>();
  const write = async (said: string) => {
    const answer = await onWrite(said);
    setProblem(answer.ok ? undefined : answer.reason);
    if (answer.ok) announce(t(said === "" ? "recap.notes.removed" : "recap.notes.saved"));
  };
  return (
    <form
      className="board__field history__narrow"
      onSubmit={(event) => {
        event.preventDefault();
        if (words.trim() !== "" || now !== "") void write(words.trim());
      }}
    >
      <label htmlFor={id}>{t(now === "" ? "recap.notes.write" : "recap.notes.change")}</label>
      <p id={`${id}-help`} className="hf-small board__muted">
        {t("recap.notes.help")}
      </p>
      <textarea
        id={id}
        rows={4}
        value={words}
        maxLength={most}
        aria-describedby={problem ? `${id}-problem ${id}-help` : `${id}-help`}
        aria-invalid={problem !== undefined}
        onChange={(event) => setWords(event.target.value)}
      />
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit">{t("recap.notes.save")}</Button>
        {now === "" ? null : (
          <Button onClick={() => void write("")}>{t("recap.notes.remove")}</Button>
        )}
      </div>
    </form>
  );
}
