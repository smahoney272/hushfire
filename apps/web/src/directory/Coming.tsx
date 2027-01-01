import { Button } from "@hushfire/ui";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { answerSeat, fetchSeats, sayTurnout } from "./api";
import type { ListingView, SeatView } from "./generated/protocol";
import { useRecordWords } from "./recordWords";
import { ReportSeat } from "./ReportListing";
import { Turnout } from "./Turnout";
import { useListingWords } from "./words";

interface ComingProps {
  /** The game. Who's coming is fetched again whenever it is. */
  listing: ListingView;
  /** What to do once someone has been answered. */
  onChange: () => void;
}

/** Who has a chair, waits for one, asked for one or was invited, for whoever runs the game. Nobody else sees any of it. */
export function Coming({ listing: game, onChange }: ComingProps) {
  const { t } = useTranslation();
  const words = useListingWords();
  const { id: listing, says, weeks } = game;
  const recordWords = useRecordWords();
  const id = useId();
  const title = useRef<HTMLHeadingElement>(null);
  const [seats, setSeats] = useState<SeatView[]>();
  const [fetched, setFetched] = useState(0);
  const [problem, setProblem] = useState<SpaceRefused>();
  const load = useCallback(
    () =>
      fetchSeats(listing).then((answer) => {
        if (answer.ok) {
          setSeats(answer.value);
          setFetched(Date.now() / 1000);
        } else setProblem(answer.reason);
      }),
    [listing],
  );
  useEffect(() => void load(), [load, game]);

  const answer = async (asked: ReturnType<typeof answerSeat>) => {
    const done = await asked;
    setProblem(done.ok ? undefined : done.reason);
    await load();
    if (!done.ok) return;
    // The button they pressed has gone.
    title.current?.focus();
    onChange();
  };
  const groups = (["asked", "playing", "offered", "waiting", "invited"] as const).map(
    (state) => [state, (seats ?? []).filter((seat) => seat.state === state)] as const,
  );
  // Someone accepted now would be behind everyone here.
  const full =
    (seats ?? []).filter((seat) => seat.state !== "asked" && seat.state !== "invited").length >=
    says.seats;
  return (
    <section className="spaces__part" aria-labelledby={`${id}-title`}>
      <h2 ref={title} id={`${id}-title`} tabIndex={-1} className="hf-heading">
        {t("directory.coming.title")}
      </h2>
      {problem ? <SpaceProblem reason={problem} onRetry={() => void load()} /> : null}
      <p role="status">
        {seats
          ? t("directory.coming.count", { count: groups[1]?.[1].length ?? 0 })
          : problem
            ? ""
            : t("spaces.loading")}
      </p>
      {groups
        .filter(([, all]) => all.length > 0)
        .map(([state, all]) => (
          <div key={state}>
            <h3 id={`${id}-${state}`} className="hf-label">
              {t(`directory.coming.${state}`)}
            </h3>
            <ul className="directory__people" aria-labelledby={`${id}-${state}`}>
              {all.map((seat) => (
                <li key={seat.id}>
                  <p>
                    <strong>{seat.called}</strong>
                    {seat.still_coming === null ? null : (
                      <> {t(seat.still_coming ? "directory.check.has" : "directory.check.hasnt")}</>
                    )}
                    {seat.standby ? <> {t("directory.standby.theirs")}</> : null}
                    {seat.regular ? <> {t("directory.regular.is")}</> : null}
                  </p>
                  {seat.record ? <p>{recordWords(seat.record)}</p> : null}
                  {seat.until === null || !fetched ? null : (
                    <p>{t("directory.coming.until", { until: words.at(seat.until, fetched) })}</p>
                  )}
                  {seat.answers.length > 0 ? (
                    <dl>
                      {seat.answers.map(({ question, answer }) => (
                        <div key={question}>
                          <dt>{question}</dt>
                          <dd>{answer}</dd>
                        </div>
                      ))}
                    </dl>
                  ) : null}
                  {seat.note ? <p>{seat.note}</p> : null}
                  <div className="board__buttons">
                    <Turnout
                      seat={seat}
                      meets={says.area !== undefined}
                      onSay={(counts) => void answer(sayTurnout(listing, seat.id, counts))}
                    />
                    {state === "asked" ? (
                      <Button
                        variant="primary"
                        onClick={() => void answer(answerSeat(listing, seat.id, "accept"))}
                      >
                        {t(full ? "directory.coming.acceptToWait" : "directory.coming.accept", {
                          name: seat.called,
                        })}
                      </Button>
                    ) : null}
                    {weeks !== null && state === "playing" && !seat.regular ? (
                      <Button onClick={() => void answer(answerSeat(listing, seat.id, "regular"))}>
                        {t("directory.regular.add", { name: seat.called })}
                      </Button>
                    ) : null}
                    <Button onClick={() => void answer(answerSeat(listing, seat.id, "refuse"))}>
                      {t(`directory.coming.refuse.${state}`, { name: seat.called })}
                    </Button>
                  </div>
                  {state === "invited" ? null : (
                    <ReportSeat listing={listing} seat={seat.id} called={seat.called} />
                  )}
                </li>
              ))}
            </ul>
          </div>
        ))}
      <p className="hf-small board__muted">{t("directory.coming.means")}</p>
    </section>
  );
}
