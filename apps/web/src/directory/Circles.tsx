import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { Badges } from "./Badges";
import { Comforts } from "./Comforts";
import type { Found } from "./generated/protocol";
import { Ring } from "./Ring";
import { useListingWords } from "./words";

export interface ListingsProps {
  found: readonly Found[];
  /** When they were fetched, in seconds since 1970. */
  now: number;
  /** Why one is where it is, if those that fit best come first. */
  why?: ((found: Found) => string) | undefined;
}

/** Each game as a ring of chairs with what to know beside it: a day at a time, or those that fit best first. */
export function Circles({ found, now, why }: ListingsProps) {
  const { t } = useTranslation();
  const words = useListingWords();
  const under = ({ listing }: Found) =>
    why ? t("directory.order.fit") : words.day(listing.starts_at, now);
  return [...new Set(found.map(under))].map((heading) => (
    <section key={heading} className="directory__day">
      <h2 className="hf-heading">{heading}</h2>
      <ul className="directory__games">
        {found
          .filter((one) => under(one) === heading)
          .map((one) => (
            <Invitation
              key={one.listing.id}
              listing={one.listing}
              now={now}
              first={one === found[0]}
              why={why?.(one)}
            />
          ))}
      </ul>
    </section>
  ));
}

function Invitation({
  listing,
  now,
  first,
  why,
}: {
  listing: Found["listing"];
  now: number;
  first: boolean;
  why?: string | undefined;
}) {
  const { t } = useTranslation();
  const words = useListingWords();
  const { id, starts_at, says } = listing;
  return (
    <li className={first ? "directory__game directory__game--first" : "directory__game hf-paper"}>
      <div className="directory__seats">
        <Ring seats={says.seats} free={listing.free} left={starts_at - now} />
        <p>{t("directory.free", { count: listing.free, seats: says.seats })}</p>
      </div>
      <div className="directory__words">
        <p className="directory__when">{words.starts(starts_at, now)}</p>
        <Badges listing={listing} />
        <h3 className={first ? "hf-title" : "hf-heading"}>
          <Link to="/games/$listing" params={{ listing: id }} lang={says.language}>
            {says.title}
          </Link>
        </h3>
        <p className="board__muted">
          {t("directory.what", { game: words.game(listing), by: words.runBy(listing) })}
        </p>
        {says.area === undefined ? null : <p>{words.played(listing)}</p>}
        {says.cost ? <p>{t("directory.costs.price", { price: says.cost.price })}</p> : null}
        {says.about ? (
          <p lang={says.language} className="directory__about">
            {says.about}
          </p>
        ) : null}
        <p className="board__muted">
          {t("directory.who", {
            audience: words.audience(listing),
            experience: t(`directory.experience.${says.experience}`),
            language: words.tongue(says.language),
          })}
        </p>
        <Comforts given={says.comforts} />
        {why ? <p className="hf-small board__muted">{why}</p> : null}
        {listing.mine ? <p>{t("directory.mine")}</p> : null}
        {listing.seat && listing.seat !== "declined" ? (
          <p>{t(`directory.seat.brief.${listing.seat}`)}</p>
        ) : null}
      </div>
    </li>
  );
}
