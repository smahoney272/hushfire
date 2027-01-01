import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";

/** What's at the directory's addresses on an instance without one. */
export function NoDirectory() {
  const { t } = useTranslation();
  usePageTitle(t("directory.title"));
  return (
    <div className="board">
      <h1 className="hf-title">{t("directory.title")}</h1>
      <p>{t("directory.off")}</p>
    </div>
  );
}
