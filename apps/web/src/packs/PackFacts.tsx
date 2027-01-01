import { useTranslation } from "react-i18next";
import type { PackAbout } from "./generated/protocol";
import { useList } from "../shared/formats";

/** What a pack says about itself, for someone deciding whether to have it here. */
export function PackFacts({ pack, games }: { pack: PackAbout; games: string[] }) {
  const { t } = useTranslation();
  const list = useList();
  const { adapted } = pack;
  return (
    <dl className="console__facts">
      <div>
        <dt>{t("packs.version")}</dt>
        <dd>{pack.version}</dd>
      </div>
      <div>
        <dt>{t("packs.games")}</dt>
        <dd>{list(games, "beside")}</dd>
      </div>
      <div>
        <dt>{t("packs.rating")}</dt>
        <dd>{t(`game.rating.${pack.rating}`)}</dd>
      </div>
      <div>
        <dt>{t("packs.contains")}</dt>
        <dd>
          {pack.contains.length === 0
            ? t("packs.nothing")
            : list(
                pack.contains.map((tag) => t(`game.contains.${tag}`)),
                "beside",
              )}
        </dd>
      </div>
      <div>
        <dt>{t("packs.licence")}</dt>
        <dd>{pack.licence}</dd>
      </div>
      <div>
        <dt>{t("packs.from")}</dt>
        <dd>{adapted ? t("packs.adapted", { ...adapted }) : t("packs.original")}</dd>
      </div>
      {pack.scripts.length > 0 && (
        <div>
          <dt>{t("packs.scripts")}</dt>
          <dd>
            <p>{t("packs.scriptsMean")}</p>
            {pack.scripts.map(({ name, source }) => (
              <details key={name}>
                <summary>{name}</summary>
                <pre className="packs__script" tabIndex={0}>
                  <code>{source}</code>
                </pre>
              </details>
            ))}
          </dd>
        </div>
      )}
    </dl>
  );
}
