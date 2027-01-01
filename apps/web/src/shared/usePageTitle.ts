import { useEffect } from "react";
import { useTranslation } from "react-i18next";

/** Sets the document title to "Page · Instance". */
export function usePageTitle(page: string): void {
  const { t } = useTranslation();
  useEffect(() => {
    document.title = t("app.pageTitle", { page });
  }, [page, t]);
}
