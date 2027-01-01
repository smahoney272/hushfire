import type { SeatId } from "@hushfire/engine";
import type { PromptWords } from "@hushfire/ui";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { Wording } from "./wording";

/** The app's own words around a prompt. */
export function usePromptWords(wording: Wording, seatName: (seat: SeatId) => string): PromptWords {
  const { t } = useTranslation();
  return useMemo(
    () => ({
      yes: t("prompt.yes"),
      no: t("prompt.no"),
      confirm: t("prompt.confirm"),
      pick: (least, most) =>
        least === most ? t("prompt.pick", { most }) : t("prompt.pickBetween", { least, most }),
      together: (seats, by) => {
        const names = wording.list(seats.map(seatName));
        return by === undefined
          ? t("prompt.together", { names })
          : t("prompt.togetherBy", { names, by: seatName(by) });
      },
      characters: (count, most) => t("prompt.characters", { count, most }),
      unavailable: t("prompt.unavailable"),
    }),
    [seatName, t, wording],
  );
}
