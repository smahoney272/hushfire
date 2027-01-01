import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { followFrom } from "./api";
import type { FollowWhat, ListingView } from "./generated/protocol";

const each: readonly FollowWhat[] = ["person", "space"];

/** Hearing of other games like this one: from whoever runs it, or in its space. Nobody is told who follows them. */
export function Follow({ listing }: { listing: ListingView }) {
  const { t } = useTranslation();
  const [follows, setFollows] = useState(listing.follows);
  const [said, setSaid] = useState<"saved" | SpaceRefused>();
  const change = async (what: FollowWhat, on: boolean) => {
    const others = (now: FollowWhat[]) => now.filter((one) => one !== what);
    setSaid(undefined);
    setFollows((now) => (on ? [...others(now), what] : others(now)));
    const answer = await followFrom(listing.id, what, on);
    setSaid(answer.ok ? "saved" : answer.reason);
    // It's as it was if that didn't work.
    if (!answer.ok) setFollows((now) => (on ? others(now) : [...others(now), what]));
  };
  return (
    <section className="spaces__part" aria-labelledby="listing-follow">
      <h2 id="listing-follow" className="hf-heading">
        {t("directory.follow.title")}
      </h2>
      <p id="listing-follow-help" className="hf-small board__muted">
        {t("directory.follow.help")}
      </p>
      {each.map((what) => (
        <label key={what} className="board__check">
          <input
            type="checkbox"
            checked={follows.includes(what)}
            aria-describedby="listing-follow-help"
            onChange={(event) => void change(what, event.target.checked)}
          />
          <span>{t(`directory.follow.${what}`, { name: listing.by, space: listing.space })}</span>
        </label>
      ))}
      {said && said !== "saved" ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${said}`)}
        </p>
      ) : null}
      <p role="status">{said === "saved" ? t("directory.follow.saved") : ""}</p>
    </section>
  );
}
