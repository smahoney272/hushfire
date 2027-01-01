import { useId, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Comfort } from "./generated/protocol";
import { comforts, tongues, useListingWords } from "./words";

interface PickProps<T extends string> {
  legend: string;
  options: readonly T[];
  chosen: T;
  say: (option: T) => string;
  onChoose: (option: T) => void;
}

/** One of a few things, all in view. */
export function Pick<T extends string>({ legend, options, chosen, say, onChoose }: PickProps<T>) {
  const id = useId();
  return (
    <fieldset className="spaces__choice">
      <legend className="hf-label">{legend}</legend>
      {options.map((option) => (
        <label key={option} className="board__check">
          <input
            type="radio"
            name={id}
            checked={option === chosen}
            onChange={() => onChoose(option)}
          />
          {say(option)}
        </label>
      ))}
    </fieldset>
  );
}

/** Every language to choose from, by what this one calls it. */
export function LanguageOptions({ also }: { also?: string }) {
  const { i18n } = useTranslation();
  const words = useListingWords();
  return [...new Set([...tongues, ...(also ? [also] : [])])]
    .map((tag) => ({ tag, name: words.tongue(tag) }))
    .sort((a, b) => a.name.localeCompare(b.name, i18n.language))
    .map(({ tag, name }) => (
      <option key={tag} value={tag}>
        {name}
      </option>
    ));
}

interface ComfortChoiceProps {
  /** What ticking one means here. */
  help: string;
  /** Those there are to choose from. */
  options?: readonly Comfort[];
  chosen: readonly Comfort[];
  onChange: (chosen: Comfort[]) => void;
}

/** What makes the game easier to play, each with what saying so promises. */
export function ComfortChoice({ help, options = comforts, chosen, onChange }: ComfortChoiceProps) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <fieldset className="spaces__choice">
      <legend className="hf-label">{t("directory.comfort.title")}</legend>
      <p className="hf-small board__muted">{help}</p>
      {options.map((comfort) => (
        <div key={comfort}>
          <label className="board__check">
            <input
              type="checkbox"
              checked={chosen.includes(comfort)}
              aria-describedby={`${id}-${comfort}`}
              onChange={(event) =>
                onChange(
                  options.filter((one) =>
                    one === comfort ? event.target.checked : chosen.includes(one),
                  ),
                )
              }
            />
            {t(`directory.comfort.${comfort}`)}
          </label>
          <p id={`${id}-${comfort}`} className="hf-small board__muted directory__means">
            {t(`directory.comfort.means.${comfort}`)}
          </p>
        </div>
      ))}
    </fieldset>
  );
}

/** Something to fill in, under its name and what to know about it. */
export function Field({
  id,
  label,
  help,
  children,
}: {
  id: string;
  label: string;
  help?: string;
  children: ReactNode;
}) {
  return (
    <div className="board__field">
      <label htmlFor={id}>{label}</label>
      {help ? (
        <p id={`${id}-help`} className="hf-small board__muted">
          {help}
        </p>
      ) : null}
      {children}
    </div>
  );
}
