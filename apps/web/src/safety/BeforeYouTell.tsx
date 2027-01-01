import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { safeLink } from "../instance/served";
import { missing } from "./published";
import "./safety.css";
import { listIn } from "../shared/formats";

const toRead = ["terms", "privacy", "community_rules"] as const;

/**
 * Goes where someone is about to tell the instance about themself: what they can read first, and
 * what its operator hasn't published. It never stops anyone.
 */
export function BeforeYouTell() {
  const { t, i18n } = useTranslation();
  const links = toRead.filter((key) => instance.links[key]);
  const items = missing().map((key) => t(`safety.who.missingItem.${key}`));
  const list = listIn(i18n.language, items, "or");
  return (
    <>
      {items.length > 0 ? (
        <p className="safety__untold hf-paper">{t("safety.who.untold", { list })}</p>
      ) : null}
      {links.length > 0 ? (
        <div>
          <p>{t("safety.who.read")}</p>
          <ul className="safety__read">
            {links.map((key) => (
              <li key={key}>
                <a href={safeLink(instance.links[key])}>{t(`footer.${key}`)}</a>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </>
  );
}
