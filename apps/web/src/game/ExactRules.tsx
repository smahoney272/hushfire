import type { Exact, ExactLine, Said } from "@hushfire/engine/board";
import { useTranslation } from "react-i18next";
import { termsIn, wordExact } from "./exact";
import type { Wording } from "./wording";
import "./exact.css";

interface AbilitiesProps {
  abilities: Exact[];
  wording: Wording;
}

interface ExactRulesProps extends AbilitiesProps {
  /** What they're the rules of, such as a role's name. */
  of: string;
  /** Shown from the start, for what has no words of its own. */
  open?: boolean;
}

/** Exactly what some abilities do, a tap away from the shorter words for them. */
export function ExactRules({ of, abilities, wording, open }: ExactRulesProps) {
  return (
    <details className="exact" open={open}>
      <ExactSummary of={of} />
      <Abilities abilities={abilities} wording={wording} />
    </details>
  );
}

/** What opens some exact rules. */
export function ExactSummary({ of }: { of: string }) {
  const { t } = useTranslation();
  return (
    <summary>
      {t("exactRules.show")}
      <span className="hf-visually-hidden">: {of}</span>
    </summary>
  );
}

/** What each ability does, line by line, and what the words with a meaning of their own mean. */
export function Abilities({ abilities, wording }: AbilitiesProps) {
  const { t, i18n } = useTranslation();
  const word = wordExact(t, wording, i18n.language);
  const terms = termsIn(abilities);
  return (
    <>
      {abilities.map(({ ability, lines }) => (
        <Lines key={ability} lines={lines} word={word} />
      ))}
      {terms.length > 0 ? (
        <details className="exact">
          <summary>{t("exactRules.meanings")}</summary>
          <dl className="exact__terms">
            {terms.map((term) => (
              <div key={term}>
                <dt>{t(`exactRules.terms.${term}.name`)}</dt>
                <dd>{t(`exactRules.terms.${term}.means`)}</dd>
              </div>
            ))}
          </dl>
        </details>
      ) : null}
    </>
  );
}

/** Lines in the order they happen, with the steps each leads to under it. */
function Lines({ lines, word }: { lines: ExactLine[]; word: (said: Said) => string }) {
  return (
    <ol className="exact__lines">
      {lines.map(({ said, under }, at) => (
        <li key={at}>
          {word(said)}
          {under?.length ? <Lines lines={under} word={word} /> : null}
        </li>
      ))}
    </ol>
  );
}
