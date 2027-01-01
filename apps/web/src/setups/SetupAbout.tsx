import { useTranslation } from "react-i18next";
import { ChangeList } from "../game/setup/ChangeList";
import { isChanged } from "../game/setup/changes";
import { createWording } from "../game/wording";
import type { KeptSetup } from "./generated/protocol";

/** What a kept setup changes, or that it changes nothing. */
export function SetupAbout({ setup: { game, modifiers, changes } }: { setup: KeptSetup }) {
  const { t, i18n } = useTranslation();
  const wording = createWording(() => "", game, i18n.language);
  const names = modifiers.map((id) => wording.name("modifier", id));
  return (
    <>
      {names.length > 0 ? (
        <p className="hf-small">{t("setups.modifiers", { names: wording.list(names) })}</p>
      ) : null}
      {isChanged(changes) ? <ChangeList changes={changes} wording={wording} /> : null}
    </>
  );
}
