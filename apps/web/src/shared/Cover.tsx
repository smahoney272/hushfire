import { Button } from "@hushfire/ui";
import { createContext, useContext, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

/** Whether other people can see this screen, as when it's streamed (ADR 0163). */
export const Streaming = createContext(false);

/** Whether other people can see this screen. */
export const useStreaming = () => useContext(Streaming);

/** Whether something private is covered now, and changing that. */
export interface Covering {
  /** Whether it can be covered at all, which is while other people can see the screen. */
  on: boolean;
  covered: boolean;
  change: () => void;
}

/** Covers something private while other people can see the screen, and again whenever `until` changes. */
export function useCover(until = ""): Covering {
  const on = useStreaming();
  const [shown, setShown] = useState<string>();
  const covered = on && shown !== until;
  return { on, covered, change: () => setShown(covered ? until : undefined) };
}

interface CoverProps {
  /** What it is, for the button that shows it. */
  what: string;
  cover: Covering;
  /** Whether it's a whole page, which has no other heading while it's covered. */
  page?: boolean;
  children: ReactNode;
}

/**
 * Something private, and a button to show it while other people can see the screen. What's covered isn't on the page at
 * all, so nothing of it can be seen, read out or found.
 */
export function Cover({ what, cover, page = false, children }: CoverProps) {
  const { t } = useTranslation();
  if (!cover.on) return children;
  // The button stays the same one, so it keeps the focus.
  return (
    <div className={page ? "board" : undefined}>
      {cover.covered && page ? <h1 className="hf-title">{t("streaming.page")}</h1> : null}
      {cover.covered ? <p>{t("streaming.covered")}</p> : null}
      <div className="board__buttons">
        <Button onClick={cover.change}>
          {t(cover.covered ? "streaming.show" : "streaming.cover", { what })}
        </Button>
      </div>
      {cover.covered ? null : children}
    </div>
  );
}
