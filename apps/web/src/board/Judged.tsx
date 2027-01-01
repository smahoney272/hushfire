import type { Name, Prompt } from "@hushfire/engine";
import type { ReactNode } from "react";

/**
 * The ability a Narrator's decision asks them to carry out, if it's a judged one: a prompt
 * labelled `decide`, naming the ability, that's an acknowledgement or a text box for the
 * Narrator's note of what they did (research 08, M1-3; ADR 0007's amendment).
 */
export function judgedAbility(prompt: Prompt): Name | undefined {
  if (prompt.label !== "decide") return undefined;
  const { kind } = prompt;
  const done = kind === "acknowledge" || (typeof kind === "object" && "write" in kind);
  if (!done) return undefined;
  const ability = prompt.wording.details.ability;
  return typeof ability === "object" && "name" in ability ? ability.name : undefined;
}

interface JudgedProps {
  /** What the ability says, as the pack words it. */
  words: string;
  /** The button the Narrator presses once it's done, or the box for their note. */
  children: ReactNode;
}

/** A judged ability's words, above the button or the note that says it's done. */
export function Judged({ words, children }: JudgedProps) {
  return (
    <div className="board__judged">
      <p className="board__judged-words">{words}</p>
      {children}
    </div>
  );
}
