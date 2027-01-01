import type { Checklist } from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { Button, useAnnounce } from "@hushfire/ui";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";

interface ChangeNightProps {
  night: Checklist;
  names: (roles: string[]) => string;
  act: (action: Action) => void;
}

/** Moves the steps still to come tonight, or skips them. */
export function ChangeNight({ night, names, act }: ChangeNightProps) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const title = useRef<HTMLElement>(null);
  const changed = useRef(false);
  const open = night.slots.findIndex((slot) => slot.state === "open");
  const left = night.slots.flatMap((slot, at) =>
    slot.state === "to-come" ? [{ at, role: names(slot.roles) }] : [],
  );
  const now = left.map(({ role }) => role).join("|");
  useEffect(() => {
    // The button pressed may be gone, or now about another step.
    if (changed.current) title.current?.focus();
    changed.current = false;
  }, [now]);
  if (open < 0 || left.length === 0) return null;
  const change = (order: number[], said: string) => {
    changed.current = true;
    act({ "change-night": { slot: open, order } });
    announce(said);
  };
  const steps = left.map(({ at }) => at);
  return (
    <details className="board__more">
      <summary ref={title}>{t("board.night.change.title")}</summary>
      <p className="hf-small board__muted">{t("board.night.change.help")}</p>
      <ul className="board__told">
        {left.map(({ at, role }, i) => (
          <li key={at}>
            <span>{role}</span>
            {i > 0 ? (
              <Button
                aria-label={t("board.night.change.earlierLabel", { role })}
                onClick={() => {
                  const order = steps.filter((step) => step !== at);
                  order.splice(i - 1, 0, at);
                  change(order, t("board.night.change.moved", { role }));
                }}
              >
                {t("board.night.change.earlier")}
              </Button>
            ) : null}
            <Button
              aria-label={t("board.night.change.skipLabel", { role })}
              onClick={() =>
                change(
                  steps.filter((step) => step !== at),
                  t("board.night.change.skipped", { role }),
                )
              }
            >
              {t("board.night.change.skip")}
            </Button>
          </li>
        ))}
      </ul>
    </details>
  );
}
