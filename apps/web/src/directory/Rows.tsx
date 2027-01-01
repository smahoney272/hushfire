import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { useList } from "../shared/formats";
import type { ListingsProps } from "./Circles";
import { Badges } from "./Badges";
import { comforts, useListingWords } from "./words";

const heads = ["game", "starts", "played", "seats", "for", "comforts"] as const;

/** The games as a plain table, for whoever would rather scan one. */
export function Rows({ found, now, why }: ListingsProps) {
  const { t } = useTranslation();
  const list = useList();
  const words = useListingWords();
  return (
    <div
      className="directory__scroll"
      role="region"
      aria-label={t("directory.table.label")}
      // It scrolls sideways on a phone, and the keyboard has to be able to do that too.
      tabIndex={0}
    >
      <table>
        <thead>
          <tr>
            {heads.map((head) => (
              <th key={head} scope="col">
                {t(`directory.table.${head}`)}
              </th>
            ))}
            {why ? <th scope="col">{t("directory.table.why")}</th> : null}
          </tr>
        </thead>
        <tbody>
          {found.map((one) => {
            const { listing } = one;
            const { id, starts_at, says } = listing;
            return (
              <tr key={id}>
                <th scope="row">
                  <Link to="/games/$listing" params={{ listing: id }} lang={says.language}>
                    {says.title}
                  </Link>
                  <span className="hf-small board__muted">
                    {t("directory.what", { game: words.game(listing), by: words.runBy(listing) })}
                  </span>
                  <Badges listing={listing} />
                  {says.cost ? (
                    <span className="hf-small">
                      {t("directory.costs.price", { price: says.cost.price })}
                    </span>
                  ) : null}
                </th>
                <td>{words.starts(starts_at, now)}</td>
                <td>{words.played(listing)}</td>
                <td>{t("directory.free", { count: listing.free, seats: says.seats })}</td>
                <td>{words.audience(listing)}</td>
                <td>
                  {list(
                    comforts
                      .filter((comfort) => says.comforts.includes(comfort))
                      .map((comfort) => t(`directory.comfort.${comfort}`)),
                    "beside",
                  )}
                </td>
                {why ? <td>{why(one)}</td> : null}
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
