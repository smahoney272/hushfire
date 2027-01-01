import { useMemo } from "react";
import { useTranslation } from "react-i18next";

/** Says a time in seconds since 1970, in the app's language and this device's time zone. */
export function useWhen(): (seconds: number) => string {
  const { i18n } = useTranslation();
  return useMemo(() => {
    const format = new Intl.DateTimeFormat(i18n.language, {
      dateStyle: "medium",
      timeStyle: "short",
    });
    return (seconds) => format.format(new Date(seconds * 1000));
  }, [i18n.language]);
}
