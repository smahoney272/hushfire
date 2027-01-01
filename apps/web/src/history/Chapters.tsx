import { Button, useAnnounce } from "@hushfire/ui";
import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePhaseTime } from "../board/usePhaseTime";
import type { TableWords } from "../board/words";
import type { Answer } from "../spaces/api";
import type { Chapter } from "../spaces/generated/protocol";
import { chaptersFrom } from "./videoChapters";

interface ChaptersProps {
  onChapters: () => Promise<Answer<Chapter[]>>;
  words: TableWords;
}

/** Chapters for a video of a game, for someone who was in it (ADR 0167). */
export function Chapters({ onChapters, words }: ChaptersProps) {
  const { t } = useTranslation();
  const id = useId();
  const [chapters, setChapters] = useState<Chapter[]>();
  const [failed, setFailed] = useState(false);
  const make = () => {
    setFailed(false);
    void onChapters().then((found) => (found.ok ? setChapters(found.value) : setFailed(true)));
  };
  return (
    <section className="spaces__part" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-heading">
        {t("recap.chapters.title")}
      </h2>
      <p className="history__narrow">{t("recap.chapters.help")}</p>
      {chapters ? (
        <Made chapters={chapters} words={words} />
      ) : (
        <div className="board__buttons">
          <Button onClick={make}>{t("recap.chapters.make")}</Button>
        </div>
      )}
      {failed ? (
        <p role="alert" className="board__problem">
          {t("recap.chapters.failed")}
        </p>
      ) : null}
    </section>
  );
}

/** A time as a date field has it: this device's own time, to the second. */
function asField(seconds: number): string {
  const at = new Date(seconds * 1000);
  return new Date(at.getTime() - at.getTimezoneOffset() * 60_000).toISOString().slice(0, 19);
}

function Made({ chapters, words }: { chapters: readonly Chapter[]; words: TableWords }) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const id = useId();
  const field = useRef<HTMLTextAreaElement>(null);
  const time = usePhaseTime(words);
  const [began, setBegan] = useState(() => asField(chapters[0]?.at ?? 0));
  const [copied, setCopied] = useState<string>();
  const started = new Date(began).getTime() / 1000;
  const named = chapters.map(({ when, at }) => ({
    name: when ? time(when) : t("recap.chapters.reveal"),
    at,
  }));
  // The field is empty while someone's part way through typing a time.
  const list = Number.isNaN(started)
    ? ""
    : chaptersFrom(started, named, t("recap.chapters.before")).join("\n");
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(list);
      setCopied(list);
      announce(t("room.invite.copied"));
    } catch {
      field.current?.select();
    }
  };
  return (
    <>
      <div className="board__field history__narrow">
        <label htmlFor={`${id}-began`}>{t("recap.chapters.began")}</label>
        <input
          id={`${id}-began`}
          type="datetime-local"
          step={1}
          value={began}
          onChange={({ target }) => setBegan(target.value)}
        />
      </div>
      <div className="board__field history__narrow">
        <label htmlFor={`${id}-list`}>{t("recap.chapters.list")}</label>
        <textarea
          ref={field}
          id={`${id}-list`}
          readOnly
          rows={Math.min(12, chapters.length + 2)}
          value={list}
        />
      </div>
      <div className="board__buttons">
        <Button onClick={() => void copy()}>
          {t(copied === list ? "room.invite.copied" : "recap.chapters.copy")}
        </Button>
      </div>
    </>
  );
}
