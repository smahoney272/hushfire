import type { Prompt, View } from "@hushfire/engine";
import { useEffect, useRef, useState, type FocusEvent, type RefObject } from "react";
import { useAskShown } from "../settings/SettingsProvider";
import { useNarrow } from "../shared/useNarrow";

/** Whether the game is waiting for an answer to this. */
const waiting = ({ standing, current }: Prompt) => standing === "asked" && current === undefined;

interface Focus {
  /** Whether only what the game is waiting for is shown. */
  on: boolean;
  /** Goes back to the table without answering, until the next thing is asked. */
  leave: () => void;
  /** The heading of what's asked. */
  heading: RefObject<HTMLHeadingElement | null>;
  /** For the whole screen, to know where someone is on it. */
  follow: {
    onFocus: (event: FocusEvent) => void;
    onBlur: () => void;
  };
}

/**
 * Focus mode (table.md section 5): on a phone, what the game is waiting for takes over the screen
 * until it's answered. It waits for someone who's writing a note, never moves the page under someone
 * writing in the chat, and only moves the keyboard's focus if what had it has gone. A setting turns it
 * off, and while the answer is covered it stays off, since taking over the screen would say who's asked.
 */
export function useFocus({ table, you }: View, covered = false): Focus {
  const narrow = useNarrow();
  const shown = useAskShown();
  const heading = useRef<HTMLHeadingElement>(null);
  const at = useRef<Element>(null);
  const [noting, setNoting] = useState(false);
  const [left, setLeft] = useState<readonly string[]>([]);
  const asked = (you?.prompts ?? []).filter(waiting).map(({ id }) => id);
  const playing = table.status === "playing" && table.paused === undefined;
  const wanted = narrow && shown === "alone" && playing && asked.some((id) => !left.includes(id));
  const on = wanted && !noting && !covered;
  useEffect(() => {
    if (!on) return;
    if (at.current && (!at.current.isConnected || at.current.closest("[hidden]"))) {
      at.current = null;
      heading.current?.focus();
    } else if (!document.activeElement?.matches("input, textarea, select")) {
      heading.current?.scrollIntoView();
    }
  }, [on]);
  return {
    on,
    leave: () => setLeft(asked),
    heading,
    follow: {
      onFocus: ({ target }) => {
        at.current = target;
        setNoting(target.matches("input, textarea, select") && !target.closest(".board__now"));
      },
      onBlur: () => {
        at.current = null;
        setNoting(false);
      },
    },
  };
}
