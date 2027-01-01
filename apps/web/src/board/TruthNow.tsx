import type { FactValue, Narrator } from "@hushfire/engine";
import { useTranslation } from "react-i18next";
import { useToldTruth } from "./useToldTruth";
import type { TableWords } from "./words";

/** Someone's true role and side, in words. */
export const trueNames = (facts: readonly FactValue[], { wording }: TableWords): string[] =>
  (["role", "team"] as const).flatMap((fact) => {
    const value = facts.find((one) => one.fact === fact)?.value;
    return typeof value === "object" && "name" in value ? [wording.name(fact, value.name)] : [];
  });

/** The whole truth, for someone who's shown it but doesn't run the game: who's what, and what each has been told. */
export function TruthNow({ narrator, words }: { narrator: Narrator; words: TableWords }) {
  const { t } = useTranslation();
  const told = useToldTruth(words);
  return (
    <details className="board__more" open>
      <summary>{t("board.truth.title")}</summary>
      <ul className="reveal__seats">
        {narrator.seats.map(({ seat, facts, told: all }) => (
          <li key={seat} className="reveal__seat">
            <h3 className="reveal__name">{words.seatName(seat)}</h3>
            <p>{words.wording.list(trueNames(facts, words))}</p>
            {all.length > 0 ? (
              <ol className="reveal__story">
                {all.map((one, i) => (
                  <li key={i}>{told(seat, one)}</li>
                ))}
              </ol>
            ) : null}
          </li>
        ))}
      </ul>
    </details>
  );
}
