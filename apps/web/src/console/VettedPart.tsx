import { Button } from "@hushfire/ui";
import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { recordVetting } from "./api";
import type { VettedRow } from "./generated/protocol";

interface VettedPartProps {
  vetted: readonly VettedRow[];
  onChanged: () => Promise<void>;
}

/** The adults who've been vetted, and recording another. */
export function VettedPart({ vetted, onChanged }: VettedPartProps) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [who, setWho] = useState("");
  const [on, setOn] = useState("");
  const [problem, setProblem] = useState<string>();
  const [done, setDone] = useState("");
  const busy = useRef(false);
  const heading = useRef<HTMLHeadingElement>(null);

  /** Makes a change, and returns whether it was made. */
  const change = async (whom: string, date: string | null, said: string) => {
    if (busy.current) return false;
    busy.current = true;
    setProblem(undefined);
    setDone("");
    const answer = await recordVetting({ who: whom, checked_on: date });
    if (answer.ok) {
      await onChanged();
      setDone(said);
    } else if (answer.refusal.reason === "under-18") {
      setProblem(t("console.safeguarding.under18"));
    } else setProblem(t(`console.problem.${answer.refusal.reason}`));
    busy.current = false;
    return answer.ok;
  };
  const save = async () => {
    const whom = who.trim();
    if (!whom || !on) {
      setDone("");
      setProblem(t("console.safeguarding.empty"));
      return;
    }
    if (await change(whom, on, t("console.safeguarding.recorded", { who: whom }))) {
      setWho("");
      setOn("");
    }
  };
  const day = new Intl.DateTimeFormat(i18n.language, { dateStyle: "long", timeZone: "UTC" });

  return (
    <section aria-labelledby={`${id}-title`} className="console__part">
      <h2 id={`${id}-title`} ref={heading} tabIndex={-1} className="hf-heading">
        {t("console.safeguarding.vetted")}
      </h2>
      <p>{t("console.safeguarding.vettedLead")}</p>
      {vetted.length === 0 ? <p>{t("console.safeguarding.nobody")}</p> : null}
      <ul className="console__list console__members">
        {vetted.map(({ account, address, checked_on, in_team }) => {
          const name = address ?? account;
          return (
            <li key={account}>
              <span className="console__who">
                <strong>{address ?? t("console.team.noAddress", { account })}</strong>
                <span className="console__more">
                  {t("console.safeguarding.on", { when: day.format(new Date(checked_on)) })}
                  {in_team ? ` ${t("console.safeguarding.inTeam")}` : null}
                </span>
              </span>
              <Button
                aria-label={t("console.safeguarding.removeLabel", { who: name })}
                onClick={() => {
                  const said = t("console.safeguarding.removed", { who: name });
                  void change(account, null, said).then((gone) => {
                    // The button they pressed is gone.
                    if (gone) heading.current?.focus();
                  });
                }}
              >
                {t("console.team.remove")}
              </Button>
            </li>
          );
        })}
      </ul>
      <p role="status">{done}</p>
      <form
        className="board__start"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <h3 className="hf-subheading">{t("console.safeguarding.add")}</h3>
        <div className="board__field">
          <label htmlFor={`${id}-who`}>{t("console.team.who")}</label>
          <p id={`${id}-help`} className="hf-small board__muted">
            {t("console.team.whoHelp")}
          </p>
          <input
            id={`${id}-who`}
            type="text"
            autoComplete="off"
            autoCapitalize="none"
            spellCheck={false}
            required
            value={who}
            aria-describedby={`${id}-help`}
            onChange={(event) => setWho(event.target.value)}
          />
        </div>
        <div className="board__field">
          <label htmlFor={`${id}-on`}>{t("console.safeguarding.when")}</label>
          <p id={`${id}-on-help`} className="hf-small board__muted">
            {t("console.safeguarding.whenHelp")}
          </p>
          <input
            id={`${id}-on`}
            type="date"
            required
            value={on}
            aria-describedby={`${id}-on-help`}
            onChange={(event) => setOn(event.target.value)}
          />
        </div>
        {problem ? (
          <p role="alert" className="board__problem">
            {problem}
          </p>
        ) : null}
        <div className="board__buttons">
          <Button type="submit" variant="primary">
            {t("console.safeguarding.record")}
          </Button>
        </div>
      </form>
    </section>
  );
}
