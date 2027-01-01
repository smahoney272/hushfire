import { useId } from "react";
import { useTranslation } from "react-i18next";
import { type Candidate, Choose } from "./Choose";
import type { Reported } from "./generated/protocol";

interface SendOutProps {
  /** Everyone in the room who doesn't run the game. */
  from: Candidate[];
  onSendOut: (who: Reported) => void;
}

/** For the Narrator: takes someone out of the room while a game is being played. */
export function SendOut({ from, onSendOut }: SendOutProps) {
  const { t } = useTranslation();
  const id = useId();
  if (from.length === 0) return null;
  return (
    <section aria-labelledby={id} className="board__section">
      <h2 id={id} className="hf-subheading">
        {t("room.sendOut.title")}
      </h2>
      <Choose
        label={t("room.sendOut.who")}
        help={t("room.sendOut.help")}
        go={(name) => t("room.sendOut.go", { name })}
        from={from}
        onChoose={onSendOut}
      />
    </section>
  );
}
