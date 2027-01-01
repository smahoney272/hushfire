import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Packs } from "./api";
import { OfferPack, type Looked } from "./OfferPack";

interface AddPackProps<Reason> {
  packs: Packs<Reason>;
  /** Whether it's for one space, and not the whole instance. */
  inSpace: boolean;
  /** Says why the server wouldn't. */
  explain: (reason: Reason) => string;
  onInstalled: (name: string, waits: boolean) => void;
}

/** Checks a pack from a file, and offers it. */
export function AddPack<Reason extends string>({
  packs,
  inSpace,
  explain,
  onInstalled,
}: AddPackProps<Reason>) {
  const { t } = useTranslation();
  const id = useId();
  const [checking, setChecking] = useState(false);
  const [looked, setLooked] = useState<Looked>();
  const [problem, setProblem] = useState<Reason>();
  const input = useRef<HTMLInputElement>(null);

  const look = async (file: File) => {
    setProblem(undefined);
    setLooked(undefined);
    setChecking(true);
    const answer = await packs.check(file);
    setChecking(false);
    if (answer.ok) setLooked({ file, report: answer.value });
    else setProblem(answer.reason);
    // So choosing the same file again, once it's fixed, checks it again.
    if (input.current) input.current.value = "";
  };

  return (
    <section aria-labelledby={`${id}-add`} className="console__part">
      <h2 id={`${id}-add`} className="hf-heading">
        {t("packs.add")}
      </h2>
      <div className="board__field">
        <label htmlFor={`${id}-file`}>{t("packs.file")}</label>
        <p id={`${id}-help`} className="hf-small board__muted">
          {t("packs.fileHelp")}
        </p>
        <input
          id={`${id}-file`}
          ref={input}
          type="file"
          accept=".zip,application/zip"
          disabled={checking}
          aria-describedby={`${id}-help`}
          onChange={(event) => {
            const file = event.target.files?.[0];
            if (file) void look(file);
          }}
        />
      </div>
      <p role="status">{checking ? t("packs.checking") : null}</p>
      {problem ? (
        <p role="alert" className="board__problem">
          {explain(problem)}
        </p>
      ) : null}
      {looked ? (
        <OfferPack
          looked={looked}
          packs={packs}
          inSpace={inSpace}
          explain={explain}
          onInstalled={(name, waits) => {
            setLooked(undefined);
            onInstalled(name, waits);
          }}
        />
      ) : null}
    </section>
  );
}
