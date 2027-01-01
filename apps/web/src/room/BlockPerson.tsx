import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { BlockRefused } from "./generated/protocol";

/** What became of blocking someone. */
export type Blocking = "blocked" | BlockRefused;

interface BlockPersonProps {
  name: string;
  block: () => Promise<Blocking>;
  /** Whether the room has voice, which a block cuts both ways. */
  voice?: boolean | undefined;
}

/**
 * Blocking someone, which says first what it does and doesn't do (ADR 0047). Nobody else is told, so
 * nothing here is announced to anyone but the person doing it.
 */
export function BlockPerson({ name, block, voice }: BlockPersonProps) {
  const { t } = useTranslation();
  const id = useId();
  const [outcome, setOutcome] = useState<Blocking>();
  const [busy, setBusy] = useState(false);
  const told = useRef<HTMLParagraphElement>(null);
  const blocked = outcome === "blocked";
  // The button they pressed is gone.
  useEffect(() => {
    if (blocked) told.current?.focus();
  }, [blocked]);

  return (
    <section aria-labelledby={`${id}-title`}>
      <h3 id={`${id}-title`} className="hf-small account__minor">
        {t("block.title", { name })}
      </h3>
      {blocked ? (
        <p ref={told} tabIndex={-1}>
          {t("block.done", { name })} {t("block.written", { name })}
          {voice ? ` ${t("block.voice", { name })}` : null}
        </p>
      ) : (
        <>
          <p>
            {t("block.about", { name })} {t("block.written", { name })}
          </p>
          {voice ? <p>{t("block.voice", { name })}</p> : null}
          {outcome ? (
            <p role="alert" className="board__problem">
              {t(`block.refused.${outcome}`, { name })}
            </p>
          ) : null}
          <div className="board__buttons">
            <Button
              disabled={busy}
              onClick={() => {
                setBusy(true);
                void block().then((became) => {
                  setBusy(false);
                  setOutcome(became);
                });
              }}
            >
              {t("block.go", { name })}
            </Button>
          </div>
        </>
      )}
    </section>
  );
}
