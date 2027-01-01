import type { Name } from "@hushfire/engine";
import type { RoleSheet as Sheet } from "@hushfire/engine/board";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { Wording } from "../game/wording";
import { RolePicture } from "./RolePicture";

/** The most of one token on a sheet. */
const MOST = 20;

interface TokenSheetProps {
  sheet: Sheet;
  /** The game, for its pack's pictures. */
  game: string;
  wording: Wording;
}

/**
 * Role tokens to print and cut out, for dealing by hand. They're all the same size and only in outline, so one
 * lying face down, or held up to the light, looks like any other.
 */
export function TokenSheet({ sheet, game, wording }: TokenSheetProps) {
  const { t } = useTranslation();
  const [counts, setCounts] = useState<Partial<Record<Name, number>>>({});
  const groups = [
    ...sheet.groups.map(({ name, roles }) => ({
      title: wording.name(sheet.groupedBy, name),
      roles,
    })),
    { title: t("roleSheet.dropIns"), roles: sheet.dropIns ?? [] },
  ];
  const kinds = groups.flatMap(({ title, roles }, group) =>
    roles.map((role) => ({
      role,
      title,
      group,
      name: wording.name("role", role),
      help: wording.help("role", role),
      count: counts[role] ?? 1,
    })),
  );
  return (
    <>
      <fieldset className="role-sheet__options">
        <legend className="hf-subheading">{t("roleSheet.tokens.counts")}</legend>
        <div className="role-sheet__counts">
          {kinds.map(({ role, name, count }) => (
            <label key={role} className="role-sheet__option">
              <input
                type="number"
                inputMode="numeric"
                min={0}
                max={MOST}
                value={count}
                onChange={({ target }) => {
                  const wanted = Math.trunc(target.valueAsNumber) || 0;
                  setCounts({ ...counts, [role]: Math.min(MOST, Math.max(0, wanted)) });
                }}
              />
              {name}
            </label>
          ))}
        </div>
      </fieldset>
      <section aria-labelledby="role-sheet-tokens">
        <h2 id="role-sheet-tokens" className="hf-heading">
          {t("roleSheet.tokens.title")}
        </h2>
        <ul className="role-sheet__tokens">
          {kinds.flatMap(({ role, name, title, group, help, count }) =>
            Array.from({ length: count }, (_, i) => (
              <li key={`${role}-${i}`} className="role-sheet__token">
                <RolePicture game={game} role={role} wording={wording} group={group} />
                <strong>{name}</strong>
                <span className="role-sheet__side">{title}</span>
                {help ? <span className="role-sheet__does">{help}</span> : null}
              </li>
            )),
          )}
        </ul>
      </section>
    </>
  );
}
