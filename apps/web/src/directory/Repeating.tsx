import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { Sure } from "../spaces/Sure";
import { fetchSeries, removeRegular, stopSeries } from "./api";
import type { ListingView, Regular, SeriesView } from "./generated/protocol";
import { useListingWords } from "./words";

interface RepeatingProps {
  /** Only the one this listing is part of. It's fetched again whenever the listing is. */
  of?: ListingView;
  /** What to do once one has been stopped, or a regular taken off it. */
  onChange?: () => void;
}

/** The games someone runs that repeat: when each is next, or why it isn't, who its regulars are, and stopping it. */
export function Repeating({ of, onChange }: RepeatingProps) {
  const { t } = useTranslation();
  const words = useListingWords();
  const id = useId();
  const [found, setFound] = useState<{ series: SeriesView[]; now: number }>();
  const [did, setDid] = useState<string>();
  const [problem, setProblem] = useState<SpaceRefused>();
  // Nothing is said if they can't be fetched: the rest of the page says what's wrong.
  const load = useCallback(() => {
    void fetchSeries().then((answer) => {
      if (answer.ok) setFound({ series: answer.value, now: Date.now() / 1000 });
    });
  }, []);
  useEffect(load, [load, of]);
  // The button they pressed has gone with it.
  const said = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (did !== undefined) said.current?.focus();
  }, [did]);
  const series = found?.series.filter(
    ({ listings }) => of === undefined || listings.includes(of.id),
  );
  if (!found || !series || (series.length === 0 && did === undefined)) return null;
  const act = (asked: ReturnType<typeof stopSeries>, said: string) => {
    setProblem(undefined);
    void asked.then((answer) => {
      if (!answer.ok) {
        setProblem(answer.reason);
        return;
      }
      setDid(said);
      load();
      onChange?.();
    });
  };
  const stop = ({ id, title }: SeriesView) =>
    act(stopSeries(id), t("directory.repeats.stopped", { title }));
  const letGo = (series: string, { id, called }: Regular) =>
    act(removeRegular(series, id), t("directory.regular.removed", { name: called }));
  const how = ({ next, stuck, hidden }: SeriesView) => {
    if (hidden) return t("directory.repeats.hidden");
    if (stuck) return t("directory.repeats.stuck", { why: t(`spaces.problem.${stuck}`) });
    return next === null
      ? t("directory.repeats.soon")
      : t("directory.repeats.next", { when: words.starts(next, found.now) });
  };
  return (
    <section className="directory__saved" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-heading">
        {t(of === undefined ? "directory.repeats.title" : "directory.repeats.this")}
      </h2>
      <ul>
        {series.map((one) => {
          const [listing] = one.listings;
          return (
            <li key={one.id}>
              {listing === undefined || of !== undefined ? (
                <strong lang={one.language}>{one.title}</strong>
              ) : (
                <Link to="/games/$listing" params={{ listing }} lang={one.language}>
                  {one.title}
                </Link>
              )}
              <p>
                {t("directory.repeats.in", {
                  often: t("directory.repeats.every", { count: one.weeks }),
                  space: one.space,
                })}
              </p>
              <p>{how(one)}</p>
              {one.regulars.length > 0 ? (
                <>
                  <h3 id={`${id}-${one.id}`} className="hf-label">
                    {t("directory.regular.title", { title: one.title })}
                  </h3>
                  <p className="hf-small board__muted">{t("directory.regular.means")}</p>
                  <ul className="directory__people" aria-labelledby={`${id}-${one.id}`}>
                    {one.regulars.map((regular) => (
                      <li key={regular.id}>
                        <strong>{regular.called}</strong>
                        <div className="board__buttons">
                          <Button onClick={() => letGo(one.id, regular)}>
                            {t("directory.regular.remove", { name: regular.called })}
                          </Button>
                        </div>
                      </li>
                    ))}
                  </ul>
                </>
              ) : null}
              <Sure
                lead={t("directory.repeats.stopLead")}
                ask={t("directory.repeats.stop", { title: one.title })}
                sure={t("directory.repeats.stopSure")}
                onSure={() => stop(one)}
              />
            </li>
          );
        })}
      </ul>
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      <p ref={said} role="status" tabIndex={-1}>
        {did ?? ""}
      </p>
    </section>
  );
}
