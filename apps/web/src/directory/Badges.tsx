import { useTranslation } from "react-i18next";
import type { ListingView } from "./generated/protocol";

/** What sets a listed game apart, if anything does. */
export function Badges({ listing }: { listing: ListingView }) {
  const { t } = useTranslation();
  const { live, featured, space, says } = listing;
  return (
    <>
      {live ? (
        <p>
          <strong className="directory__live">{t("directory.stream.live")}</strong>
        </p>
      ) : says.stream === undefined ? null : (
        <p>{t("directory.stream.streamed")}</p>
      )}
      {featured ? <p>{t("directory.featured.by", { space })}</p> : null}
    </>
  );
}
