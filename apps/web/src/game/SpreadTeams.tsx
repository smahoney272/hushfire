import { useId } from "react";
import { useTranslation } from "react-i18next";

interface SpreadTeamsProps {
  spread: boolean;
  onChange: (spread: boolean) => void;
  /** What it does here. */
  help: string;
}

/** Whether players are a little less likely to be on the team they were last on. */
export function SpreadTeams({ spread, onChange, help }: SpreadTeamsProps) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <div className="board__field">
      <label className="board__check">
        <input
          type="checkbox"
          checked={spread}
          aria-describedby={id}
          onChange={(event) => onChange(event.target.checked)}
        />
        <span>{t("game.spread")}</span>
      </label>
      <p id={id} className="hf-small board__muted">
        {help}
      </p>
    </div>
  );
}
