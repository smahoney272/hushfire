import { useId } from "react";
import { useTranslation } from "react-i18next";
import { meaning, type SettingName } from "../safety/words";
import type { SafetySettings } from "./generated/protocol";
import { audiences, options, type ListedSetting } from "./options";

interface SettingFieldProps {
  name: SettingName;
  settings: SafetySettings;
  /** Whether it's different from what's in force. */
  changed: boolean;
  /** What everyone has, if only something at least as strict can be chosen. */
  above?: SafetySettings;
  onChange: (settings: SafetySettings) => void;
}

/** One safety setting and everything it can be. */
export function SettingField({ name, settings, changed, above, onChange }: SettingFieldProps) {
  const { t } = useTranslation();
  return (
    <fieldset className="console__setting">
      <legend className="hf-subheading">{t(`safety.name.${name}`)}</legend>
      {changed ? <p className="console__changed">{t("console.safety.changed")}</p> : null}
      {name === "audiences" ? (
        <AudienceChoices settings={settings} onChange={onChange} />
      ) : name === "voice_wait" ? (
        <VoiceWait settings={settings} onChange={onChange} />
      ) : (
        <Choices name={name} settings={settings} above={above} onChange={onChange} />
      )}
    </fieldset>
  );
}

type FieldProps = Pick<SettingFieldProps, "settings" | "onChange">;

interface ChoicesProps extends FieldProps {
  name: ListedSetting;
  above: SafetySettings | undefined;
}

function Choices({ name, settings, above, onChange }: ChoicesProps) {
  const { t, i18n } = useTranslation();
  const id = useId();
  // They're listed from the loosest.
  const all: readonly SafetySettings[ListedSetting][] = options[name];
  const offered = above ? all.slice(all.indexOf(above[name])) : all;
  return offered.map((value) => {
    const chosen: SafetySettings = { ...settings, [name]: value };
    return (
      <label key={value} className="board__check">
        <input
          type="radio"
          name={id}
          checked={settings[name] === value}
          onChange={() => onChange(chosen)}
        />
        {name === "minimum_age"
          ? t("console.safety.age", { age: value })
          : meaning(name, chosen, t, i18n.language)}
      </label>
    );
  });
}

function AudienceChoices({ settings, onChange }: FieldProps) {
  const { t } = useTranslation();
  return (
    <>
      {audiences.map((audience) => (
        <label key={audience} className="board__check">
          <input
            type="checkbox"
            checked={settings.audiences.includes(audience)}
            onChange={(event) => {
              const offered = audiences.filter((other) =>
                other === audience ? event.target.checked : settings.audiences.includes(other),
              );
              onChange({ ...settings, audiences: offered });
            }}
          />
          {t(`console.safety.audience.${audience}`)}
        </label>
      ))}
      <p className="hf-small board__muted">{t("console.safety.teens")}</p>
    </>
  );
}

function VoiceWait({ settings, onChange }: FieldProps) {
  const { t } = useTranslation();
  const id = useId();
  const hours = settings.voice_wait;
  return (
    <div className="board__field">
      <label htmlFor={id}>{t("console.safety.wait")}</label>
      <input
        id={id}
        inputMode="numeric"
        maxLength={5}
        value={Number.isNaN(hours) ? "" : String(hours)}
        aria-describedby={`${id}-help`}
        onChange={(event) => {
          const digits = event.target.value.replace(/\D/g, "");
          // An empty field is no number, which saving asks for.
          onChange({ ...settings, voice_wait: digits === "" ? NaN : Number(digits) });
        }}
      />
      <p id={`${id}-help`} className="hf-small board__muted">
        {t("console.safety.waitHelp")}
      </p>
    </div>
  );
}
