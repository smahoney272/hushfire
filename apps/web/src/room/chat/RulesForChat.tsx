import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { ChatRules } from "../generated/protocol";

/** The waits offered for slow mode, in seconds, or none. */
const waits = ["none", "5", "10", "30", "60"] as const;
type Wait = (typeof waits)[number];

interface RulesForChatProps {
  rules: ChatRules;
  /** Whether messages are always checked here, so there's nothing to choose. */
  alwaysFiltered: boolean;
  onSave: (rules: ChatRules) => void;
}

/** The rules whoever runs the room chooses for its chat. Everyone is told them. */
export function RulesForChat({ rules, alwaysFiltered, onSave }: RulesForChatProps) {
  const { t } = useTranslation();
  const id = useId();
  const known = waits.find((wait) => wait === String(rules.slow ?? "none"));
  const [wait, setWait] = useState<Wait | "other">(known ?? "other");
  const [filter, setFilter] = useState(rules.filter);
  const slow = wait === "other" ? rules.slow : wait === "none" ? undefined : Number(wait);
  return (
    <details className="board__more" data-part="chat-rules">
      <summary>{t("chat.rules.title")}</summary>
      <form
        className="board__fix"
        onSubmit={(event) => {
          event.preventDefault();
          onSave({ filter, ...(slow === undefined ? {} : { slow }) });
        }}
      >
        <div className="board__field">
          <label htmlFor={`${id}-slow`}>{t("chat.rules.slow")}</label>
          <select
            id={`${id}-slow`}
            aria-describedby={`${id}-slow-help`}
            value={wait}
            onChange={(event) => setWait(event.target.value as Wait)}
          >
            {known ? null : (
              <option value="other">{t("chat.rules.every", { count: rules.slow ?? 0 })}</option>
            )}
            {waits.map((each) => (
              <option key={each} value={each}>
                {each === "none"
                  ? t("chat.rules.none")
                  : t("chat.rules.every", { count: Number(each) })}
              </option>
            ))}
          </select>
          <p id={`${id}-slow-help`} className="hf-small board__muted">
            {t("chat.rules.slowHelp")}
          </p>
        </div>
        {alwaysFiltered ? (
          <p className="hf-small board__muted">{t("chat.rules.always")}</p>
        ) : (
          <label className="board__check">
            <input
              type="checkbox"
              checked={filter}
              onChange={(event) => setFilter(event.target.checked)}
            />
            {t("chat.rules.filter")}
          </label>
        )}
        <Button type="submit">{t("chat.rules.save")}</Button>
      </form>
    </details>
  );
}
