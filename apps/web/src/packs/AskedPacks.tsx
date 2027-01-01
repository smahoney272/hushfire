import { Button } from "@hushfire/ui";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { ConsoleRefused } from "../console/generated/protocol";
import { answerAsked, fetchAsked } from "./api";
import type { PackWaiting } from "./generated/protocol";
import { nameIn, PackFound } from "./PackFound";

/** The most characters in why not. */
const MOST = 500;

/** The packs spaces ask for, and those they ask to have offered to everyone, for an operator to decide on. */
export function AskedPacks({ onInstalled }: { onInstalled: () => void }) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [asked, setAsked] = useState<PackWaiting[]>([]);
  const [done, setDone] = useState("");
  const heading = useRef<HTMLHeadingElement>(null);
  const look = useCallback(async () => {
    const answer = await fetchAsked();
    if (answer.ok) setAsked(answer.value);
  }, []);
  useEffect(() => {
    let live = true;
    void fetchAsked().then((answer) => {
      if (live && answer.ok) setAsked(answer.value);
    });
    return () => {
      live = false;
    };
  }, []);

  if (asked.length === 0 && done === "") return null;
  return (
    <section aria-labelledby={`${id}-asked`} className="console__part">
      <h2 id={`${id}-asked`} ref={heading} tabIndex={-1} className="hf-heading">
        {t("packs.asked.title")}
      </h2>
      <p role="status">{done}</p>
      {asked.length === 0 ? <p>{t("packs.asked.none")}</p> : null}
      <ul className="console__list">
        {asked.map((waiting) => {
          const name = nameIn(waiting.report, i18n.language);
          return (
            <Asked
              key={`${waiting.space} ${waiting.report.pack?.fingerprint ?? ""}`}
              waiting={waiting}
              name={name}
              onDone={(installed) => {
                const added = waiting.everyone ? "packs.asked.installed" : "packs.asked.given";
                setDone(t(installed ? added : "packs.asked.told", { name }));
                void look();
                if (installed) onInstalled();
                // What they pressed is gone.
                heading.current?.focus();
              }}
            />
          );
        })}
      </ul>
    </section>
  );
}

interface AskedProps {
  waiting: PackWaiting;
  name: string;
  onDone: (installed: boolean) => void;
}

function Asked({ waiting, name, onDone }: AskedProps) {
  const { space, space_name, everyone, asked, report } = waiting;
  const { t, i18n } = useTranslation();
  const id = useId();
  const [agreed, setAgreed] = useState(false);
  const [refusing, setRefusing] = useState(false);
  const [because, setBecause] = useState("");
  const [problem, setProblem] = useState<ConsoleRefused | "agree">();
  const busy = useRef(false);
  const since = new Intl.DateTimeFormat(i18n.language, { dateStyle: "long" }).format(asked * 1000);

  const answer = async (refuse: string | null) => {
    if (busy.current) return;
    if (refuse === null && !agreed) {
      setProblem("agree");
      return;
    }
    busy.current = true;
    setProblem(undefined);
    const fingerprint = report.pack?.fingerprint ?? "";
    const answered = await answerAsked({ space, fingerprint, everyone, refuse });
    busy.current = false;
    if (answered.ok) onDone(refuse === null);
    else setProblem(answered.reason);
  };

  return (
    <li>
      <h3 className="hf-subheading">{name}</h3>
      <p>{t(everyone ? "packs.asked.from" : "packs.asked.fromOne", { name: space_name, since })}</p>
      <PackFound report={report} inSpace={false} />
      {report.refused || refusing ? null : (
        <label className="board__check">
          <input
            type="checkbox"
            checked={agreed}
            aria-invalid={problem === "agree"}
            aria-describedby={problem ? `${id}-problem` : undefined}
            onChange={(event) => {
              setAgreed(event.target.checked);
              setProblem(undefined);
            }}
          />
          {t("packs.agree")}
        </label>
      )}
      {refusing ? (
        <div className="board__field">
          <label htmlFor={`${id}-because`}>{t("packs.asked.because")}</label>
          <p id={`${id}-help`} className="hf-small board__muted">
            {t(everyone ? "packs.asked.becauseHelp" : "packs.asked.becauseHelpOne")}
          </p>
          <textarea
            id={`${id}-because`}
            rows={3}
            maxLength={MOST}
            required
            value={because}
            aria-invalid={problem === "no-reason"}
            aria-describedby={`${id}-help${problem ? ` ${id}-problem` : ""}`}
            onChange={(event) => setBecause(event.target.value)}
          />
        </div>
      ) : null}
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {problem === "agree" ? t("packs.agreeFirst") : t(`console.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        {refusing ? (
          <>
            <Button variant="primary" onClick={() => void answer(because)}>
              {t("packs.asked.say")}
            </Button>
            <Button
              onClick={() => {
                setRefusing(false);
                setProblem(undefined);
              }}
            >
              {t("packs.asked.back")}
            </Button>
          </>
        ) : (
          <>
            {report.refused ? null : (
              <Button variant="primary" onClick={() => void answer(null)}>
                {everyone
                  ? t("packs.asked.install", { name })
                  : t("packs.asked.give", { name, to: space_name })}
              </Button>
            )}
            <Button
              onClick={() => {
                setRefusing(true);
                setProblem(undefined);
              }}
            >
              {t("packs.asked.refuse", { name })}
            </Button>
          </>
        )}
      </div>
    </li>
  );
}
