import type { SeatId } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

/** What a player seems to think of another, in the words the Narrator would look for later. */
const TAGS = ["suspects", "trusts", "unsure"] as const;

interface QuickNoteProps {
  /** Who else is at the table. */
  others: readonly { seat: SeatId; name: string }[];
  onNote: (words: string) => void;
}

/** A note about a player in two taps, for when there's no time to write one. */
export function QuickNote({ others, onNote }: QuickNoteProps) {
  const { t } = useTranslation();
  const id = useId();
  const [seat, setSeat] = useState(others[0]?.seat);
  const about = others.find((other) => other.seat === seat) ?? others[0];
  if (!about) return null;
  return (
    <div className="board__fix">
      <div className="board__field">
        <label htmlFor={id}>{t("board.tags.about")}</label>
        <select id={id} value={about.seat} onChange={(e) => setSeat(Number(e.target.value))}>
          {others.map((other) => (
            <option key={other.seat} value={other.seat}>
              {other.name}
            </option>
          ))}
        </select>
      </div>
      <div className="board__buttons">
        {TAGS.map((tag) => {
          const words = t(`board.tags.${tag}`, { name: about.name });
          return (
            <Button key={tag} onClick={() => onNote(words)}>
              {words}
            </Button>
          );
        })}
      </div>
    </div>
  );
}
