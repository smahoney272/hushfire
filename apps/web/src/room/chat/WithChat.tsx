import { Button } from "@hushfire/ui";
import { useId, useState, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { useTranslation } from "react-i18next";
import { useTableWords } from "../../board/words";
import type { ChatMessage, SeatId, SideRooms } from "../generated/protocol";
import { Cover, useCover } from "../../shared/Cover";
import { openToAll, type ChatState } from "./chat";
import { ChatPanel, type ChatAsks } from "./ChatPanel";
import type { Hiding } from "./hidden";
import type { Mentionable } from "./mentions";
import { useUnread } from "./useUnread";
import { WhisperTo } from "./whispering";
import type { WhisperingTo } from "./WriteHere";

interface WithChatProps {
  /** The room and its game, which what's written and not sent is kept for. */
  about: string;
  /** Nothing where there's no chat, as in an in-person game. */
  chat: ChatState | undefined;
  /** The side rooms, in a game that has them now. */
  side: SideRooms | undefined;
  /** Whether this person runs the game. */
  narrator: boolean;
  /** Whether this person chooses the rules for the chat. */
  leads: boolean;
  /** Whether this person only watches, and never writes. */
  watches?: boolean;
  /** Whether the rules run the room's games, so nobody reads everything. */
  rules: boolean;
  /** Who sits where, by seat number. */
  names: string[];
  /** Everyone with a seat in the game, while it's being played. */
  seats: SeatId[];
  /** The game being played, for its channels' names. */
  game: string | undefined;
  offline: boolean;
  /** Who can be mentioned. */
  people: Mentionable;
  asks: ChatAsks;
  onReport: (message: ChatMessage) => void;
  /** Whose words this person would rather not see. */
  hiding: Hiding;
  /** The lobby or the game, which stays as it is when the chat arrives. */
  children: ReactNode;
}

/** The lobby or the game with the room's chat after it, and a way straight there that says what's new. */
export function WithChat({ chat: all, side, names, game, children, ...rest }: WithChatProps) {
  const { t } = useTranslation();
  const id = useId();
  const words = useTableWords(names, game);
  const cover = useCover();
  const chat = cover.covered && all ? openToAll(all) : all;
  const reading = useUnread(chat, rest.hiding.hidden);
  const count = chat?.channels.reduce((sum, { channel }) => sum + reading.unread(channel), 0) ?? 0;
  const [to, setTo] = useState<WhisperingTo>();
  const whispers = chat?.channels.find(({ neighbours, write }) => neighbours && write);
  const start = (seat: SeatId) => {
    if (!whispers) return;
    flushSync(() => {
      reading.choose(whispers.channel);
      setTo({ seat, name: words.seatName(seat) });
    });
    document.getElementById(id)?.parentElement?.querySelector("textarea")?.focus();
  };
  return (
    <WhisperTo value={whispers && { seats: whispers.neighbours?.seats ?? [], start }}>
      {chat ? (
        <Button className="chat__link" onClick={() => document.getElementById(id)?.focus()}>
          {t("chat.open", { count })}
        </Button>
      ) : null}
      {children}
      {chat ? (
        <Cover what={t("streaming.what.chat")} cover={cover}>
          {null}
        </Cover>
      ) : null}
      {chat ? (
        <ChatPanel
          id={id}
          chat={chat}
          side={cover.covered ? undefined : side}
          words={words}
          reading={reading}
          to={to}
          onTo={setTo}
          {...rest}
        />
      ) : null}
    </WhisperTo>
  );
}
