import type { TFunction } from "i18next";
import type { FactValue, SeatId } from "@hushfire/engine";
import type { TableWords } from "../board/words";
import type { RecapView } from "../spaces/generated/protocol";

/** A recap in plain text, to keep or read anywhere: who was who, then what happened from the start. */
export function recapAsText(
  t: TFunction,
  { went: { view, lines }, notes }: RecapView,
  { wording, seatName }: TableWords,
  /** What it says first, a line each. */
  top: readonly string[],
): string {
  const named = ({ fact, value }: FactValue) =>
    typeof value === "object" && "name" in value ? [wording.name(fact, value.name)] : [];
  const was = ({ seat, facts }: { seat: SeatId; facts: FactValue[] }) =>
    `- ${[seatName(seat), ...facts.flatMap(named)].join(" · ")}`;
  return [
    ...top,
    "",
    t("board.reveal.title"),
    ...(view.reveal?.seats.map(was) ?? []),
    "",
    t("recap.story"),
    ...lines.map(({ text }, at) => `${at + 1}. ${wording.say(text)}`),
    "",
    ...(notes.length > 0 ? [t("recap.notes.title"), ...notes.map(({ words }) => words), ""] : []),
  ].join("\n");
}
