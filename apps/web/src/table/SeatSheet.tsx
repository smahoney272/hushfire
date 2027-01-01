import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import type { TableSeat } from "./model";

interface SeatSheetProps {
  seat: TableSeat;
  onClose: () => void;
  children: ReactNode;
}

/**
 * More about one player, over the bottom of a phone's screen. The game goes on behind it and is still
 * read out, so it isn't modal: it closes when focus goes anywhere else, so it never covers what
 * someone has moved to.
 */
export function SeatSheet({ seat, onClose, children }: SeatSheetProps) {
  const { t } = useTranslation();
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const opener = useRef<Element>(null);
  useEffect(() => {
    // React runs this twice in development, when the heading already has the focus.
    if (document.activeElement !== heading.current) opener.current = document.activeElement;
    heading.current?.focus();
  }, []);
  const close = () => {
    onClose();
    if (opener.current instanceof HTMLElement) opener.current.focus();
  };
  // At the end of the page, because a container query's box would hold it otherwise.
  return createPortal(
    <div
      className="sheet hf-paper"
      role="dialog"
      aria-labelledby={id}
      onKeyDown={(event) => {
        if (event.key === "Escape") close();
      }}
      onBlur={({ currentTarget, relatedTarget }) => {
        if (relatedTarget && !currentTarget.contains(relatedTarget)) onClose();
      }}
    >
      <div className="sheet__head">
        <h2 ref={heading} id={id} className="hf-heading" tabIndex={-1}>
          {seat.name}
        </h2>
        <Button onClick={close}>{t("table.sheet.close")}</Button>
      </div>
      <p>{[seat.pronouns, seat.status].filter(Boolean).join(" · ")}</p>
      {children}
    </div>,
    document.body,
  );
}
