import { Button } from "@hushfire/ui";
import { useTranslation } from "react-i18next";
import type { Lock } from "./generated/protocol";

interface LockRoomProps {
  /** Who locked the room, if it's locked. */
  by: Lock | undefined;
  onLock: (locked: boolean) => void;
}

/** The Narrator's lock: nobody else can join while it's on. A moderator's can't be undone here. */
export function LockRoom({ by, onLock }: LockRoomProps) {
  const { t } = useTranslation();
  if (by === "moderator") return null;
  return (
    <div className="board__leave">
      <p className="hf-small board__muted">{t("room.lock.help")}</p>
      <div className="board__buttons">
        <Button onClick={() => onLock(by === undefined)}>
          {t(by === undefined ? "room.lock.lock" : "room.lock.unlock")}
        </Button>
      </div>
    </div>
  );
}
