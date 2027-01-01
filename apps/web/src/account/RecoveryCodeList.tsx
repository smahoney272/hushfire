import { useTranslation } from "react-i18next";

/** Recovery codes, shown once. */
export function RecoveryCodeList({ codes }: { codes: string[] }) {
  const { t } = useTranslation();
  return (
    <div role="region" aria-label={t("account.recovery.new")} className="account__codes">
      <p role="alert">{t("account.recovery.once")}</p>
      <ol className="account__code-list">
        {codes.map((code) => (
          <li key={code} className="account__code">
            {code}
          </li>
        ))}
      </ol>
    </div>
  );
}
