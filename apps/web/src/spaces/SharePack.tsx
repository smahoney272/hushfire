import { Button } from "@hushfire/ui";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { askForAll } from "../packs/api";
import type { SpacePack } from "../packs/generated/protocol";
import type { SpaceRefused } from "./generated/protocol";

interface SharePackProps {
  /** Where the server has the space. */
  at: string;
  pack: SpacePack;
  name: string;
  /** Looks the packs up again, and says this if it isn't one of the space's any more. */
  onChanged: (gone: string) => Promise<void>;
}

/** Asks the people who run the site to offer a space's pack to everyone, and says how that's going. Someone who's
 * trusted offers it themselves. */
export function SharePack({ at, pack, name, onChanged }: SharePackProps) {
  const { t } = useTranslation();
  const [problem, setProblem] = useState<SpaceRefused>();
  const busy = useRef(false);
  const waiting = pack.asked?.at === "waiting";
  const change = async () => {
    if (busy.current) return;
    busy.current = true;
    const answer = await askForAll(at, pack.id, !waiting);
    setProblem(answer.ok ? undefined : answer.reason);
    if (answer.ok) await onChanged(t("packs.share.offered", { name }));
    busy.current = false;
  };
  const offer = pack.trusted ? "packs.share.offer" : "packs.share.ask";
  return (
    <>
      <p role="status">{waiting ? t("packs.share.waiting") : null}</p>
      {pack.asked?.at === "refused" ? (
        <p>{t("packs.share.refused", { because: pack.asked.because })}</p>
      ) : null}
      {pack.trusted && !waiting ? <p>{t("packs.share.trusted")}</p> : null}
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button onClick={() => void change()}>
          {t(waiting ? "packs.share.stop" : offer, { name })}
        </Button>
      </div>
    </>
  );
}
