import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { save } from "../shared/save";
import { calendarOf } from "./calendarFile";
import type { ListingView } from "./generated/protocol";
import { Field } from "./ListingFields";
import { useListingWords } from "./words";

/** How many minutes before a game its reminder can be. */
const befores = [15, 60, 24 * 60];

/** Saves games as a file for a calendar app. */
export function SaveToCalendar({
  listings,
  now,
}: {
  listings: readonly ListingView[];
  /** In seconds since 1970. */
  now: number;
}) {
  const { t } = useTranslation();
  const id = useId();
  const words = useListingWords();
  const [reminds, setReminds] = useState(60);
  const file = () => {
    const calendar = {
      listings,
      now,
      reminds: reminds || undefined,
      name: instance.identity.name,
      origin: window.location.origin,
    };
    save(calendarOf(calendar), "text/calendar;charset=utf-8", t("directory.calendar.file"));
  };
  return (
    <div className="board__fix">
      <p id={id} className="hf-small board__muted">
        {t("directory.calendar.saveHelp")}
      </p>
      <Field id={`${id}-reminds`} label={t("directory.calendar.reminds")}>
        <select
          id={`${id}-reminds`}
          value={reminds}
          onChange={(event) => setReminds(Number(event.target.value))}
        >
          <option value={0}>{t("directory.calendar.never")}</option>
          {befores.map((minutes) => (
            <option key={minutes} value={minutes}>
              {t("directory.calendar.before_start", { long: words.long(minutes) })}
            </option>
          ))}
        </select>
      </Field>
      <div className="board__buttons">
        <Button aria-describedby={id} onClick={file}>
          {t("directory.calendar.save", { count: listings.length })}
        </Button>
      </div>
    </div>
  );
}
