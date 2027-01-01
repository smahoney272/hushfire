import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { renamePlace } from "./api";
import type { SpaceRefused } from "./generated/protocol";
import { isAboutName, MOST_IN_A_SPACE_NAME, NameField } from "./NameField";
import type { Change } from "./usePlace";

interface RenamePlaceProps {
  /** Where the server has it. */
  at: string;
  /** What this instance calls that kind of place. */
  place: string;
  now: string;
  help: string;
  change: Change;
}

/** Changes what a space or a group is called. */
export function RenamePlace({ at, place, now, help, change }: RenamePlaceProps) {
  const { t } = useTranslation();
  const id = useId();
  const [name, setName] = useState(now);
  const [problem, setProblem] = useState<SpaceRefused>();
  const [sending, setSending] = useState(false);
  const submit = async () => {
    if (sending) return;
    setProblem(undefined);
    setSending(true);
    const answer = await renamePlace(at, name.trim());
    setSending(false);
    if (answer.ok) {
      const said = t("spaces.rename.saved", { place, name: name.trim() });
      void change("name", () => Promise.resolve(answer), said);
    } else setProblem(answer.reason);
  };
  return (
    <form
      className="board__start"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <NameField
        label={t("spaces.rename.label")}
        help={help}
        value={name}
        most={MOST_IN_A_SPACE_NAME}
        problem={isAboutName(problem) ? `${id}-problem` : undefined}
        onChange={setName}
      />
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" aria-disabled={sending}>
          {t("spaces.rename.go", { place })}
        </Button>
      </div>
    </form>
  );
}
