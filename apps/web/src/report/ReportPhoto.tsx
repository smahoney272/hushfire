import { useTranslation } from "react-i18next";
import { sendPhotoReport } from "./api";
import type { Category } from "./generated/protocol";
import { ReportForm } from "./ReportForm";

const categories: readonly Category[] = [
  "intimate-images",
  "identity-harassment",
  "abuse",
  "threats",
  "child-safety",
  "underage",
  "spam",
  "other",
];

/** Reporting someone's photo where there's no room to report them in. They aren't told. */
export function ReportPhoto({ photo, name }: { photo: string; name: string }) {
  const { t } = useTranslation();
  return (
    <details className="board__more">
      <summary>{t("report.photo.title", { name })}</summary>
      <p>{t("report.photo.lead")}</p>
      <ReportForm
        categories={categories}
        most={1000}
        needsWords={false}
        send={(category, words) => sendPhotoReport(photo, { category, words })}
      >
        {null}
      </ReportForm>
    </details>
  );
}
