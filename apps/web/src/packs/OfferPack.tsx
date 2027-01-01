import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Packs } from "./api";
import type { PackReport } from "./generated/protocol";
import { nameIn, PackFound } from "./PackFound";

/** A pack's file, and what checking it found. */
export interface Looked {
  file: File;
  report: PackReport;
}

interface OfferPackProps<Reason> {
  looked: Looked;
  packs: Packs<Reason>;
  /** Whether it's for one space, and not the whole instance. */
  inSpace: boolean;
  /** Says why the server wouldn't. */
  explain: (reason: Reason) => string;
  /** It's been added, or an operator has been asked for it. */
  onInstalled: (name: string, waits: boolean) => void;
}

/** Shows what was found in a pack, and installs it once whoever chose it agrees. */
export function OfferPack<Reason extends string>({
  looked: { file, report },
  packs,
  inSpace,
  explain,
  onInstalled,
}: OfferPackProps<Reason>) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [installing, setInstalling] = useState(false);
  const [agreed, setAgreed] = useState(false);
  const [problem, setProblem] = useState<{ why: Reason } | "agree">();
  const found = useRef<HTMLHeadingElement>(null);
  const { pack, refused, waits } = report;
  const name = nameIn(report, i18n.language);

  // What was found is news, and it's further down the page than what was pressed.
  useEffect(() => found.current?.focus(), []);

  const install = async () => {
    if (!pack || installing) return;
    if (!agreed) {
      setProblem("agree");
      return;
    }
    setProblem(undefined);
    setInstalling(true);
    const answer = await packs.install(pack.fingerprint, file);
    setInstalling(false);
    if (answer.ok) onInstalled(name, waits);
    else setProblem({ why: answer.reason });
  };

  return (
    <>
      <h3 ref={found} tabIndex={-1} className="hf-subheading">
        {pack ? name : t("packs.cantRead", { file: file.name })}
      </h3>
      <PackFound report={report} inSpace={inSpace} />
      {pack && !refused ? (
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
      ) : null}
      <p role="status">{installing ? t(waits ? "packs.sending" : "packs.installing") : null}</p>
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {problem === "agree" ? t("packs.agreeFirst") : explain(problem.why)}
        </p>
      ) : null}
      {pack && !refused ? (
        <div className="board__buttons">
          <Button variant="primary" aria-disabled={installing} onClick={() => void install()}>
            {t(waits ? "packs.want" : "packs.install", { name })}
          </Button>
        </div>
      ) : null}
    </>
  );
}
