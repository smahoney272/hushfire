import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { useStreaming } from "../shared/Cover";
import { useNews } from "./NewsProvider";

/** The way to the news, with how much of it is new. */
export function NewsLink() {
  const { t } = useTranslation();
  const { on, items } = useNews();
  const streaming = useStreaming();
  if (!on) return null;
  const count = streaming ? 0 : (items?.filter((item) => !item.seen).length ?? 0);
  return (
    <li>
      <Link to="/news">{t("nav.news", { count })}</Link>
    </li>
  );
}
