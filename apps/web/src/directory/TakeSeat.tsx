import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import type { Answer } from "../spaces/api";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { NameForm } from "../spaces/NameForm";
import { leaveSeat, standBy, stillComing, stopRegular, takeOffer, takeSeat } from "./api";
import type { ListingView } from "./generated/protocol";
import { Field } from "./ListingFields";
import { useListingWords } from "./words";

const MOST_IN_NOTE = 300;
const MOST_IN_ANSWER = 200;
/** How often to look whether someone who waits has been offered a chair or answered, in milliseconds. */
const EVERY = 60_000;

interface TakeSeatProps {
  listing: ListingView;
  /** When it was fetched, in seconds since 1970. */
  now: number;
  /** What to do once they have a seat, asked for one or gave it up. */
  onChange: () => void;
  /** Fetches it again without a word if that fails. */
  onLook: () => void;
}

/** Someone's own chair in a game: taking one, asking or waiting for one, or giving it up. */
export function TakeSeat({ listing, now, onChange, onLook }: TakeSeatProps) {
  const { t } = useTranslation();
  const words = useListingWords();
  const id = useId();
  const { state: signedIn } = useAccount();
  const title = useRef<HTMLHeadingElement>(null);
  const [note, setNote] = useState("");
  const [answers, setAnswers] = useState<Partial<Record<string, string>>>({});
  const [problem, setProblem] = useState<SpaceRefused>();
  const { answer_by, by, free, seat, still_coming, turn, until, waiting, way } = listing;
  const { questions } = listing.says;
  const profile = signedIn.status === "signed-in" ? signedIn.account.profile : undefined;

  /** Goes to the heading, because the button they pressed is about to go. */
  const done = () => {
    title.current?.focus();
    onChange();
  };
  const act = async (send: (listed: string) => Promise<Answer<unknown>>) => {
    const answer = await send(listing.id);
    setProblem(answer.ok ? undefined : answer.reason);
    if (answer.ok) done();
    // The offer has gone to someone else.
    else onLook();
  };
  const changeStandby = (listed: string) => standBy(listed, !listing.stands_by);
  const inLine = seat === "waiting" || seat === "offered";
  const pending = seat === "asked" || seat === "waiting" || seat === "offered";
  useEffect(() => {
    if (!pending) return;
    const timer = setInterval(onLook, EVERY);
    return () => clearInterval(timer);
  }, [pending, onLook]);
  // Someone who missed an offer or was invited can still take one.
  const own = seat === "missed" || seat === "invited" || seat === "declined" ? null : seat;
  const ways = way === "instant" ? (free > 0 ? "instant" : "full") : "request";
  const state = own ?? ways;
  const detail = {
    name: by,
    count: state === "waiting" ? (turn ?? 1) : waiting,
    until: words.at(until ?? now, now),
  };
  return (
    <section className="spaces__part directory__take" aria-labelledby={`${id}-title`}>
      <h2 ref={title} id={`${id}-title`} tabIndex={-1} className="hf-heading">
        {t("directory.seat.title")}
      </h2>
      {/* Always there, so a screen reader says what became of what they did. */}
      <p role="status">
        {seat === "missed" || seat === "invited" ? (
          <>{t(`directory.seat.now.${seat}`, { name: by })} </>
        ) : null}
        {t(`directory.seat.now.${state}`, detail)}
        {listing.stands_by ? <> {t("directory.standby.on", { name: by })}</> : null}
        {still_coming === null ? null : (
          <>
            {" "}
            {t(`directory.check.${still_coming ? "yes" : answer_by === null ? "asked" : "by"}`, {
              name: by,
              until: words.at(answer_by ?? now, now),
            })}
          </>
        )}
      </p>
      {still_coming === false ? (
        <div className="board__buttons">
          <Button variant="primary" onClick={() => void act(stillComing)}>
            {t("directory.check.go")}
          </Button>
        </div>
      ) : null}
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      {own === null ? (
        <NameForm
          label={t("directory.seat.called")}
          help={t("directory.seat.calledHelp", { name: by })}
          go={t(`directory.seat.go.${ways}`)}
          now={profile?.name ?? ""}
          send={(called) =>
            takeSeat(listing.id, {
              called,
              note: note.trim(),
              // One that has gone since they wrote isn't asked any more.
              answers: questions.map((question) => ({
                question,
                answer: answers[question]?.trim() ?? "",
              })),
            })
          }
          onDone={done}
        >
          {questions.length > 0 ? (
            <fieldset className="spaces__choice">
              <legend className="hf-label">{t("directory.seat.questions", { name: by })}</legend>
              <p id={`${id}-answers-help`} className="hf-small board__muted">
                {t("directory.seat.questionsHelp", { name: by, count: MOST_IN_ANSWER })}
              </p>
              {questions.map((question, at) => (
                <Field key={question} id={`${id}-answer-${at}`} label={question}>
                  <input
                    id={`${id}-answer-${at}`}
                    value={answers[question] ?? ""}
                    maxLength={MOST_IN_ANSWER}
                    aria-describedby={`${id}-answers-help`}
                    onChange={(event) =>
                      setAnswers((was) => ({ ...was, [question]: event.target.value }))
                    }
                  />
                </Field>
              ))}
            </fieldset>
          ) : null}
          <Field
            id={`${id}-note`}
            label={t("directory.seat.note", { name: by })}
            help={t("directory.seat.noteHelp", { name: by, count: MOST_IN_NOTE })}
          >
            <textarea
              id={`${id}-note`}
              rows={3}
              maxLength={MOST_IN_NOTE}
              value={note}
              aria-describedby={`${id}-note-help`}
              onChange={(event) => setNote(event.target.value)}
            />
          </Field>
          <p className="hf-small board__muted">
            {t("directory.record.told", { name: by })}{" "}
            <Link to="/games/record">{t("directory.record.title")}</Link>
          </p>
        </NameForm>
      ) : null}
      {seat === "invited" ? (
        <div className="board__buttons">
          <Button onClick={() => void act(leaveSeat)}>{t("directory.seat.leave.invited")}</Button>
        </div>
      ) : null}
      {inLine && (listing.stands_by || listing.standby < listing.says.standby) ? (
        <>
          <p>{t(listing.stands_by ? "directory.standby.stopLead" : "directory.standby.lead")}</p>
          <div className="board__buttons">
            <Button onClick={() => void act(changeStandby)}>
              {t(listing.stands_by ? "directory.standby.stop" : "directory.standby.go")}
            </Button>
          </div>
        </>
      ) : null}
      {own !== null && own !== "refused" ? (
        <>
          <p>
            {t(`directory.seat.leaveLead.${listing.late_to_leave ? "late" : own}`, {
              hours: listing.late_hours,
            })}
          </p>
          <div className="board__buttons">
            {own === "offered" ? (
              <Button variant="primary" onClick={() => void act(takeOffer)}>
                {t("directory.seat.go.instant")}
              </Button>
            ) : null}
            <Button onClick={() => void act(leaveSeat)}>{t(`directory.seat.leave.${own}`)}</Button>
          </div>
        </>
      ) : null}
      {listing.regular ? (
        <>
          <p>{t("directory.regular.yours", { name: by })}</p>
          <div className="board__buttons">
            <Button onClick={() => void act(stopRegular)}>{t("directory.regular.stop")}</Button>
          </div>
        </>
      ) : null}
    </section>
  );
}
