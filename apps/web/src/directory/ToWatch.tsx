import { useTranslation } from "react-i18next";
import type { ListingView } from "./generated/protocol";
import { HostLink } from "./HostLink";

/** Where a game is streamed, if it is, which whoever takes a chair in it has to know too. */
export function ToWatch({ listing }: { listing: ListingView }) {
  const { t } = useTranslation();
  const { says, live, stream_opens, by } = listing;
  if (says.stream === undefined) return null;
  return (
    <section aria-labelledby="listing-stream">
      <h2 id="listing-stream" className="hf-heading">
        {t(live ? "directory.stream.now" : "directory.stream.title")}
      </h2>
      <p>{t("directory.stream.where", { name: by })}</p>
      <p className="directory__link">
        <HostLink url={says.stream} opens={stream_opens} />
      </p>
    </section>
  );
}
