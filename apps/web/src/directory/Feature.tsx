import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { featureListing } from "./api";
import type { ListingView } from "./generated/protocol";

/** Featuring a game in its space or group, or not any more, for whoever changes its settings. */
export function Feature({ listing, onChange }: { listing: ListingView; onChange: () => void }) {
  const { t } = useTranslation();
  const id = useId();
  const [problem, setProblem] = useState<SpaceRefused>();
  const { featured } = listing;
  const change = async () => {
    const answer = await featureListing(listing.id, !featured);
    setProblem(answer.ok ? undefined : answer.reason);
    if (answer.ok) onChange();
  };
  return (
    <div>
      <p id={`${id}-help`} className="hf-small board__muted">
        {t("directory.featured.help")}
      </p>
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      <Button aria-describedby={`${id}-help`} onClick={() => void change()}>
        {t(featured ? "directory.featured.stop" : "directory.featured.start")}
      </Button>
    </div>
  );
}
