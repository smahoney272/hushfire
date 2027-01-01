import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { SignInHere } from "../account/SignInScreen";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import { useStepFocus } from "../shared/useStepFocus";
import { becomeOperator, fetchProgress, giveCode } from "./api";
import { ChoicesForm } from "./ChoicesForm";
import type { SetupProgress, SetupRefused } from "./generated/protocol";
import { SetupCodeForm } from "./SetupCodeForm";
import "../board/board.css";

/**
 * Opening a new instance (ADR 0053): the code from the server's log, an account, and then what its
 * operator has to decide.
 */
export function SetupScreen() {
  const { t } = useTranslation();
  usePageTitle(t("setup.title"));
  const { state: account, refresh } = useAccount();
  const [progress, setProgress] = useState<SetupProgress | "loading" | "failed">("loading");
  const [opened, setOpened] = useState(false);
  const [problem, setProblem] = useState<SetupRefused>();
  const [signingIn, setSigningIn] = useState(false);

  const load = useCallback(async () => {
    const answer = await fetchProgress();
    setProgress(answer.ok ? answer.value : "failed");
  }, []);
  const who = account.status === "signed-in" ? account.account.id : account.status;
  useEffect(() => {
    let live = true;
    void fetchProgress().then((answer) => {
      if (live) setProgress(answer.ok ? answer.value : "failed");
    });
    return () => {
      live = false;
    };
  }, [who]);

  const signedOut = account.status === "signed-out";
  // Signing in keeps the screen until any new recovery codes are saved.
  const step = opened
    ? "opened"
    : signingIn
      ? "sign-in"
      : typeof progress === "string"
        ? progress
        : progress.open
          ? "open"
          : account.status === "loading"
            ? "loading"
            : progress.operator
              ? "choices"
              : !progress.code_given
                ? "code"
                : signedOut
                  ? "account"
                  : "operator";
  const screen = useStepFocus<HTMLDivElement>(step);

  const frame = (title: string, children: ReactNode) => (
    <div className="board" ref={screen}>
      <h1 className="hf-title">{title}</h1>
      {children}
    </div>
  );
  const name = instance.identity.name;

  switch (step) {
    case "loading":
      return frame(t("setup.title"), <p role="status">{t("setup.loading")}</p>);
    case "failed":
      return frame(
        t("setup.title"),
        <>
          <p role="alert" className="board__problem">
            {t("setup.problem.unavailable")}
          </p>
          <div className="board__buttons">
            <Button onClick={() => void load()}>{t("setup.retry")}</Button>
          </div>
        </>,
      );
    case "open":
      return frame(
        t("setup.title"),
        <>
          <p>{t("setup.already", { name })}</p>
          <div className="board__buttons">
            <Link to="/" className="hf-button hf-button--secondary">
              {t("nav.home")}
            </Link>
          </div>
        </>,
      );
    case "code":
      return frame(
        t("setup.title"),
        <>
          <p>{t("setup.code.lead", { name })}</p>
          <SetupCodeForm
            onSubmit={async (code) => {
              const answer = await giveCode(code);
              if (!answer.ok) return answer.reason;
              await load();
              return undefined;
            }}
          />
          {signedOut ? (
            <p>
              {t("setup.code.already")} <Link to="/sign-in">{t("nav.signIn")}</Link>
            </p>
          ) : null}
        </>,
      );
    case "account":
      return frame(
        t("setup.account.title"),
        <>
          <p>{t("setup.account.lead", { name })}</p>
          <div className="board__buttons">
            <Button variant="primary" onClick={() => setSigningIn(true)}>
              {t("setup.account.go")}
            </Button>
          </div>
        </>,
      );
    case "sign-in":
      return (
        <div ref={screen}>
          <SignInHere onDone={() => setSigningIn(false)} />
        </div>
      );
    case "operator":
      return frame(
        t("setup.operator.title"),
        <>
          <p>{t("setup.operator.lead", { name })}</p>
          {problem ? (
            <p role="alert" className="board__problem">
              {t(`setup.problem.${problem}`)}
            </p>
          ) : null}
          <div className="board__buttons">
            <Button
              variant="primary"
              onClick={() => {
                void becomeOperator().then(async (answer) => {
                  setProblem(answer.ok ? undefined : answer.reason);
                  if (answer.ok) await refresh();
                  await load();
                });
              }}
            >
              {t("setup.operator.go")}
            </Button>
          </div>
        </>,
      );
    case "choices":
      return frame(t("setup.choices.title"), <ChoicesForm onOpened={() => setOpened(true)} />);
    case "opened":
      return frame(
        t("setup.opened.title", { name }),
        <>
          <p>{t("setup.opened.lead")}</p>
          <div className="board__buttons">
            <Link to="/moderation" className="hf-button hf-button--primary">
              {t("nav.moderation")}
            </Link>
            <Link to="/safety" className="hf-button hf-button--secondary">
              {t("safety.title")}
            </Link>
          </div>
        </>,
      );
  }
}
