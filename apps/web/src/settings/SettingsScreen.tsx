import { useAnnounce } from "@hushfire/ui";
import type { ParseKeys } from "i18next";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import { choices, type Settings } from "./settings";
import { useSettings } from "./SettingsProvider";
import "./settings.css";

/** Each choice of how the app looks and what it reads out, as a radio group. */
export function SettingsScreen() {
  const { t } = useTranslation();
  usePageTitle(t("settings.title"));
  return (
    <div className="settings">
      <h1 className="hf-title">{t("settings.title")}</h1>
      <p>{t("settings.lead")}</p>
      <Choice setting="theme" />
      <Choice setting="contrast" />
      <Choice setting="motion" />
      <Choice setting="font" />
      <Choice setting="spacing" />
      <Choice setting="story" />
      <Choice setting="votes" />
      <Choice setting="time" />
      <Choice setting="warns" />
      <Choice setting="asks" />
      <Choice setting="dim" />
      <Choice setting="buzz" />
      <Choice setting="streaming" />
    </div>
  );
}

function Choice({ setting }: { setting: keyof Settings }) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const { settings, update } = useSettings();
  const name = useId();
  const values: readonly string[] = choices[setting];
  return (
    <fieldset className="settings__group hf-paper">
      <legend className="hf-subheading">{t(`settings.${setting}.legend`)}</legend>
      {setting === "streaming" ? <p>{t("settings.streaming.help")}</p> : null}
      {values.map((value) => (
        <label key={value} className="settings__option">
          <input
            type="radio"
            name={name}
            value={value}
            checked={settings[setting] === value}
            onChange={() => {
              update({ [setting]: value });
              announce(t("settings.saved"));
            }}
          />
          {t(`settings.${setting}.${value}` as ParseKeys)}
        </label>
      ))}
    </fieldset>
  );
}
