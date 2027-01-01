import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { gameTitle } from "../game/wording";
import { useWhen } from "../shared/useWhen";
import { ChatShown } from "./ChatShown";
import { DirectShown } from "./DirectShown";
import {
  type TemplateEvidence,
  type AskedEvidence,
  type FormEvidence,
  type ListingEvidence,
  type PlaceEvidence,
  namesBySeat,
  readEvidence,
  type Named,
} from "./evidence";
import { GameShown } from "./GameShown";
import type { ReportView } from "./generated/protocol";
import { CaptionsShown, VoiceShown } from "./VoiceShown";
import { useList } from "../shared/formats";

/** The photo someone had when they were reported. Nobody sees it without choosing to, and each time is logged. */
function ReportedPhoto({ at }: { at: string }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return (
    <details className="board__more" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>{t("moderation.evidence.photo")}</summary>
      <p>{t("moderation.evidence.photoHelp")}</p>
      {open ? (
        <img src={at} alt={t("moderation.evidence.photoAlt")} width={256} height={256} />
      ) : null}
    </details>
  );
}

/** One report: what was said, and what the person who made it could see. */
export function EvidenceShown({
  id: ofCase,
  report,
  number,
}: {
  /** The case's id. */
  id: string;
  report: ReportView;
  number: number;
}) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const list = useList();
  const when = useWhen();
  const evidence = readEvidence(report.evidence);
  // Nobody made it, so nobody chose to say nothing.
  const flagged = evidence && "check" in evidence && evidence.check.outcome === "flagged";
  const called = ({ name, pronouns, narrator }: Named) =>
    list(
      [
        pronouns ? `${name} (${pronouns})` : name,
        ...(narrator ? [t("moderation.evidence.narrator")] : []),
      ],
      "beside",
    );
  return (
    <section aria-labelledby={id} className="moderation__case">
      <h2 id={id} className="hf-heading">
        {t("moderation.evidence.title", { number })}
      </h2>
      <p>
        {t(`report.category.${report.category}`)}{" "}
        <span className="hf-small board__muted">{when(report.made)}</span>
      </p>
      {report.words ? (
        <blockquote className="moderation__words">{report.words}</blockquote>
      ) : (
        <p>{t(flagged ? "moderation.evidence.flagged" : "moderation.evidence.noWords")}</p>
      )}
      {report.photo ? (
        <ReportedPhoto at={`/api/moderation/cases/${ofCase}/photos/${report.photo}`} />
      ) : null}
      {evidence === undefined ? <p>{t("moderation.evidence.unknown")}</p> : null}
      {evidence && "form" in evidence ? (
        <>
          {evidence.form.place ? (
            <p>{t("moderation.evidence.place", { place: evidence.form.place })}</p>
          ) : null}
          {evidence.form.contact ? (
            <p>{t("moderation.evidence.contact", { contact: evidence.form.contact })}</p>
          ) : null}
          {evidence.form.pack ? <PackSaid pack={evidence.form.pack} /> : null}
        </>
      ) : null}
      {evidence && "listing" in evidence ? <ListingSaid {...evidence} /> : null}
      {evidence && "asked" in evidence ? <AskedSaid asked={evidence.asked} /> : null}
      {evidence && "direct" in evidence ? <DirectShown direct={evidence.direct} /> : null}
      {evidence && "setup" in evidence ? (
        <p>
          {t("moderation.evidence.setup", {
            name: evidence.setup.name,
            game: gameTitle(evidence.setup.game, i18n.language),
          })}
        </p>
      ) : null}
      {evidence && "template" in evidence ? <TemplateSaid template={evidence.template} /> : null}
      {evidence && "place" in evidence ? <PlaceSaid place={evidence.place} /> : null}
      {evidence && "note" in evidence ? (
        <>
          <p>
            {t("moderation.evidence.note", { game: gameTitle(evidence.note.game, i18n.language) })}
          </p>
          <blockquote className="moderation__words">
            <p>{evidence.note.words}</p>
          </blockquote>
        </>
      ) : null}
      {evidence && "room" in evidence ? (
        <>
          <p>
            {evidence.room.reported
              ? t("moderation.evidence.about", { name: called(evidence.room.reported) })
              : t("moderation.evidence.left")}
          </p>
          <p>{t("moderation.evidence.by", { name: called(evidence.room.reporter) })}</p>
          {evidence.room.chat ? (
            <ChatShown
              chat={evidence.room.chat}
              names={namesBySeat(evidence.room.room)}
              game={evidence.room.room?.game}
            />
          ) : null}
          {evidence.room.voice ? <VoiceShown voice={evidence.room.voice} /> : null}
          {evidence.room.captions ? <CaptionsShown captions={evidence.room.captions} /> : null}
          {evidence.room.lobby ? (
            <p>
              {t("moderation.evidence.lobby", {
                names: list(
                  evidence.room.lobby.players.map((p) => p.name),
                  "beside",
                ),
              })}
            </p>
          ) : null}
          {evidence.room.screen ? (
            <details className="board__more">
              <summary>{t("moderation.evidence.screen")}</summary>
              <GameShown
                screen={evidence.room.screen}
                names={namesBySeat(evidence.room.room)}
                game={evidence.room.room?.game}
              />
            </details>
          ) : null}
        </>
      ) : null}
    </section>
  );
}

