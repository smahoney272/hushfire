import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { useGameNames } from "../history/useGameNames";
import { usePageTitle } from "../shared/usePageTitle";
import type { Describes, OwnShown, Shows, SpaceRefused } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { About } from "./About";
import { chooseShown, fetchShown } from "./api";
import "../board/board.css";
import "../spaces/spaces.css";

const describes: readonly Describes[] = ["new", "some", "plenty"];

/** What's at `/profile/others`: what this account lets others see on its page, and how that looks (ADR 0151). */
export function OthersSeeScreen() {
  const { t } = useTranslation();
  usePageTitle(t("person.own.title"));
  const [own, setOwn] = useState<OwnShown>();
  const [problem, setProblem] = useState<SpaceRefused>();
  const load = useCallback(
    () =>
      fetchShown().then((answer) => {
        setProblem(answer.ok ? undefined : answer.reason);
        if (answer.ok) setOwn(answer.value);
      }),
    [],
  );
  useEffect(() => void load(), [load]);
  return (
    <div className="board">
      <h1 className="hf-title">{t("person.own.title")}</h1>
      <p>{t("person.own.lead")}</p>
      <p>{t("person.own.never")}</p>
      {problem ? <SpaceProblem reason={problem} onRetry={() => void load()} /> : null}
      {!own && !problem ? <p role="status">{t("person.loading")}</p> : null}
      {own ? (
        <>
          <Choices own={own} onSaved={load} />
          <section className="spaces__part" aria-labelledby="person-preview">
            <h2 id="person-preview" className="hf-heading">
              {t("person.own.preview")}
            </h2>
            <p className="hf-small board__muted">{t("person.own.previewHelp")}</p>
            <About person={own.page} level={3} />
          </section>
        </>
      ) : null}
      <div className="board__buttons">
        <Link to="/profile" className="hf-button hf-button--secondary">
          {t("profile.title")}
        </Link>
        <Link to="/friends/reach" className="hf-button hf-button--secondary">
          {t("friends.reach.title")}
        </Link>
      </div>
    </div>
  );
}

function Choices({ own, onSaved }: { own: OwnShown; onSaved: () => Promise<void> }) {
  const { t } = useTranslation();
  const id = useId();
  const [wanted, setWanted] = useState<Shows>(own.shows);
  const [said, setSaid] = useState<"saved" | SpaceRefused>();
  const { title } = useGameNames(own.games);
  const want = (change: Partial<Shows>) => {
    setSaid(undefined);
    setWanted({ ...wanted, ...change });
  };
  const save = async () => {
    const answer = await chooseShown(wanted);
    if (answer.ok) await onSaved();
    setSaid(answer.ok ? "saved" : answer.reason);
  };
  return (
    <form
      className="board__start"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      {own.games_kept_back ? (
        <p>{t("person.own.keptBack")}</p>
      ) : (
        <>
          <label className="board__check">
            <input
              type="checkbox"
              checked={wanted.games}
              onChange={() => want({ games: !wanted.games })}
            />
            {t("person.own.games")}
          </label>
          {wanted.games && own.games.length > 0 ? (
            <fieldset className="spaces__choice">
              <legend>{t("person.own.which")}</legend>
              {own.games.map(({ game }) => {
                const hidden = wanted.hidden.includes(game);
                return (
                  <label key={game} className="board__check">
                    <input
                      type="checkbox"
                      checked={!hidden}
                      onChange={() =>
                        want({
                          hidden: hidden
                            ? wanted.hidden.filter((one) => one !== game)
                            : [...wanted.hidden, game],
                        })
                      }
                    />
                    {title(game)}
                  </label>
                );
              })}
            </fieldset>
          ) : null}
        </>
      )}
      <div className="board__field">
        <label className="board__check">
          <input
            type="checkbox"
            checked={wanted.kudos}
            aria-describedby={`${id}-kudos`}
            onChange={() => want({ kudos: !wanted.kudos })}
          />
          {t("person.own.kudos")}
        </label>
        <p id={`${id}-kudos`} className="hf-small board__muted">
          {t("person.own.kudosHelp")}
        </p>
      </div>
      <div className="board__field">
        <label htmlFor={`${id}-describes`}>{t("person.own.experience")}</label>
        <select
          id={`${id}-describes`}
          value={wanted.describes ?? ""}
          onChange={(event) =>
            want({ describes: describes.find((one) => one === event.target.value) ?? null })
          }
        >
          <option value="">{t("person.own.notSaid")}</option>
          {describes.map((one) => (
            <option key={one} value={one}>
              {t(`person.own.is.${one}`)}
            </option>
          ))}
        </select>
      </div>
      <div className="board__field">
        <label className="board__check">
          <input
            type="checkbox"
            checked={wanted.record}
            aria-describedby={`${id}-record`}
            onChange={() => want({ record: !wanted.record })}
          />
          {t("person.own.record")}
        </label>
        <p id={`${id}-record`} className="hf-small board__muted">
          {t("person.own.recordHelp")}
        </p>
      </div>
      {said && said !== "saved" ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${said}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary">
          {t("friends.reach.save")}
        </Button>
      </div>
      <p role="status">{said === "saved" ? t("friends.reach.saved") : ""}</p>
    </form>
  );
}
