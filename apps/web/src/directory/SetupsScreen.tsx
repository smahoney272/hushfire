import { Button, useAnnounce } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { sendSetupReport } from "../report/api";
import { fetchPublished, keepWithAccount, like, unpublish } from "../setups/api";
import type { PublishedSetup, PublishedSetups, PublishRefused } from "../setups/generated/protocol";
import { PublishedList } from "../setups/PublishedList";
import { usePageTitle } from "../shared/usePageTitle";
import { ReportThing } from "../report/ReportThing";
import "../board/board.css";
import "../game/setup/setup.css";

/** What's at `/setups`: setups people have published for everyone (ADR 0142). */
export function SetupsScreen() {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const { state } = useAccount();
  usePageTitle(t("setups.published.title"));
  const signedOut = state.status === "signed-out";
  const [found, setFound] = useState<PublishedSetups>();
  const [problem, setProblem] = useState<PublishRefused>();
  const [said, setSaid] = useState<string>();
  const heading = useRef<HTMLHeadingElement>(null);
  const load = useCallback(
    () =>
      fetchPublished().then((answer) => {
        setProblem(answer.ok ? undefined : answer.reason);
        if (answer.ok) setFound(answer.value);
      }),
    [],
  );
  useEffect(() => {
    if (state.status === "signed-in") void load();
  }, [load, state.status]);
  const say = (words: string) => {
    setSaid(words);
    announce(words);
  };
  const copy = async ({ setup }: PublishedSetup, name: string) => {
    const answer = await keepWithAccount(setup);
    say(answer.ok ? t("setups.published.copied", { name }) : t(`account.problem.${answer.reason}`));
  };
  const likes = async ({ key, liked }: PublishedSetup) => {
    const answer = await like({ key, likes: !liked });
    if (answer.ok) await load();
    else say(t(`setups.published.problem.${answer.reason}`));
  };
  const remove = async (id: string, name: string) => {
    const answer = await unpublish(id);
    if (!answer.ok) {
      say(t(`setups.published.problem.${answer.reason}`));
      return;
    }
    say(t("setups.published.removed", { name }));
    await load();
    // The button they pressed is gone.
    heading.current?.focus();
  };
  return (
    <div className="board">
      <h1 ref={heading} tabIndex={-1} className="hf-title">
        {t("setups.published.title")}
      </h1>
      <p>{t("setups.published.lead")}</p>
      {signedOut ? (
        <>
          <p>{t("setups.published.problem.signed-out")}</p>
          <div className="board__buttons">
            <Link to="/sign-in" className="hf-button hf-button--primary">
              {t("nav.signIn")}
            </Link>
          </div>
        </>
      ) : null}
      {problem ? (
        <>
          <p role="alert" className="board__problem">
            {t(`setups.published.problem.${problem}`)}
          </p>
          <div className="board__buttons">
            <Button onClick={() => void load()}>{t("console.retry")}</Button>
          </div>
        </>
      ) : null}
      {said ? <p>{said}</p> : null}
      {found ? (
        <PublishedList all={found.setups}>
          {(one, name) =>
            one.id === null && !one.played ? null : (
              <PublishedActions
                one={one}
                name={name}
                onCopy={() => void copy(one, name)}
                onLike={() => void likes(one)}
                onRemove={(id) => void remove(id, name)}
              />
            )
          }
        </PublishedList>
      ) : null}
    </div>
  );
}

interface PublishedActionsProps {
  one: PublishedSetup;
  name: string;
  onCopy: () => void;
  onLike: () => void;
  onRemove: (id: string) => void;
}

function PublishedActions({ one, name, onCopy, onLike, onRemove }: PublishedActionsProps) {
  const { t } = useTranslation();
  const { id, mine, hidden, played, liked } = one;
  return (
    <>
      <div className="board__buttons">
        {id === null ? null : (
          <Button aria-label={t("setups.published.copyNamed", { name })} onClick={onCopy}>
            {t("setups.published.copy")}
          </Button>
        )}
        {played ? (
          <Button
            aria-label={t(liked ? "setups.published.unlikeNamed" : "setups.published.likeNamed", {
              name,
            })}
            onClick={onLike}
          >
            {t(liked ? "setups.published.unlike" : "setups.published.like")}
          </Button>
        ) : null}
        {id !== null && mine && !hidden ? (
          <Button
            aria-label={t("setups.published.removeNamed", { name })}
            onClick={() => onRemove(id)}
          >
            {t("setups.published.remove")}
          </Button>
        ) : null}
      </div>
      {id === null || mine ? null : (
        <ReportThing
          title={t("report.setup.title", { name })}
          lead={t("report.setup.lead")}
          send={(category, words) => sendSetupReport(id, { category, words })}
        />
      )}
    </>
  );
}
