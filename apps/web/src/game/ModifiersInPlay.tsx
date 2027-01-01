import type { Name } from "@hushfire/engine";
import { useTranslation } from "react-i18next";
import { ModifierList } from "./ModifierList";
import type { Wording } from "./wording";

/** The rule changes a game is being played with, to open when someone needs reminding. */
export function ModifiersInPlay({
  modifiers = [],
  wording,
}: {
  modifiers: readonly Name[] | undefined;
  wording: Wording;
}) {
  const { t } = useTranslation();
  if (modifiers.length === 0) return null;
  return (
    <details className="board__more" data-part="modifiers">
      <summary>{t("game.modifiers.playing")}</summary>
      <ModifierList modifiers={modifiers} wording={wording} />
    </details>
  );
}
