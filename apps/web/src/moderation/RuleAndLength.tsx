import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { Category } from "./generated/protocol";

const rules: readonly Category[] = [
  "abuse",
  "identity-harassment",
  "threats",
  "child-safety",
  "intimate-images",
  "underage",
  "cheating",
  "spam",
  "content-policy",
  "other",
];

/** How many days a ban can last. Empty is for good. */
const lengths = ["1", "7", "30", "365", ""] as const;
/** One of them. */
export type Length = (typeof lengths)[number];

/** A length as the server takes it, which is told nothing for good. */
export const inDays = (length: Length) => (length === "" ? {} : { days: Number(length) });

interface ChoiceProps<T> {
  value: T;
  onChange: (value: T) => void;
}

/** How long a ban or a mute lasts. */
export function LengthChoice({
  value,
  onChange,
  ends = false,
}: ChoiceProps<Length> & {
  /** Whether it has to end, so it can't be for good. */
  ends?: boolean;
}) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <div className="board__field">
      <label htmlFor={id}>{t("moderation.act.days")}</label>
      <select id={id} value={value} onChange={(event) => onChange(event.target.value as Length)}>
        {lengths
          .filter((length) => !ends || length !== "")
          .map((length) => (
            <option key={length} value={length}>
              {length === ""
                ? t("moderation.act.forGood")
                : t("moderation.act.length", { count: Number(length) })}
            </option>
          ))}
      </select>
    </div>
  );
}

/** Which rule something is done under, as whoever it's done to is told. */
export function RuleChoice({ value, onChange }: ChoiceProps<Category>) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <div className="board__field">
      <label htmlFor={id}>{t("moderation.act.rule")}</label>
      <select id={id} value={value} onChange={(event) => onChange(event.target.value as Category)}>
        {rules.map((rule) => (
          <option key={rule} value={rule}>
            {t(`report.category.${rule}`)}
          </option>
        ))}
      </select>
    </div>
  );
}
