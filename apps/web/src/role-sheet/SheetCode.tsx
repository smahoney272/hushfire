import { useTranslation } from "react-i18next";
import { sheetAddress, sheetPath } from "./links";
import { QrCode } from "./QrCode";
import "./role-sheet.css";

/**
 * The role sheet's QR code, for players at the table to open on their own phones without taking
 * a seat, and a link to open it here.
 */
export function SheetCode({
  game,
  leftOut,
}: {
  game: string;
  /** The roles a changed setup leaves out. */
  leftOut?: readonly string[] | undefined;
}) {
  const { t } = useTranslation();
  const address = sheetAddress(game, leftOut);
  return (
    <section className="role-sheet__code" aria-labelledby="role-sheet-code">
      <h2 id="role-sheet-code" className="hf-subheading">
        {t("roleSheet.code.title")}
      </h2>
      <p className="hf-small">{t("roleSheet.code.lead")}</p>
      <QrCode value={address} label={t("roleSheet.code.label", { address })} />
      <p>
        <a href={sheetPath(game, leftOut)} className="role-sheet__open">
          {t("roleSheet.code.open")}
        </a>
      </p>
    </section>
  );
}
