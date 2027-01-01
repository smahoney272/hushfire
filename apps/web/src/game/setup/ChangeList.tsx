import type { SetupChanges } from "@hushfire/engine/board";
import { useTranslation } from "react-i18next";
import type { Wording } from "../wording";
import { isChanged } from "./changes";
import "./setup.css";

/** What's changed of a setup, for everyone who'll play it. */
export function ChangeList({ changes, wording }: { changes: SetupChanges; wording: Wording }) {
  const { t } = useTranslation();
  const { players, without = [], copies = {}, counts = {} } = changes;
  const role = (id: string) => wording.name("role", id);
  return (
    <ul className="setup__changes">
      {players ? <li>{t("game.setup.changed.players", players)}</li> : null}
      {without.length > 0 ? (
        <li>{t("game.setup.changed.without", { roles: wording.list(without.map(role)) })}</li>
      ) : null}
      {Object.entries(copies).map(([id, most]) => (
        <li key={id}>{t("game.setup.changed.copies", { role: role(id), most })}</li>
      ))}
      {Object.entries(counts).map(([at, row]) => {
        const each = Object.entries(row).map(([category, number]) =>
          t("game.setup.changed.count", { number, category: wording.name("category", category) }),
        );
        return (
          <li key={at}>
            {t("game.setup.changed.counts", { players: at, counts: wording.list(each) })}
          </li>
        );
      })}
    </ul>
  );
}

/** What's changed of the setup being played, to open when someone needs reminding. */
export function ChangesInPlay({
  changes = {},
  wording,
}: {
  changes: SetupChanges | undefined;
  wording: Wording;
}) {
  const { t } = useTranslation();
  if (!isChanged(changes)) return null;
  return (
    <details className="board__more" data-part="setup">
      <summary>{t("game.setup.changed.title")}</summary>
      <ChangeList changes={changes} wording={wording} />
    </details>
  );
}
