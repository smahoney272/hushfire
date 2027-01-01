import { useTranslation } from "react-i18next";
import type { ChatMessage, Reacted, Reaction } from "../generated/protocol";
import { useList } from "../../shared/formats";

/** What a message can be marked with, in the order they're shown. */
const faces: Record<Reaction, string> = {
  agree: "👍",
  disagree: "👎",
  laugh: "😂",
  surprise: "😮",
  suspect: "🤨",
  love: "❤️",
};
const all = Object.keys(faces) as Reaction[];

export type React = (message: string, reaction: Reaction, on: boolean) => void;

/** Who marked it, as far as this person is told. */
function useWho() {
  const { t } = useTranslation();
  const list = useList();
  return ({ count, yours, names }: Reacted) => {
    const known = [...(yours ? [t("chat.you")] : []), ...names];
    const others = count - known.length;
    return list(others > 0 ? [...known, t("chat.react.others", { count: others })] : known);
  };
}

/** The reactions to a message. Pressing one adds this person's, or takes it back, where they can. */
export function Reactions({ message, react }: { message: ChatMessage; react: React | undefined }) {
  const { t } = useTranslation();
  const who = useWho();
  if (!message.reactions?.length) return null;
  return (
    <ul className="chat__reactions" aria-label={t("chat.react.given")}>
      {message.reactions.map((reacted) => {
        const { reaction, count, yours } = reacted;
        const shown = (
          <>
            <span aria-hidden>{faces[reaction]}</span> {count}{" "}
            <span className="hf-visually-hidden">
              {t(`chat.react.${reaction}`)}: {who(reacted)}
            </span>
          </>
        );
        return (
          <li key={reaction}>
            {react ? (
              <button
                type="button"
                className="chat__reaction"
                aria-pressed={yours}
                onClick={() => react(message.id, reaction, !yours)}
              >
                {shown}
              </button>
            ) : (
              <span className="chat__reaction">{shown}</span>
            )}
          </li>
        );
      })}
    </ul>
  );
}

/** Every reaction there is, to add one or take it back. */
export function ChooseReaction({ message, react }: { message: ChatMessage; react: React }) {
  const { t } = useTranslation();
  const given = message.reactions ?? [];
  return (
    <div className="chat__reactions" role="group" aria-label={t("chat.react.title")}>
      {all.map((reaction) => {
        const yours = given.some((r) => r.reaction === reaction && r.yours);
        return (
          <button
            key={reaction}
            type="button"
            className="chat__reaction"
            aria-pressed={yours}
            onClick={() => react(message.id, reaction, !yours)}
          >
            <span aria-hidden>{faces[reaction]}</span> {t(`chat.react.${reaction}`)}
          </button>
        );
      })}
    </div>
  );
}

/** Who gave each reaction, in words. */
export function WhoReacted({ reactions }: { reactions: Reacted[] }) {
  const { t } = useTranslation();
  const who = useWho();
  return (
    <ul className="chat__who hf-small">
      {reactions.map((reacted) => (
        <li key={reacted.reaction}>
          {t(`chat.react.${reacted.reaction}`)}: {who(reacted)}
        </li>
      ))}
    </ul>
  );
}
