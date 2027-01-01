/**
 * A polite live region for game events (ADR 0005). Screen readers hear the same sentence that
 * sighted players read.
 */
import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";

type Announce = (message: string) => void;

const AnnounceContext = createContext<Announce | null>(null);

/** Provides {@link useAnnounce} and renders the live region. */
export function AnnouncerProvider({ children }: { children: ReactNode }) {
  const [message, setMessage] = useState({ text: "", n: 0 });
  const announce = useCallback<Announce>((text) => {
    // A counter makes a repeated message a new node, so it is read again.
    setMessage((prev) => ({ text, n: prev.n + 1 }));
  }, []);
  const value = useMemo(() => announce, [announce]);
  return (
    <AnnounceContext.Provider value={value}>
      {children}
      <div className="hf-visually-hidden" role="status" aria-live="polite" aria-atomic="true">
        <span key={message.n}>{message.text}</span>
      </div>
    </AnnounceContext.Provider>
  );
}

/** Returns a function that announces a message to screen readers. */
export function useAnnounce(): Announce {
  const announce = useContext(AnnounceContext);
  if (!announce) throw new Error("useAnnounce needs an AnnouncerProvider");
  return announce;
}
