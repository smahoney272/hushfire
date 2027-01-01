import { useId } from "react";
import type { SpaceRefused } from "./generated/protocol";

/** The refusals that are about a name. */
const aboutNames: readonly SpaceRefused[] = [
  "bad-name",
  "name-blocked",
  "impersonates",
  "name-taken",
  "name-changed",
  "role-name-taken",
];

/** The refusals a moderator can look at again. */
export const reviewed: readonly SpaceRefused[] = ["name-blocked", "impersonates"];

/** Whether a refusal is about a name, so its field is what to change. */
export const isAboutName = (reason: SpaceRefused | undefined) =>
  reason !== undefined && aboutNames.includes(reason);

/** The most characters in what someone is called. */
export const MOST_IN_A_NAME = 24;
/** The most characters in what a space is called. */
export const MOST_IN_A_SPACE_NAME = 60;
/** The most characters in what a role is called. */
export const MOST_IN_A_ROLE_NAME = 30;

interface NameFieldProps {
  label: string;
  help: string;
  value: string;
  most: number;
  /** The id of what's wrong with it, if something is. */
  problem: string | undefined;
  autoComplete?: "nickname" | "off";
  onChange: (value: string) => void;
}

/** A field for a name: a space's, or what someone is called there. */
export function NameField({
  label,
  help,
  value,
  most,
  problem,
  autoComplete = "off",
  onChange,
}: NameFieldProps) {
  const id = useId();
  return (
    <div className="board__field">
      <label htmlFor={id}>{label}</label>
      <p id={`${id}-help`} className="hf-small board__muted">
        {help}
      </p>
      <input
        id={id}
        value={value}
        autoComplete={autoComplete}
        maxLength={most}
        required
        aria-invalid={problem !== undefined}
        aria-describedby={`${id}-help${problem ? ` ${problem}` : ""}`}
        onChange={(event) => onChange(event.target.value)}
      />
    </div>
  );
}
