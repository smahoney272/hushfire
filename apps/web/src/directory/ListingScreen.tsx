import { Link, useNavigate, useParams } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useGamesNow } from "../game/useGamesNow";
import { HowToPlay } from "../game/HowToPlay";
import { instance } from "../instance";
import { SheetLink } from "../role-sheet/SheetLink";
import { usePageTitle } from "../shared/usePageTitle";
import type { Answer } from "../spaces/api";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { Sure } from "../spaces/Sure";
import { fetchListing, removeListing } from "./api";
import type { ListingView } from "./generated/protocol";
import { ListingForm } from "./ListingForm";
import { NoDirectory } from "./NoDirectory";
import { Badges } from "./Badges";
import { Coming } from "./Coming";
import { Follow } from "./Follow";
import { Feature } from "./Feature";
import { GameRoom } from "./GameRoom";
import { Invite } from "./Invite";
import { ReportListing } from "./ReportListing";
import { Repeating } from "./Repeating";
import { Ring } from "./Ring";
import { SaveToCalendar } from "./SaveToCalendar";
import { TakeSeat } from "./TakeSeat";
import { ToPay } from "./ToPay";
import { ToWatch } from "./ToWatch";
import { comforts, useListingWords } from "./words";
import "../board/board.css";
import "../spaces/spaces.css";
import "./directory.css";

const listingInPath = (params: { listing?: string }) => params.listing ?? "";

/** What's at `/games/$listing`. */
export function ListingRoute() {
  const id = useParams({ strict: false, select: listingInPath });
  if (instance.rooms.online !== "public") return <NoDirectory />;
  return <ListingScreen key={id} id={id} />;
}

/** What's at `/games/$listing/change`, for whoever made it. */
export function ChangeListingRoute() {
  const id = useParams({ strict: false, select: listingInPath });
  if (instance.rooms.online !== "public") return <NoDirectory />;
  return <ListingScreen key={id} id={id} changing />;
}

/** A listing as the server has it, and when it was fetched. */
type Fetched = Answer<ListingView> & { now: number };

function ListingScreen({ id, changing = false }: { id: string; changing?: boolean }) {
  const { t } = useTranslation();
  useGamesNow();
  const [found, setFound] = useState<Fetched>();
  const load = useCallback(() => {
    void fetchListing(id).then((answer) => setFound({ ...answer, now: Date.now() / 1000 }));
  }, [id]);
  useEffect(load, [load]);
  // Looks again by itself, so losing the connection for a moment leaves what's there.
  const look = useCallback(() => {
    void fetchListing(id).then((answer) => {
      if (answer.ok || answer.reason === "not-found") {
        setFound({ ...answer, now: Date.now() / 1000 });
      }
    });
  }, [id]);
  const title = found?.ok ? found.value.says.title : t("directory.one");
  usePageTitle(title);

  if (!found?.ok) {
    return (
      <div className="board">
        <h1 className="hf-title">{t("directory.one")}</h1>
        {found ? (
          <>
            {found.reason === "not-found" ? (
              <p role="alert" className="board__problem">
                {t("directory.gone")}
              </p>
            ) : (
              <SpaceProblem reason={found.reason} onRetry={load} />
            )}
            <ToAll />
          </>
        ) : (
          <p role="status">{t("spaces.loading")}</p>
        )}
      </div>
    );
  }
  if (changing && found.value.mine) return <ListingForm listing={found.value} />;
  return <Shown listing={found.value} now={found.now} onChange={load} onLook={look} />;
}

const ToAll = () => {
  const { t } = useTranslation();
  return (
    <div className="board__buttons">
      <Link to="/games" className="hf-button hf-button--secondary">
        {t("directory.all")}
      </Link>
    </div>
  );
};

interface ShownProps {
  listing: ListingView;
  now: number;
  /** What to do once a chair in it has changed hands. */
  onChange: () => void;
  /** Fetches it again without a word if that fails. */
  onLook: () => void;
}

