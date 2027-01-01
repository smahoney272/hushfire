import { Button } from "@hushfire/ui";
import { useTranslation } from "react-i18next";

interface HoldToTalkProps {
  holding: boolean;
  onHold: (holding: boolean) => void;
}

const presses = (key: string) => key === " " || key === "Enter";

/** A button that's talked through while it's held, with a finger, a mouse or the keyboard. */
export function HoldToTalk({ holding, onHold }: HoldToTalkProps) {
  const { t } = useTranslation();
  const letGo = () => onHold(false);
  return (
    <Button
      variant="primary"
      className="voice__hold"
      onPointerDown={({ button, currentTarget, pointerId }) => {
        if (button !== 0) return;
        currentTarget.setPointerCapture(pointerId);
        onHold(true);
      }}
      onPointerUp={letGo}
      onPointerCancel={letGo}
      onLostPointerCapture={letGo}
      // Holding a finger down asks for a menu on a phone.
      onContextMenu={(event) => event.preventDefault()}
      onKeyDown={({ key }) => {
        if (presses(key)) onHold(true);
      }}
      onKeyUp={({ key }) => {
        if (presses(key)) letGo();
      }}
      onBlur={letGo}
    >
      {t(holding ? "voice.hold.now" : "voice.hold.button")}
    </Button>
  );
}
