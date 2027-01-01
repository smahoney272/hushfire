import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { settingNames, type SettingName } from "../safety/words";
import { usePageTitle } from "../shared/usePageTitle";
import { useStepFocus } from "../shared/useStepFocus";
import { changeSafety, fetchConsoleSafety, type Answer } from "./api";
import { ConfirmLooser } from "./ConfirmLooser";
import type { ConsoleRefused, ConsoleSafety, SafetySettings } from "./generated/protocol";
import { changed, longestWait } from "./options";
import { Problem } from "./Problem";
import { SettingField } from "./SettingField";
import "../board/board.css";
import "./console.css";

type Wrong = ConsoleRefused | "unchanged" | "wait";
type Step = { at: "form" } | { at: "looser"; loosens: SettingName[] } | { at: "saved" };

/** Where an operator changes the instance's safety settings. */
export function ConsoleSafetyScreen() {
  const { t } = useTranslation();
  const id = useId();
  usePageTitle(t("console.safety.title"));
  const [stored, setStored] = useState<ConsoleSafety>();
  const [settings, setSettings] = useState<SafetySettings>();
  const [step, setStep] = useState<Step>({ at: "form" });
  const [problem, setProblem] = useState<Wrong>();
  const busy = useRef(false);
  const screen = useStepFocus<HTMLDivElement>(step.at);

  const take = useCallback((answer: Answer<ConsoleSafety>) => {
    if (answer.ok) {
      setStored(answer.value);
      setSettings(answer.value.settings);
    } else setProblem(answer.refusal.reason);
  }, []);
  useEffect(() => {
    let live = true;
    void fetchConsoleSafety().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [take]);

  if (!stored || !settings) {
    return (
      <div className="board">
        <h1 className="hf-title">{t("console.safety.title")}</h1>
        {problem && problem !== "unchanged" && problem !== "wait" ? (
          <Problem
            reason={problem}
            onRetry={() => {
              setProblem(undefined);
              void fetchConsoleSafety().then(take);
            }}
          />
        ) : (
          <p role="status">{t("console.loading")}</p>
        )}
      </div>
    );
  }

  const changes = changed(stored.settings, settings);
  const edit = (next: SafetySettings) => {
    setSettings(next);
    setProblem(undefined);
  };
  const save = async (loosen: boolean) => {
    if (busy.current) return;
    const cant =
      changes.length === 0 ? "unchanged" : settings.voice_wait <= longestWait ? undefined : "wait";
    if (cant) {
      setProblem(cant);
      return;
    }
    busy.current = true;
    setProblem(undefined);
    const answer = await changeSafety({ version: stored.version, settings, loosen });
    if (answer.ok) {
      setStep({ at: "saved" });
    } else if (answer.refusal.reason === "loosens") {
      setStep({ at: "looser", loosens: answer.refusal.loosens });
    } else {
      setStep({ at: "form" });
      setProblem(answer.refusal.reason);
    }
    // What's in force is newer than what this screen has.
    if (answer.ok || answer.refusal.reason === "stale") take(await fetchConsoleSafety());
    busy.current = false;
  };

  const group = (names: readonly SettingName[]) =>
    names.map((name) => (
      <SettingField
        key={name}
        name={name}
        settings={settings}
        changed={changes.includes(name)}
        onChange={edit}
      />
    ));

  if (step.at === "looser") {
    return (
      <div className="board" ref={screen}>
        <ConfirmLooser
          loosens={step.loosens}
          from={stored.settings}
          to={settings}
          onAgree={() => void save(true)}
          onBack={() => setStep({ at: "form" })}
        />
      </div>
    );
  }
  if (step.at === "saved") {
    return (
      <div className="board" ref={screen}>
        <h1 className="hf-title">{t("console.saved.title")}</h1>
        <p>{t("console.saved.lead")}</p>
        <div className="board__buttons">
          <Button variant="primary" onClick={() => setStep({ at: "form" })}>
            {t("console.saved.again")}
          </Button>
          <Link to="/safety" className="hf-button hf-button--secondary">
            {t("console.safety.public")}
          </Link>
        </div>
      </div>
    );
  }
  return (
    <div className="board" ref={screen}>
      <h1 className="hf-title">{t("console.safety.title")}</h1>
      <p>{t("console.safety.lead")}</p>
      {stored.from_file ? <p>{t("console.safety.fromFile")}</p> : null}
      <p>
        <Link to="/safety" className="console__link">
          {t("console.safety.public")}
        </Link>
      </p>
      <p>
        <Link to="/console/countries" className="console__link">
          {t("console.safety.countries")}
        </Link>
      </p>
      <form
        className="board__start"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          void save(false);
        }}
      >
        <section aria-labelledby={`${id}-start`} className="console__part">
          <h2 id={`${id}-start`} className="hf-heading">
            {t("console.safety.start")}
          </h2>
          <p>{t("console.safety.startLead")}</p>
          <div className="board__buttons">
            {stored.presets.map(({ preset, settings: its }) => (
              <Button key={preset} onClick={() => edit(its)}>
                {t(`setup.preset.${preset}.name`)}
              </Button>
            ))}
          </div>
        </section>
        <section aria-labelledby={`${id}-now`} className="console__part">
          <h2 id={`${id}-now`} className="hf-heading">
            {t("safety.now.title")}
          </h2>
          {group(settingNames)}
        </section>
        <p role="status">{t("console.safety.count", { count: changes.length })}</p>
        {problem ? (
          <p role="alert" className="board__problem">
            {t(`console.problem.${problem}`)}
          </p>
        ) : null}
        <div className="board__buttons">
          <Button type="submit" variant="primary">
            {t("console.safety.save")}
          </Button>
          {changes.length > 0 ? (
            <Button onClick={() => edit(stored.settings)}>{t("console.safety.undo")}</Button>
          ) : null}
        </div>
      </form>
    </div>
  );
}
