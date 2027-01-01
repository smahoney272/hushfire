import { Link, useParams } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { packsAt } from "../packs/api";
import type { SpacePack } from "../packs/generated/protocol";
import { PackManager } from "../packs/PackManager";
import { usePageTitle } from "../shared/usePageTitle";
import { spaceAt } from "./api";
import type { SpaceRefused } from "./generated/protocol";
import { SharePack } from "./SharePack";
import { SpaceProblem } from "./SpaceProblem";
import { WantedPacks } from "./WantedPacks";
import "../board/board.css";

/** What's at `/spaces/$space/packs`: the space's own game packs, for whoever may add them. */
export function SpacePacksRoute() {
  const id = useParams({
    strict: false,
    select: (params: { space?: string }) => params.space ?? "",
  });
  return <SpacePacksScreen key={id} id={id} />;
}

function SpacePacksScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  usePageTitle(t("packs.title"));
  const packs = useMemo(() => packsAt<SpaceRefused, SpacePack>(`${spaceAt(id)}/packs`), [id]);
  const [asked, setAsked] = useState(0);
  return (
    <div className="board">
      <h1 className="hf-title">{t("packs.title")}</h1>
      <p>{t("packs.lead_place")}</p>
      <PackManager
        packs={packs}
        inSpace
        explain={(reason) => t(`spaces.problem.${reason}`)}
        problem={(reason, retry) => <SpaceProblem reason={reason} onRetry={retry} />}
        more={(pack, name, again) => (
          <SharePack at={spaceAt(id)} pack={pack} name={name} onChanged={again} />
        )}
        onAsked={() => setAsked((times) => times + 1)}
      />
      <WantedPacks at={spaceAt(id)} asked={asked} />
      <h2 className="hf-heading">{t("maker.title")}</h2>
      <p>{t("packs.makeLead")}</p>
      <div className="board__buttons">
        <Link
          to="/spaces/$space/packs/make"
          params={{ space: id }}
          className="hf-button hf-button--secondary"
        >
          {t("packs.make")}
        </Link>
      </div>
      <div className="board__buttons">
        <Link to="/spaces/$space" params={{ space: id }} className="hf-button hf-button--secondary">
          {t("packs.back")}
        </Link>
      </div>
    </div>
  );
}
