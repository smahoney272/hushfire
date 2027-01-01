import type { Line, SeatId } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Wording } from "../game/wording";

/** How many lines show before asking for the rest. */
const few = 8;

interface StoryLogProps {
  lines: Line[];
  wording: Wording;
  seatName: (seat: SeatId) => string;
  /** The level of its heading, one below the heading it sits under. */
  level?: 2 | 3;
}

/** Everything that happened, newest first, with who was told what. */
export function StoryLog({ lines, wording, seatName, level = 2 }: StoryLogProps) {
  const { t } = useTranslation();
  const id = useId();
  const Heading = level === 2 ? "h2" : "h3";
  const [all, setAll] = useState(false);
  const newest = lines.map((line, i) => ({ ...line, i })).reverse();
  return (
    <section className="board__story" aria-labelledby={id}>
      <Heading id={id} className="hf-heading">
        {t("board.story.title")}
      </Heading>
      <ol reversed className="board__lines">
        {(all ? newest : newest.slice(0, few)).map(({ i, text, to }) => (
          <li key={i} value={i + 1}>
            {to.length > 0 ? (
              <span className="hf-small board__muted">
                {t("board.story.to", { names: wording.list(to.map(seatName)) })}{" "}
              </span>
            ) : null}
            {wording.say(text)}
          </li>
        ))}
      </ol>
      {lines.length > few ? (
        <Button aria-expanded={all} onClick={() => setAll(!all)}>
          {all ? t("board.story.less") : t("board.story.more")}
        </Button>
      ) : null}
    </section>
  );
}
