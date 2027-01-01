import { Link, useParams } from "@tanstack/react-router";
import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { packsAt } from "../packs/api";
import type { SpacePack } from "../packs/generated/protocol";
import { PackMaker } from "../packs/maker/PackMaker";
import { usePageTitle } from "../shared/usePageTitle";
import { spaceAt } from "./api";
import type { SpaceRefused } from "./generated/protocol";
import "../board/board.css";

/** What's at `/spaces/$space/packs/make`: a form for new roles, for whoever may add the space's packs. */
export function PackMakerRoute() {
  const id = useParams({
    strict: false,
    select: (params: { space?: string }) => params.space ?? "",
  });
  return <PackMakerScreen key={id} id={id} />;
}

function PackMakerScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  usePageTitle(t("maker.title"));
  const packs = useMemo(() => packsAt<SpaceRefused, SpacePack>(`${spaceAt(id)}/packs`), [id]);
  const [added, setAdded] = useState<string>();
  const done = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (added !== undefined) done.current?.focus();
  }, [added]);
  return (
    <div className="board">
      <h1 className="hf-title">{t("maker.title")}</h1>
      {added === undefined ? (
        <>
          <p>{t("maker.lead")}</p>
          <PackMaker
            packs={packs}
            explain={(reason) => t(`spaces.problem.${reason}`)}
            onInstalled={setAdded}
          />
        </>
      ) : (
        <p ref={done} tabIndex={-1}>
          {t("packs.done_place", { name: added })}
        </p>
      )}
      <div className="board__buttons">
        <Link
          to="/spaces/$space/packs"
          params={{ space: id }}
          className="hf-button hf-button--secondary"
        >
          {t("maker.back")}
        </Link>
      </div>
    </div>
  );
}
