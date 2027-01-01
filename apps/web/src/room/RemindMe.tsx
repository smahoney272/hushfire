import { Button } from "@hushfire/ui";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import { LONG, now, type Clock } from "../board/Countdown";
import { instance } from "../instance";
import { calendarFile } from "../shared/calendar";
import { save } from "../shared/save";

/** How many minutes before a long timer ends its reminder is. */
const BEFORE = 60;

interface RemindMeProps {
  timer: Clock;
  room: string;
}

/** Saves when a long timer ends as a file for a calendar app, which reminds someone when this page is closed. */
export function RemindMe({ timer, room }: RemindMeProps) {
  const { t } = useTranslation();
  const id = useId();
  const { endsAt } = timer;
  if (endsAt === null || (timer.left ?? 0) <= LONG) return null;
  const add = () => {
    const at = now();
    // Not the room's own link, which lets anyone in who can read their calendar.
    const page = `${window.location.origin}/online`;
    const event = {
      // The same file again, once a timer has changed, takes the place of the one before.
      id: `${room.slice(0, 8)}-${timer.id}`,
      starts: endsAt,
      ends: endsAt,
      title: t("room.remind.event", { name: instance.identity.name }),
      about: page,
      page,
    };
    const file = {
      events: [event],
      kind: "Timers",
      name: instance.identity.name,
      origin: window.location.origin,
      now: at,
      reminds: BEFORE,
    };
    save(calendarFile(file), "text/calendar;charset=utf-8", t("room.remind.file"));
  };
  return (
    <div>
      <Button aria-describedby={id} onClick={add}>
        {t("room.remind.go")}
      </Button>
      <p id={id} className="hf-small board__muted">
        {t("room.remind.help")}
      </p>
    </div>
  );
}
