import { useTranslation } from "react-i18next";
import { sendListingReport, sendSeatReport } from "../report/api";
import { ReportThing } from "../report/ReportThing";

/** Reporting a listing to whoever moderates where it is. Whoever made it isn't told. */
export function ReportListing({
  id,
  by,
  page = false,
}: {
  id: string;
  by: string;
  /** Whether it's on the page of whoever made it. A report keeps both either way. */
  page?: boolean;
}) {
  const { t } = useTranslation();
  return (
    <ReportThing
      title={t(page ? "report.listing.host" : "report.listing.title", { name: by })}
      lead={t("report.listing.lead", { name: by })}
      send={(category, words) => sendListingReport(id, { category, words })}
    />
  );
}

interface ReportSeatProps {
  listing: string;
  seat: string;
  /** What they asked to be called. */
  called: string;
}

/** Reporting what someone wrote when they asked for a chair, for whoever runs the game. They aren't told. */
export function ReportSeat({ listing, seat, called }: ReportSeatProps) {
  const { t } = useTranslation();
  return (
    <ReportThing
      title={t("report.person", { name: called })}
      lead={t("report.seat.lead", { name: called })}
      send={(category, words) => sendSeatReport(listing, seat, { category, words })}
    />
  );
}
