import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { usePageTitle } from "../shared/usePageTitle";
import { changeTeam, fetchTeam, type Answer } from "./api";
import type { ConsoleRefused, TeamRole, TeamRow } from "./generated/protocol";
import { Problem } from "./Problem";
import "../board/board.css";
import "./console.css";

const ROLES: TeamRole[] = ["moderator", "auditor"];

/** Where an operator adds and removes moderators and auditors. */
export function TeamScreen() {
  const { t } = useTranslation();
  usePageTitle(t("console.team.title"));
  const { state } = useAccount();
  const [team, setTeam] = useState<TeamRow[]>();
  const [unseen, setUnseen] = useState<ConsoleRefused>();
  const [who, setWho] = useState("");
  const [role, setRole] = useState<TeamRole>("moderator");
  const [problem, setProblem] = useState<string>();
  const [done, setDone] = useState("");
  const busy = useRef(false);
  const members = useRef<HTMLHeadingElement>(null);
  const id = useId();
  const me = state.status === "signed-in" ? state.account.id : undefined;

  const take = useCallback((answer: Answer<TeamRow[]>) => {
    if (answer.ok) setTeam(answer.value);
    setUnseen(answer.ok ? undefined : answer.refusal.reason);
  }, []);
  useEffect(() => {
    let live = true;
    void fetchTeam().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [take]);

  /** Makes a change, and returns whether it was made. */
  const change = async (whom: string, to: TeamRole | null, said: string) => {
    if (busy.current) return false;
    busy.current = true;
    setProblem(undefined);
    setDone("");
    const answer = await changeTeam({ who: whom, role: to });
    if (answer.ok) {
      take(await fetchTeam());
      setDone(said);
    } else setProblem(t(`console.problem.${answer.refusal.reason}`));
    busy.current = false;
    return answer.ok;
  };
  const save = async () => {
    const whom = who.trim();
    if (!whom) {
      setDone("");
      setProblem(t("console.team.empty"));
      return;
    }
    if (await change(whom, role, t(`console.team.saved_${role}`, { who: whom }))) setWho("");
  };

  return (
    <div className="board">
      <h1 className="hf-title">{t("console.team.title")}</h1>
      {unseen ? (
        <Problem
          reason={unseen}
          onRetry={() => {
            setUnseen(undefined);
            void fetchTeam().then(take);
          }}
        />
      ) : null}
      {!team && !unseen ? <p role="status">{t("console.loading")}</p> : null}
      {team && !unseen ? (
        <>
          <section aria-labelledby={`${id}-members`} className="console__part">
            <h2 id={`${id}-members`} ref={members} tabIndex={-1} className="hf-heading">
              {t("console.team.members")}
            </h2>
            <ul className="console__list console__members">
              {team.map(({ account, role: theirs, address }) => {
                const name = address ?? account;
                return (
                  <li key={account}>
                    <span className="console__who">
                      <strong>{address ?? t("console.team.noAddress", { account })}</strong>
                      <span className="console__more">
                        {t(`console.role.${theirs}`)}
                        {account === me ? `. ${t("console.team.you")}` : null}
                      </span>
                    </span>
                    {theirs === "operator" ? null : (
                      <Button
                        aria-label={t("console.team.removeLabel", { who: name })}
                        onClick={() => {
                          const said = t("console.team.removed", { who: name });
                          void change(account, null, said).then((gone) => {
                            // The button they pressed is gone.
                            if (gone) members.current?.focus();
                          });
                        }}
                      >
                        {t("console.team.remove")}
                      </Button>
                    )}
                  </li>
                );
              })}
            </ul>
            <p className="hf-small board__muted">{t("console.team.operators")}</p>
          </section>
          <p role="status">{done}</p>
          <form
            className="board__start"
            noValidate
            onSubmit={(event) => {
              event.preventDefault();
              void save();
            }}
          >
            <h2 className="hf-heading">{t("console.team.add")}</h2>
            <div className="board__field">
              <label htmlFor={`${id}-who`}>{t("console.team.who")}</label>
              <p id={`${id}-help`} className="hf-small board__muted">
                {t("console.team.whoHelp")}
              </p>
              <input
                id={`${id}-who`}
                type="text"
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                required
                value={who}
                aria-invalid={problem !== undefined}
                aria-describedby={`${id}-help${problem ? ` ${id}-problem` : ""}`}
                onChange={(event) => setWho(event.target.value)}
              />
            </div>
            <fieldset className="console__setting">
              <legend className="hf-subheading">{t("console.team.role")}</legend>
              {ROLES.map((one) => (
                <label key={one} className="board__check">
                  <input
                    type="radio"
                    name={`${id}-role`}
                    checked={role === one}
                    onChange={() => setRole(one)}
                  />
                  {t(`console.team.does.${one}`)}
                </label>
              ))}
            </fieldset>
            {problem ? (
              <p id={`${id}-problem`} role="alert" className="board__problem">
                {problem}
              </p>
            ) : null}
            <div className="board__buttons">
              <Button type="submit" variant="primary">
                {t("console.team.save")}
              </Button>
              <Link to="/console" className="hf-button hf-button--secondary">
                {t("console.back")}
              </Link>
            </div>
          </form>
        </>
      ) : null}
    </div>
  );
}
