import { Button } from "@hushfire/ui";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

interface SureProps {
  lead: string;
  /** The first button. */
  ask: string;
  /** The one that does it. */
  sure: string;
  onSure: () => void;
}

/** Something that takes a second press, because it can't be undone. */
export function Sure({ lead, ask, sure, onSure }: SureProps) {
  const { t } = useTranslation();
  const [asking, setAsking] = useState(false);
  const buttons = useRef<HTMLDivElement>(null);
  const moved = useRef(false);
  // The button they pressed is gone, so go to the one in its place.
  useEffect(() => {
    if (moved.current) buttons.current?.querySelector("button")?.focus();
  }, [asking]);
  const turn = (on: boolean) => {
    moved.current = true;
    setAsking(on);
  };
  return (
    <>
      <p>{lead}</p>
      <div ref={buttons} className="board__buttons">
        {asking ? (
          <>
            <Button onClick={() => turn(false)}>{t("spaces.keep")}</Button>
            <Button
              onClick={() => {
                turn(false);
                onSure();
              }}
            >
              {sure}
            </Button>
          </>
        ) : (
          <Button onClick={() => turn(true)}>{ask}</Button>
        )}
      </div>
    </>
  );
}
