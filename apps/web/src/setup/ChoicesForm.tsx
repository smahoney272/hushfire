import { Button } from "@hushfire/ui";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { missing } from "../safety/published";
import { meaning, settingNames } from "../safety/words";
import { fetchChoices, finishSetup } from "./api";
import type { Preset, SetupChoices, SetupRefused } from "./generated/protocol";
import "./setup.css";

/** What an operator decides before the instance opens, and what they should check. */
export function ChoicesForm({ onOpened }: { onOpened: () => void }) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [choices, setChoices] = useState<SetupChoices>();
  const [preset, setPreset] = useState<Preset | "file">("file");
  const [agreed, setAgreed] = useState(false);
  const [problem, setProblem] = useState<SetupRefused>();
  const [busy, setBusy] = useState(false);

  const show = (answer: Awaited<ReturnType<typeof fetchChoices>>) => {
    if (answer.ok) setChoices(answer.value);
    else setProblem(answer.reason);
  };
  useEffect(() => {
    let live = true;
    void fetchChoices().then((answer) => {
      if (live) show(answer);
    });
    return () => {
      live = false;
    };
  }, []);

  const wrong = problem ? (
    <p id={`${id}-problem`} role="alert" className="board__problem">
      {t(`setup.problem.${problem}`)}
    </p>
  ) : null;
  if (!choices) return wrong ?? <p role="status">{t("setup.loading")}</p>;

  // A preset the file already amounts to isn't another choice.
  const now = JSON.stringify(choices.now);
  const others = choices.presets.filter((choice) => JSON.stringify(choice.settings) !== now);
  const chosen = others.find((choice) => choice.preset === preset);
  const settings = chosen?.settings ?? choices.now;
  const loosens = chosen?.loosens ?? [];
  const untold = missing();

  const open = async () => {
    if (loosens.length > 0 && !agreed) {
      setProblem("loosens");
      return;
    }
    setBusy(true);
    const answer = await finishSetup({
      ...(chosen ? { preset: chosen.preset } : {}),
      version: choices.version,
      loosen: agreed,
    });
    setBusy(false);
    if (answer.ok) {
      onOpened();
      return;
    }
    setProblem(answer.reason);
    if (answer.reason === "stale") show(await fetchChoices());
  };

  return (
    <form
      className="board__start"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        if (!busy) void open();
      }}
    >
      <fieldset className="setup__choice">
        <legend className="hf-heading">{t("setup.choices.safety")}</legend>
        <p>{t("setup.choices.safetyLead")}</p>
        {(["file", ...others.map((choice) => choice.preset)] as const).map((value) => (
          <div key={value}>
            <label className="board__check">
              <input
                type="radio"
                name={`${id}-preset`}
                checked={preset === value}
                aria-describedby={`${id}-${value}`}
                onChange={() => {
                  setPreset(value);
                  setAgreed(false);
                  setProblem(undefined);
                }}
              />
              {t(`setup.preset.${value}.name`)}
            </label>
            <p id={`${id}-${value}`} className="hf-small board__muted">
              {t(`setup.preset.${value}.about`)}
            </p>
          </div>
        ))}
      </fieldset>
      <section aria-labelledby={`${id}-rules`}>
        <h2 id={`${id}-rules`} className="hf-subheading">
          {t("setup.choices.rules")}
        </h2>
        <ul>
          {settingNames.map((name) => (
            <li key={name}>
              <strong>{t(`safety.name.${name}`)}:</strong>{" "}
              {meaning(name, settings, t, i18n.language)}
            </li>
          ))}
        </ul>
        <p>{t("setup.choices.later")}</p>
      </section>
      {loosens.length > 0 ? (
        <section aria-labelledby={`${id}-looser`} className="setup__looser hf-paper">
          <h2 id={`${id}-looser`} className="hf-subheading">
            {t("setup.choices.looser")}
          </h2>
          <ul>
            {loosens.map((name) => (
              <li key={name}>{t(`safety.name.${name}`)}</li>
            ))}
          </ul>
          <label className="board__check">
            <input
              type="checkbox"
              checked={agreed}
              aria-invalid={problem === "loosens"}
              aria-describedby={problem ? `${id}-problem` : undefined}
              onChange={(event) => {
                setAgreed(event.target.checked);
                setProblem(undefined);
              }}
            />
            {t("setup.choices.agree")}
          </label>
        </section>
      ) : null}
      <section aria-labelledby={`${id}-check`}>
        <h2 id={`${id}-check`} className="hf-heading">
          {t("setup.check.title")}
        </h2>
        <p>{t("setup.check.lead")}</p>
        <h3 className="hf-subheading">{t("setup.check.methods")}</h3>
        <ul>
          {instance.accounts.methods.map((method) => (
            <li key={method}>{t(`account.methods.kind.${method}`)}</li>
          ))}
        </ul>
        <h3 className="hf-subheading">{t("setup.check.links")}</h3>
        {untold.length > 0 ? (
          <>
            <p>{t("setup.check.missing")}</p>
            <ul>
              {untold.map((key) => (
                <li key={key}>{t(`safety.who.missingItem.${key}`)}</li>
              ))}
            </ul>
          </>
        ) : (
          <p>{t("setup.check.none")}</p>
        )}
      </section>
      {wrong}
      <div className="board__buttons">
        <Button type="submit" variant="primary" aria-disabled={busy}>
          {t("setup.choices.go", { name: instance.identity.name })}
        </Button>
      </div>
    </form>
  );
}
