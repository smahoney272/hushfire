import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { meaning, type SettingName } from "../safety/words";
import { countriesIn, countryIn } from "../shared/countries";
import { usePageTitle } from "../shared/usePageTitle";
import { useStepFocus } from "../shared/useStepFocus";
import { changeCountry, fetchCountries, type Answer } from "./api";
import { ConfirmLooser } from "./ConfirmLooser";
import type { ConsoleCountries, ConsoleRefused, SafetySettings } from "./generated/protocol";
import { byCountry, longestWait, stricterIn, type CountrySetting } from "./options";
import { Problem } from "./Problem";
import { SettingField } from "./SettingField";
import "../board/board.css";
import "./console.css";

type Wrong = ConsoleRefused | "unchanged" | "wait";
type Step = { at: "list" } | { at: "country"; code: string } | { at: "looser"; code: string };

/** Where an operator chooses the countries whose people have stricter settings, one country at a time (ADR 0175). */
export function CountriesScreen() {
  const { t, i18n } = useTranslation();
  usePageTitle(t("console.countries.title"));
  const [stored, setStored] = useState<ConsoleCountries>();
  const [settings, setSettings] = useState<SafetySettings>();
  const [step, setStep] = useState<Step>({ at: "list" });
  const [loosens, setLoosens] = useState<SettingName[]>([]);
  const [problem, setProblem] = useState<Wrong>();
  const busy = useRef(false);
  const screen = useStepFocus<HTMLDivElement>(step.at);

  const take = useCallback((answer: Answer<ConsoleCountries>) => {
    if (answer.ok) setStored(answer.value);
    else setProblem(answer.refusal.reason);
  }, []);
  useEffect(() => {
    let live = true;
    void fetchCountries().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [take]);

  if (!stored) {
    return (
      <div className="board">
        <h1 className="hf-title">{t("console.countries.title")}</h1>
        {problem && problem !== "unchanged" && problem !== "wait" ? (
          <Problem
            reason={problem}
            onRetry={() => {
              setProblem(undefined);
              void fetchCountries().then(take);
            }}
          />
        ) : (
          <p role="status">{t("console.loading")}</p>
        )}
      </div>
    );
  }

  const open = (code: string) => {
    setSettings({ ...stored.settings, ...stored.countries[code] });
    setProblem(undefined);
    setStep({ at: "country", code });
  };
  if (step.at === "list" || !settings) {
    return (
      <div className="board" ref={screen}>
        <h1 className="hf-title">{t("console.countries.title")}</h1>
        <p>{t("console.countries.lead")}</p>
        <p>{t(stored.looks_up ? "console.countries.looksUp" : "console.countries.noLookUp")}</p>
        <Countries stored={stored} onOpen={open} />
        <p>
          <Link to="/console/safety" className="console__link">
            {t("console.countries.everyone")}
          </Link>
        </p>
      </div>
    );
  }

  const { code } = step;
  const name = countryIn(i18n.language, code);
  const before: SafetySettings = { ...stored.settings, ...stored.countries[code] };
  const save = async (loosen: boolean) => {
    if (busy.current) return;
    const wanted = stricterIn(stored.settings, settings);
    const same = JSON.stringify(stricterIn(stored.settings, before)) === JSON.stringify(wanted);
    const cant = settings.voice_wait <= longestWait ? (same ? "unchanged" : undefined) : "wait";
    if (cant) {
      setProblem(cant);
      return;
    }
    busy.current = true;
    setProblem(undefined);
    const change = { version: stored.version, country: code, settings: wanted, loosen };
    const answer = await changeCountry(change);
    if (answer.ok) {
      setStep({ at: "list" });
    } else if (answer.refusal.reason === "loosens") {
      setLoosens(answer.refusal.loosens);
      setStep({ at: "looser", code });
    } else {
      setStep({ at: "country", code });
      setProblem(answer.refusal.reason);
    }
    // What's in force is newer than what this screen has.
    if (answer.ok || answer.refusal.reason === "stale") take(await fetchCountries());
    busy.current = false;
  };

  if (step.at === "looser") {
    return (
      <div className="board" ref={screen}>
        <ConfirmLooser
          loosens={loosens}
          from={before}
          to={settings}
          onAgree={() => void save(true)}
          onBack={() => setStep({ at: "country", code })}
        />
      </div>
    );
  }
  const edit = (next: SafetySettings) => {
    setSettings(next);
    setProblem(undefined);
  };
  return (
    <div className="board" ref={screen}>
      <h1 className="hf-title">{name}</h1>
      <p>{t("console.countries.each")}</p>
      <form
        className="board__start"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          void save(false);
        }}
      >
        {byCountry.map((setting) => (
          <SettingField
            key={setting}
            name={setting}
            settings={settings}
            changed={settings[setting] !== before[setting]}
            above={stored.settings}
            onChange={edit}
          />
        ))}
        {problem ? (
          <p role="alert" className="board__problem">
            {t(`console.problem.${problem}`)}
          </p>
        ) : null}
        <div className="board__buttons">
          <Button type="submit" variant="primary">
            {t("console.countries.save")}
          </Button>
          <Button onClick={() => edit(stored.settings)}>{t("console.countries.same")}</Button>
          <Button onClick={() => setStep({ at: "list" })}>{t("console.countries.back")}</Button>
        </div>
      </form>
    </div>
  );
}

interface CountriesProps {
  stored: ConsoleCountries;
  onOpen: (code: string) => void;
}

/** The countries with stricter settings, and a way to choose another. */
function Countries({ stored, onOpen }: CountriesProps) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [adding, setAdding] = useState("");
  const all = useMemo(() => countriesIn(i18n.language), [i18n.language]);
  const chosen = all.filter(({ code }) => stored.countries[code]);
  return (
    <>
      {chosen.length === 0 ? <p>{t("console.countries.none")}</p> : null}
      <ul className="console__list">
        {chosen.map(({ code, name }) => (
          <li key={code} className="hf-paper console__entry">
            <h2 className="hf-subheading">{name}</h2>
            <dl>
              {(Object.keys(stored.countries[code] ?? {}) as CountrySetting[]).map((setting) => (
                <div key={setting}>
                  <dt>{t(`safety.name.${setting}`)}</dt>
                  <dd>
                    {meaning(
                      setting,
                      { ...stored.settings, ...stored.countries[code] },
                      t,
                      i18n.language,
                    )}
                  </dd>
                </div>
              ))}
            </dl>
            <Button onClick={() => onOpen(code)}>{t("console.countries.change", { name })}</Button>
          </li>
        ))}
      </ul>
      <form
        className="board__start"
        onSubmit={(event) => {
          event.preventDefault();
          if (adding !== "") onOpen(adding);
        }}
      >
        <div className="board__field">
          <label htmlFor={id}>{t("console.countries.another")}</label>
          <select id={id} value={adding} onChange={(event) => setAdding(event.target.value)}>
            <option value="">{t("console.countries.choose")}</option>
            {all
              .filter(({ code }) => !stored.countries[code])
              .map(({ code, name }) => (
                <option key={code} value={code}>
                  {name}
                </option>
              ))}
          </select>
        </div>
        <div className="board__buttons">
          <Button type="submit">{t("console.countries.add")}</Button>
        </div>
      </form>
    </>
  );
}
