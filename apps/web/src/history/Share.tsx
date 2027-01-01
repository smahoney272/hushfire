import { Button, useAnnounce } from "@hushfire/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { LinkToShare } from "../shared/LinkToShare";
import type { Answer } from "../spaces/api";
import type { Sharing, SpaceRefused } from "../spaces/generated/protocol";

interface ShareProps {
  sharing: Sharing;
  /** Makes the link, or turns it off. */
  onShare: (shared: boolean) => Promise<Answer<null>>;
}

/** Sharing a game with anyone who has its link, for those who were in it (ADR 0156). */
export function Share({ sharing: { link }, onShare }: ShareProps) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const [problem, setProblem] = useState<SpaceRefused>();
  const share = async (shared: boolean) => {
    const answer = await onShare(shared);
    setProblem(answer.ok ? undefined : answer.reason);
    if (answer.ok) announce(t(shared ? "recap.share.made" : "recap.share.stopped"));
  };
  return (
    <section className="spaces__part" aria-labelledby="recap-share">
      <h2 id="recap-share" className="hf-heading">
        {t("recap.share.title")}
      </h2>
      {link === null ? (
        <p className="history__narrow">{t("recap.share.lead")}</p>
      ) : (
        <LinkToShare
          url={`${window.location.origin}/recaps/${link}`}
          label={t("recap.share.label")}
          help={t("recap.share.help")}
        />
      )}
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button onClick={() => void share(link === null)}>
          {t(link === null ? "recap.share.make" : "recap.share.stop")}
        </Button>
      </div>
    </section>
  );
}
