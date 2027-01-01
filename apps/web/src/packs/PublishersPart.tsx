import { Button } from "@hushfire/ui";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchPublishers, trustPublisher, type Answer } from "../console/api";
import type { PublisherRow } from "../console/generated/protocol";

/** The people whose packs don't wait for an operator, and trusting another. */
export function PublishersPart() {
  const { t } = useTranslation();
  const id = useId();
  const [trusted, setTrusted] = useState<PublisherRow[]>();
  const [who, setWho] = useState("");
  const [problem, setProblem] = useState<string>();
  const [done, setDone] = useState("");
  const busy = useRef(false);
  const heading = useRef<HTMLHeadingElement>(null);

  const take = useCallback(
    (answer: Answer<PublisherRow[]>) => {
      if (answer.ok) setTrusted(answer.value);
      else setProblem(t(`console.problem.${answer.refusal.reason}`));
    },
    [t],
  );
  useEffect(() => {
    let live = true;
    void fetchPublishers().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [take]);

  /** Makes a change, and returns whether it was made. */
  const change = async (whom: string, trust: boolean, said: string) => {
    if (busy.current) return false;
    busy.current = true;
    setProblem(undefined);
    setDone("");
    const answer = await trustPublisher({ who: whom, trusted: trust });
    if (answer.ok) {
      take(await fetchPublishers());
      setDone(said);
    } else setProblem(t(`console.problem.${answer.refusal.reason}`));
    busy.current = false;
    return answer.ok;
  };
  const save = async () => {
    const whom = who.trim();
    if (!whom) {
      setDone("");
      setProblem(t("console.team.empty"));
      return;
    }
    if (await change(whom, true, t("packs.publishers.trusted", { who: whom }))) setWho("");
  };

  return (
    <section aria-labelledby={`${id}-title`} className="console__part">
      <h2 id={`${id}-title`} ref={heading} tabIndex={-1} className="hf-heading">
        {t("packs.publishers.title")}
      </h2>
      <p>{t("packs.publishers.lead")}</p>
      {trusted?.length === 0 ? <p>{t("packs.publishers.nobody")}</p> : null}
      <ul className="console__list console__members">
        {trusted?.map(({ account, address }) => {
          const name = address ?? account;
          return (
            <li key={account}>
              <span className="console__who">
                <strong>{address ?? t("console.team.noAddress", { account })}</strong>
                {address ? (
                  <span className="console__more">{t("packs.publishers.id", { account })}</span>
                ) : null}
              </span>
              <Button
                aria-label={t("packs.publishers.stopNamed", { who: name })}
                onClick={() => {
                  const said = t("packs.publishers.stopped", { who: name });
                  void change(account, false, said).then((gone) => {
                    // The button they pressed is gone.
                    if (gone) heading.current?.focus();
                  });
                }}
              >
                {t("packs.publishers.stop")}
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
            aria-invalid={problem !== undefined}
            aria-describedby={`${id}-help${problem ? ` ${id}-problem` : ""}`}
            onChange={(event) => setWho(event.target.value)}
          />
        </div>
        {problem ? (
          <p id={`${id}-problem`} role="alert" className="board__problem">
            {problem}
          </p>
        ) : null}
        <div className="board__buttons">
          <Button type="submit">{t("packs.publishers.trust")}</Button>
        </div>
      </form>
    </section>
  );
}
