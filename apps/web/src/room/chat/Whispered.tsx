import { useTranslation } from "react-i18next";
import type { SeatId } from "../generated/protocol";
import type { Whispering } from "./chat";

interface WhisperedProps {
  /** Who was seen whispering to whom, the latest last. */
  seen: Whispering[];
  seatName: (seat: SeatId) => string;
  /** Nothing in the chat is read out. */
  quiet: boolean;
}

/** Who the table has seen whispering, as at a real one. What they said isn't told. */
export function Whispered({ seen, seatName, quiet }: WhisperedProps) {
  const { t } = useTranslation();
  return (
    <div role="log" aria-label={t("chat.whisper.seen")} aria-live={quiet ? "off" : "polite"}>
      {seen.map(({ id, from, to }) => (
        <p key={id} className="hf-small">
          {t("chat.whisper.notice", { from: seatName(from), to: seatName(to) })}
        </p>
      ))}
    </div>
  );
}