/** What a listing said, even if it's been changed or taken down since. */
function ListingSaid({ listing, host }: ListingEvidence) {
  const { t, i18n } = useTranslation();
  const when = useWhen();
  const { says, by, space, group, starts_at } = listing;
  return (
    <>
      <p>
        {t("moderation.evidence.listing", {
          name: by,
          place: group === null ? space : t("moderation.evidence.groupIn", { group, space }),
        })}
      </p>
      <blockquote className="moderation__words">
        <strong>{says.title}</strong>
        {says.about ? <p>{says.about}</p> : null}
        {says.area === undefined ? null : <p>{t("directory.inPerson", { area: says.area })}</p>}
      </blockquote>
      <p>
        {t("moderation.evidence.listingGame", {
          game: gameTitle(says.game, i18n.language),
          when: when(starts_at),
        })}
      </p>
      {host ? (
        <>
          <p>{t("moderation.evidence.host", { name: by })}</p>
          <blockquote className="moderation__words">
            {host.about ? <p>{host.about}</p> : null}
            {host.links.map((link) => (
              <p key={link}>{link}</p>
            ))}
          </blockquote>
        </>
      ) : null}
    </>
  );
}

/** What a space or a group was called, and what was named in it. */
function PlaceSaid({ place: { name, space, roles, leagues } }: PlaceEvidence) {
  const { t } = useTranslation();
  const list = useList();
  return (
    <>
      <p>
        {space === undefined
          ? t("moderation.evidence.aSpace", { name })
          : t("moderation.evidence.aGroup", { name, space })}
      </p>
      {roles?.length ? (
        <p>{t("moderation.evidence.itsRoles", { names: list(roles, "beside") })}</p>
      ) : null}
      {leagues?.length ? (
        <p>{t("moderation.evidence.itsLeagues", { names: list(leagues, "beside") })}</p>
      ) : null}
    </>
  );
}

/** What someone published for others to start a listing from. */
function TemplateSaid({ template: { name, says } }: TemplateEvidence) {
  const { t, i18n } = useTranslation();
  return (
    <>
      <p>
        {t("moderation.evidence.template", { name, game: gameTitle(says.game, i18n.language) })}
      </p>
      <blockquote className="moderation__words">
        <strong>{says.title}</strong>
        {says.about ? <p>{says.about}</p> : null}
        {says.questions.map((question) => (
          <p key={question}>{question}</p>
        ))}
      </blockquote>
    </>
  );
}

/** What someone wrote when they asked for a seat, even if they've left it since. */
function AskedSaid({ asked }: AskedEvidence) {
  const { t } = useTranslation();
  const { title, called, note, answers } = asked;
  return (
    <>
      <p>{t("moderation.evidence.asked", { name: called, title })}</p>
      {answers.length > 0 ? (
        <dl>
          {answers.map(({ question, answer }) => (
            <div key={question}>
              <dt>{question}</dt>
              <dd>{answer}</dd>
            </div>
          ))}
        </dl>
      ) : null}
      {note ? <blockquote className="moderation__words">{note}</blockquote> : null}
    </>
  );
}

function PackSaid({ pack }: { pack: NonNullable<FormEvidence["pack"]> }) {
  const { t } = useTranslation();
  const { id, version, licence, words, whole, fingerprint } = pack;
  if (id === undefined) return <p>{t("moderation.evidence.packUnread", { fingerprint })}</p>;
  return (
    <>
      <p>{t("moderation.evidence.pack", { id, version, licence })}</p>
      <details>
        <summary>{t("moderation.evidence.packWords")}</summary>
        {whole ? null : <p>{t("moderation.evidence.packCut")}</p>}
        <pre className="moderation__pack">{words}</pre>
      </details>
    </>
  );
}
