import { useTranslation } from "react-i18next";
import type { Comfort } from "./generated/protocol";
import { comforts } from "./words";

/** What makes a game easier to play, as short tags. */
export function Comforts({ given }: { given: readonly Comfort[] }) {
  const { t } = useTranslation();
  if (given.length === 0) return null;
  return (
    <ul className="directory__comforts" aria-label={t("directory.comfort.title")}>
      {comforts
        .filter((comfort) => given.includes(comfort))
        .map((comfort) => (
          <li key={comfort}>{t(`directory.comfort.${comfort}`)}</li>
        ))}
    </ul>
  );
}
