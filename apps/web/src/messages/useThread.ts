import { useAnnounce } from "@hushfire/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import type { MessageRefused } from "../spaces/generated/protocol";
import type { Answer } from "./api";

/** How often the server is asked while someone looks at it, in milliseconds. */
const EVERY = 5_000;

interface Thread<Message> {
  messages: Message[];
  earlier: boolean;
}

/** Where a thread's messages come from. Keep it the same from one render to the next. */
export interface Source<Message, View extends Thread<Message>> {
  fetch: (before?: string) => Promise<Answer<View>>;
  /** Notes that they've read this far. */
  read: (message: string) => unknown;
  /** Whether a message is from the other side. */
  theirs: (message: Message, view: View) => boolean;
  /** What to say when something comes in. */
  came: (view: View) => string;
}

/** The messages known so far with the latest page put at their end. */
export function joined<Message extends { id: string }>(
  known: Message[],
  latest: Message[],
): Message[] {
  const from = known.findIndex(({ id }) => id === latest[0]?.id);
  return from < 0 ? latest : [...known.slice(0, from), ...latest];
}

/** What was written as it stands, kept up with while it's on screen. */
export function useThread<Message extends { id: string }, View extends Thread<Message>>({
  fetch,
  read,
  theirs,
  came,
}: Source<Message, View>) {
  const say = useAnnounce();
  const [view, setView] = useState<View>();
  const [problem, setProblem] = useState<MessageRefused>();
  const heard = useRef<string>(undefined);

  const look = useCallback(
    () =>
      fetch().then((answer) => {
        if (!answer.ok) {
          setProblem(answer.reason);
          return;
        }
        setProblem(undefined);
        const now = answer.value;
        setView((was) => {
          const messages = joined(was?.messages ?? [], now.messages);
          const kept = messages.length > now.messages.length;
          return { ...now, messages, earlier: kept ? (was?.earlier ?? now.earlier) : now.earlier };
        });
        const last = now.messages.findLast((message) => theirs(message, now))?.id;
        if (last === undefined || last === heard.current) return;
        // What was there already is read from the page. Only what comes in later is said.
        if (heard.current !== undefined) say(came(now));
        heard.current = last;
        void read(last);
      }),
    [fetch, read, theirs, came, say],
  );
  useEffect(() => {
    const seen = () => {
      if (document.visibilityState !== "hidden") void look();
    };
    seen();
    const timer = setInterval(seen, EVERY);
    document.addEventListener("visibilitychange", seen);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", seen);
    };
  }, [look]);

  const earlier = useCallback(
    (before: string) => {
      void fetch(before).then((answer) => {
        if (!answer.ok) return;
        const { messages, earlier } = answer.value;
        setView((was) => was && { ...was, messages: [...messages, ...was.messages], earlier });
      });
    },
    [fetch],
  );
  return { view, problem, look, earlier };
}
