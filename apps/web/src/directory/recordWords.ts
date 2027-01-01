import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import type { Record } from "./generated/protocol";

/** Says whether someone comes to games they have a chair in, in a sentence or a few. */
export function useRecordWords() {
  const { t } = useTranslation();
  return useCallback(
    ({ experience, gave_up, absent }: Record) =>
      [
        t(`directory.record.experience.${experience}`),
        ...(gave_up > 0 ? [t("directory.record.gaveUp", { count: gave_up })] : []),
        ...(absent > 0 ? [t("directory.record.absent", { count: absent })] : []),
      ].join(" "),
    [t],
  );
}
