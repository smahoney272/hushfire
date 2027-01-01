import { useAnnounce } from "@hushfire/ui";
import { useLocation } from "@tanstack/react-router";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import type { NewsItem } from "../directory/generated/protocol";
import { fetchNews, sayNewsSeen } from "./api";

/** How often the server is asked, in milliseconds. */
const EVERY = 60_000;

interface News {
  /** Whether there's news here at all: it's for someone signed in. */
  on: boolean;
  /** What's happened, or nothing until that's known. */
  items: NewsItem[] | undefined;
  /** Those that were new when the page of news was opened. */
  fresh: ReadonlySet<string>;
  /** Says everything here has been seen, and keeps which of it was new. */
  see: () => void;
  /** Forgets which was new. */
  leave: () => void;
}

const Context = createContext<News | null>(null);
const none: ReadonlySet<string> = new Set();

const unseen = (items: NewsItem[]) => items.filter((item) => !item.seen).map((item) => item.id);

/** Keeps up with what's happened that whoever is signed in would want to know. */
export function NewsProvider({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  const say = useAnnounce();
  const here = useLocation({ select: (location) => location.pathname });
  const { state } = useAccount();
  const who = state.status === "signed-in" ? state.account.id : undefined;
  const on = who !== undefined;
  const [held, setHeld] = useState<{ who: string; items: NewsItem[] }>();
  const [fresh, setFresh] = useState(none);
  const heard = useRef<{ who: string; ids: Set<string> }>(undefined);

  useEffect(() => {
    if (!on) return;
    let live = true;
    const look = () => {
      if (document.visibilityState === "hidden") return;
      void fetchNews().then((items) => {
        if (!live || !items) return;
        setHeld({ who, items });
        const ids = unseen(items);
        // What was there already is counted beside the link. Only what comes in later is said.
        if (heard.current?.who === who) {
          const known = heard.current.ids;
          const count = ids.filter((id) => !known.has(id)).length;
          if (count > 0) say(t("news.came", { count }));
        }
        heard.current = { who, ids: new Set(ids) };
      });
    };
    look();
    const timer = setInterval(look, EVERY);
    document.addEventListener("visibilitychange", look);
    return () => {
      live = false;
      clearInterval(timer);
      document.removeEventListener("visibilitychange", look);
    };
  }, [on, who, here, say, t]);

  const items = held?.who === who ? held?.items : undefined;
  const see = useCallback(() => {
    const ids = unseen(items ?? []);
    if (ids.length === 0) return;
    setFresh((known) => new Set([...known, ...ids]));
    void sayNewsSeen(ids).then((answer) => {
      if (!answer.ok) return;
      const seen = (item: NewsItem) => (ids.includes(item.id) ? { ...item, seen: true } : item);
      setHeld((now) => now && { ...now, items: now.items.map(seen) });
    });
  }, [items]);
  const leave = useCallback(() => setFresh(none), []);

  const news = useMemo(() => ({ on, items, fresh, see, leave }), [on, items, fresh, see, leave]);
  return <Context.Provider value={news}>{children}</Context.Provider>;
}

/** What's happened that whoever is signed in would want to know. */
export function useNews(): News {
  const news = useContext(Context);
  if (!news) throw new Error("useNews needs a NewsProvider");
  return news;
}
