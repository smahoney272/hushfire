import { Button } from "@hushfire/ui";
import { useLayoutEffect, useRef, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

/** How close to the end still counts as reading the latest, in pixels. */
const NEAR = 48;

interface MessagesProps<Message extends { id: string }> {
  messages: Message[];
  /** What they are, for someone who can't see where they're shown. */
  label: string;
  /** Asks for those before the first, if there are any. */
  earlier: ((before: string) => void) | undefined;
  children: (message: Message) => ReactNode;
}

/**
 * The messages of one channel. It stays at the latest while someone reads there, and stays put while they
 * read further back, whether newer messages come after or earlier ones before.
 */
export function Messages<Message extends { id: string }>({
  messages,
  label,
  earlier,
  children,
}: MessagesProps<Message>) {
  const { t } = useTranslation();
  const box = useRef<HTMLDivElement>(null);
  const was = useRef({ first: "", fromEnd: 0, atEnd: true });
  const first = messages[0]?.id ?? "";
  useLayoutEffect(() => {
    const it = box.current;
    if (!it) return;
    const { atEnd, fromEnd, first: before } = was.current;
    if (atEnd) it.scrollTop = it.scrollHeight;
    else if (before !== first) it.scrollTop = it.scrollHeight - fromEnd;
    was.current.first = first;
    was.current.fromEnd = it.scrollHeight - it.scrollTop;
  }, [first, messages.length]);
  return (
    <div
      ref={box}
      className="chat__messages"
      role="region"
      aria-label={label}
      // It scrolls, so it has to be reachable by keyboard.
      tabIndex={0}
      onScroll={({ currentTarget: it }) => {
        const fromEnd = it.scrollHeight - it.scrollTop;
        was.current = { ...was.current, fromEnd, atEnd: fromEnd - it.clientHeight < NEAR };
      }}
    >
      {earlier && first !== "" ? (
        <Button
          onClick={() => {
            earlier(first);
            // The button may go once there are no more.
            box.current?.focus();
          }}
        >
          {t("chat.earlier")}
        </Button>
      ) : null}
      {messages.length === 0 ? (
        <p className="board__muted">{t("chat.empty")}</p>
      ) : (
        <ol className="chat__list">{messages.map(children)}</ol>
      )}
    </div>
  );
}
