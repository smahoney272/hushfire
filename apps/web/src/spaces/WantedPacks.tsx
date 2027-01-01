import { Button } from "@hushfire/ui";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchWanted, stopWanting, type Answer } from "../packs/api";
import type { PackRequest } from "../packs/generated/protocol";
import { nameIn } from "../packs/PackFound";
import type { SpaceRefused } from "./generated/protocol";

interface WantedPacksProps {
  /** Where the server has the space. */
  at: string;
  /** How many times they've asked since the screen opened. A change has the list looked up again. */
  asked: number;
}

/** The packs with scripts a space has asked an operator for, and what they said. */
export function WantedPacks({ at, asked }: WantedPacksProps) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [wanted, setWanted] = useState<PackRequest[]>([]);
  const [done, setDone] = useState("");
  const [problem, setProblem] = useState<SpaceRefused>();
  const busy = useRef(false);
  const heading = useRef<HTMLHeadingElement>(null);
  const take = useCallback((answer: Answer<PackRequest[], SpaceRefused>) => {
    if (answer.ok) setWanted(answer.value);
  }, []);
  useEffect(() => {
    let live = true;
    void fetchWanted(at).then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [at, asked, take]);

  const stop = async (pack: string, name: string) => {
    if (busy.current) return;
    busy.current = true;
    const answer = await stopWanting(at, pack);
    setProblem(answer.ok ? undefined : answer.reason);
    if (answer.ok) {
      setDone(t("packs.wanted.stopped", { name }));
      take(await fetchWanted(at));
      // The button they pressed is gone.
      heading.current?.focus();
    }
    busy.current = false;
  };

  if (wanted.length === 0 && done === "") return null;
  return (
    <section aria-labelledby={`${id}-wanted`} className="console__part">
      <h2 id={`${id}-wanted`} ref={heading} tabIndex={-1} className="hf-heading">
        {t("packs.wanted.title")}
      </h2>
      <p role="status">{done}</p>
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      <ul className="console__list">
        {wanted.map(({ report, asked: said }) => {
          const name = nameIn(report, i18n.language);
          const { id: pack = "", version = "" } = report.pack ?? {};
          const refused = said.at === "refused";
          return (
            <li key={pack}>
              <h3 className="hf-subheading">{name}</h3>
              <p>
                {refused
                  ? t("packs.wanted.refused", { version, because: said.because })
                  : t("packs.wanted.waiting", { version })}
              </p>
              <div className="board__buttons">
                <Button onClick={() => void stop(pack, name)}>
                  {t(refused ? "packs.wanted.clear" : "packs.wanted.stop", { name })}
                </Button>
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
