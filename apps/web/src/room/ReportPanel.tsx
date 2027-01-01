import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Category, Reported } from "./generated/protocol";
import { BlockPerson, type Blocking } from "./BlockPerson";
import { captionsOf, type Captioned } from "./voice/captions";
import { ReportForm, type Reporting } from "../report/ReportForm";

/** What can be wrong in a room, in the order it's offered. */
export const categories: readonly Category[] = [
  "abuse",
  "identity-harassment",
  "threats",
  "child-safety",
  "underage",
  "cheating",
  "spam",
  "intimate-images",
  "other",
];

/** Someone who can be reported, and what they're called. */
export interface Reportable {
  about: Reported;
  name: string;
}

interface ReportPanelProps {
  people: Reportable[];
  /** Whom they chose to report, if they started from a name. */
  about: Reported | undefined;
  send: (
    about: Reported,
    category: Category,
    words: string,
    captions?: Captioned[],
  ) => Promise<Reporting>;
  /** The captions this person was sent lately. */
  captions?: readonly Captioned[] | undefined;
  /** Blocks someone, where there are accounts to block. */
  block?: ((about: Reported) => Promise<Blocking>) | undefined;
  /** Whether the room has voice. */
  voice?: boolean | undefined;
  onClose: () => void;
  /** A way out of the room, offered once it's sent. */
  leave: ReactNode;
}

/**
 * Reporting someone without leaving the game, which stays on the screen above. Nobody else is
 * told, so nothing here is announced to anyone but the reporter.
 */
export function ReportPanel({
  people,
  about,
  send,
  captions,
  block,
  voice,
  onClose,
  leave,
}: ReportPanelProps) {
  const { t } = useTranslation();
  const id = useId();
  const title = useRef<HTMLHeadingElement>(null);
  const [chosen, setChosen] = useState(about ? JSON.stringify(about) : "");
  const [missing, setMissing] = useState(false);
  const [shows, setShows] = useState(false);
  useEffect(() => title.current?.focus(), []);

  // Whoever they chose may have left, or been given a seat, since.
  const whom = people.find((p) => JSON.stringify(p.about) === chosen);
  const theirs = whom ? captionsOf(captions, whom.about) : [];
  return (
    <section className="board__section room__keep" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} ref={title} tabIndex={-1} className="hf-subheading">
        {t("report.room.title")}
      </h2>
      <p>{t("report.room.lead")}</p>
      {voice ? <p>{t("report.room.voice")}</p> : null}
      <ReportForm
        categories={categories}
        most={1000}
        needsWords={false}
        send={async (category, words) => {
          setMissing(!whom);
          if (!whom) return { refused: "not-here" };
          return shows && theirs.length > 0
            ? send(whom.about, category, words, theirs)
            : send(whom.about, category, words);
        }}
        before={
          <div className="board__field">
            <label htmlFor={`${id}-whom`}>{t("report.room.whom")}</label>
            <select
              id={`${id}-whom`}
              value={whom ? chosen : ""}
              required
              aria-invalid={missing && !whom}
              onChange={(event) => setChosen(event.target.value)}
            >
              <option value="">{t("report.room.choose")}</option>
              {people.map(({ about: value, name }) => (
                <option key={JSON.stringify(value)} value={JSON.stringify(value)}>
                  {name}
                </option>
              ))}
            </select>
            {whom && theirs.length > 0 ? (
              <>
                <label className="board__check">
                  <input
                    type="checkbox"
                    checked={shows}
                    onChange={({ target }) => setShows(target.checked)}
                  />
                  {t("report.room.captions", { name: whom.name })}
                </label>
                <details className="board__more">
                  <summary>{t("report.room.captionsRead")}</summary>
                  <ol>
                    {theirs.map(({ phrase, words, proof }) => (
                      <li key={`${phrase}-${proof?.at}`}>{words}</li>
                    ))}
                  </ol>
                </details>
              </>
            ) : null}
          </div>
        }
        buttons={<Button onClick={onClose}>{t("report.room.cancel")}</Button>}
      >
        <p>{t("report.room.after")}</p>
        <div className="board__buttons">
          <Button variant="primary" onClick={onClose}>
            {t("report.room.done")}
          </Button>
          {leave}
        </div>
      </ReportForm>
      {block && whom ? (
        <BlockPerson key={chosen} name={whom.name} voice={voice} block={() => block(whom.about)} />
      ) : null}
    </section>
  );
}