function Shown({ listing, now, onChange, onLook }: ShownProps) {
  const { t } = useTranslation();
  const words = useListingWords();
  const { says, starts_at } = listing;
  const facts = [
    [
      "starts",
      t("directory.fact.startsAt", { when: words.starts(starts_at, now), zone: words.zone() }),
    ],
    ...(listing.weeks === null
      ? []
      : [["repeats", t("directory.repeats.every", { count: listing.weeks })] as const]),
    ["lasts", t("directory.about", { long: words.long(says.minutes) })],
    ["game", words.game(listing)],
    ...(says.cost ? [] : [["costs", t("directory.costs.free")] as const]),
    ["runBy", words.runBy(listing)],
    ...(listing.trusted
      ? [["trusted", t("directory.trusts", { space: listing.space, name: listing.by })] as const]
      : []),
    ...(listing.kudos.length === 0 ? [] : [["thanked", words.thanked(listing.kudos)] as const]),
    ["played", words.played(listing)],
    ...(listing.address === null ? [] : [["address", listing.address] as const]),
    ["place", words.place(listing)],
    ["for", words.audience(listing)],
    ["experience", t(`directory.experience.${says.experience}`)],
    ["talking", t(`directory.talking.${says.talking}`)],
    ["language", words.tongue(says.language)],
    ["taking", t(`directory.taking.${says.taking}`)],
    ...(says.lets_go ? [["check", t("directory.check.lets.told")] as const] : []),
    ["giveUp", t("directory.giveUp", { hours: listing.late_hours })],
    ["late", t(says.late ? "directory.late.yes" : "directory.late.no")],
  ] as const;
  const given = comforts.filter((comfort) => says.comforts.includes(comfort));
  return (
    <article className="directory__page">
      <header className="directory__words">
        <p className="directory__when">{words.starts(starts_at, now)}</p>
        <Badges listing={listing} />
        <h1 className="hf-moment" lang={says.language}>
          {says.title}
        </h1>
        {says.about ? (
          <p className="hf-body-lg directory__about" lang={says.language}>
            {says.about}
          </p>
        ) : null}
      </header>
      <div className="directory__seats">
        <Ring seats={says.seats} free={listing.free} left={starts_at - now} />
        <p>{t("directory.free", { count: listing.free, seats: says.seats })}</p>
        {listing.waiting > 0 ? <p>{t("directory.waiting", { count: listing.waiting })}</p> : null}
        {listing.standby > 0 ? (
          <p>{t("directory.standby.count", { count: listing.standby })}</p>
        ) : null}
      </div>
      <div className="directory__facts">
        {says.area === undefined &&
        (listing.mine || listing.seat === "playing" || listing.stands_by) ? (
          <GameRoom listing={listing} onLook={onLook} />
        ) : null}
        {says.cost ? <ToPay cost={says.cost} opens={listing.page_opens} by={listing.by} /> : null}
        <ToWatch listing={listing} />
        {starts_at <= now &&
        listing.live &&
        !listing.mine &&
        listing.seat === null ? null : listing.mine ? (
          <>
            <Coming listing={listing} onChange={onChange} />
            <Invite listing={listing.id} onChange={onChange} />
          </>
        ) : (
          <TakeSeat listing={listing} now={now} onChange={onChange} onLook={onLook} />
        )}
        <h2 className="hf-heading">{t("directory.aboutGame")}</h2>
        <dl>
          {facts.map(([name, value]) => (
            <div key={name}>
              <dt>{t(`directory.fact.${name}`, { name: listing.by })}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
        <SheetLink game={says.game} />
        <HowToPlay game={says.game} narrated={says.narrated} />
        <div className="board__buttons">
          <Link
            to="/games/$listing/host"
            params={{ listing: listing.id }}
            className="hf-button hf-button--secondary"
          >
            {t("directory.host.more", { name: listing.by })}
          </Link>
        </div>
        {given.length > 0 ? (
          <>
            <h2 className="hf-heading">{t("directory.comfort.title")}</h2>
            <dl>
              {given.map((comfort) => (
                <div key={comfort}>
                  <dt>{t(`directory.comfort.${comfort}`)}</dt>
                  <dd>{t(`directory.comfort.means.${comfort}`)}</dd>
                </div>
              ))}
            </dl>
          </>
        ) : null}
        {listing.features ? <Feature listing={listing} onChange={onChange} /> : null}
        <SaveToCalendar listings={[listing]} now={now} />
        {listing.mine ? (
          <>
            <Repeating of={listing} onChange={onChange} />
            <Mine id={listing.id} repeats={listing.weeks !== null} />
          </>
        ) : (
          <>
            <Follow listing={listing} />
            <ReportListing id={listing.id} by={listing.by} />
          </>
        )}
        <ToAll />
      </div>
    </article>
  );
}

/** Changing it or taking it down, for whoever made it. */
function Mine({ id, repeats }: { id: string; repeats: boolean }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [problem, setProblem] = useState<SpaceRefused>();
  const remove = async () => {
    const answer = await removeListing(id);
    if (answer.ok) await navigate({ to: "/games" });
    else setProblem(answer.reason);
  };
  return (
    <section className="spaces__part" aria-labelledby="listing-mine">
      <h2 id="listing-mine" className="hf-heading">
        {t("directory.mine")}
      </h2>
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Link
          to="/games/$listing/change"
          params={{ listing: id }}
          className="hf-button hf-button--secondary"
        >
          {t("directory.change")}
        </Link>
      </div>
      <Sure
        lead={t(repeats ? "directory.repeats.removeLead" : "directory.removeLead")}
        ask={t("directory.remove")}
        sure={t("directory.removeSure")}
        onSure={() => void remove()}
      />
    </section>
  );
}
