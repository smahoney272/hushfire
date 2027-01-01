import { Button } from "@hushfire/ui";
import { useTranslation } from "react-i18next";
import type { SeatView } from "./generated/protocol";

interface TurnoutProps {
  seat: SeatView;
  /** Whether the game's in person, where only whoever runs it can say who came. */
  meets: boolean;
  /** Says whether it counts that they didn't come. */
  onSay: (counts: boolean) => void;
}

/** Whether someone came to a game that has started, and whether it counts if they didn't, for whoever runs it. */
export function Turnout({ seat: { called: name, turnout }, meets, onSay }: TurnoutProps) {
  const { t } = useTranslation();
  if (turnout === null) return null;
  if (turnout === "here") {
    if (!meets) return <p>{t("directory.turnout.here")}</p>;
    return <Button onClick={() => onSay(true)}>{t("directory.turnout.missed", { name })}</Button>;
  }
  const act = turnout === "excused" ? "count" : meets ? "cameAfterAll" : "excuse";
  return (
    <>
      <p>{t(`directory.turnout.${turnout}`)}</p>
      <Button onClick={() => onSay(turnout === "excused")}>
        {t(`directory.turnout.${act}`, { name })}
      </Button>
    </>
  );
}
