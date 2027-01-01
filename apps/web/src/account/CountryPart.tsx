import { Button, useAnnounce } from "@hushfire/ui";
import { useId, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { countriesIn } from "../shared/countries";
import { useAccount } from "./AccountProvider";
import { chooseCountry } from "./api";
import type { CountryKept } from "./generated/protocol";
import { problemOf, type Problem } from "./problem";
import { ProblemText } from "./ProblemText";

/** The rough country an account has, for its owner to put right (ADR 0175). Nobody else is told it. */
export function CountryPart({ kept }: { kept: CountryKept }) {
  const { t, i18n } = useTranslation();
  const announce = useAnnounce();
  const { signedIn } = useAccount();
  const id = useId();
  const [chosen, setChosen] = useState(kept.code ?? "");
  const [problem, setProblem] = useState<Problem | null>(null);
  const all = useMemo(() => countriesIn(i18n.language), [i18n.language]);

  const save = async () => {
    const answer = await chooseCountry(chosen === "" ? null : chosen);
    if (!answer.ok) {
      setProblem(problemOf(answer));
      return;
    }
    setProblem(null);
    signedIn(answer.value);
    announce(t("account.country.saved"));
  };

  return (
    <section className="account__section hf-paper" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-subheading">
        {t("account.country.title")}
      </h2>
      <p id={`${id}-help`}>{t("account.country.lead")}</p>
      <form
        className="board__start"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <div className="board__field">
          <label htmlFor={`${id}-country`}>{t("account.country.label")}</label>
          <select
            id={`${id}-country`}
            value={chosen}
            autoComplete="country"
            aria-describedby={`${id}-help`}
            onChange={(event) => setChosen(event.target.value)}
          >
            <option value="">{t("account.country.none")}</option>
            {all.map(({ code, name }) => (
              <option key={code} value={code}>
                {name}
              </option>
            ))}
          </select>
        </div>
        <ProblemText id={`${id}-problem`} problem={problem} />
        <div className="board__buttons">
          <Button type="submit">{t("account.country.save")}</Button>
        </div>
      </form>
    </section>
  );
}
