import { useId } from "react";
import { useTranslation } from "react-i18next";
import { useChannelName } from "../../board/useChannelName";
import type { TableWords } from "../../board/words";
import type { ChatState } from "../chat/chat";
import type { SeatId } from "../generated/protocol";
import { claimsIn } from "./claims";

interface WhoClaimsProps {
  chat: ChatState;
  words: TableWords;
  /** The seats, in the order they sit. */
  seats: readonly SeatId[];
}

/** Who has said they're which role, from the messages this device was sent. */
export function WhoClaims({ chat, words, seats }: WhoClaimsProps) {
  const { t } = useTranslation();
  const id = useId();
  const channelName = useChannelName(words, false);
  const { wording, seatName } = words;
  const claims = claimsIn(chat);
  if (chat.claims.length === 0) return null;
  const claimed = seats.filter((seat) => claims.some((c) => c.seat === seat));
  return (
    <section className="board__section" aria-labelledby={id}>
      <h2 id={id} className="hf-subheading">
        {t("notes.claims.title")}
      </h2>
      <p className="hf-small board__muted">{t("notes.claims.help")}</p>
      {claimed.length === 0 ? (
        <p>{t("notes.claims.none")}</p>
      ) : (
        <ul className="room__known">
          {claimed.map((seat) => (
            <li key={seat}>
              <strong>{seatName(seat)}</strong>
              <ul>
                {claims
                  .filter((c) => c.seat === seat)
                  .map(({ id: message, role, channel, whispered }) => (
                    <li key={message}>
                      {t(whispered ? "notes.claims.whispered" : "notes.claims.said", {
                        role: wording.name("role", role),
                        channel: channelName(channel),
                      })}
                    </li>
                  ))}
              </ul>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
