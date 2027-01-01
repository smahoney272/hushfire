import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import { useStepFocus } from "../shared/useStepFocus";
import { useAccount } from "./AccountProvider";
import {
  discordVerify,
  passkeySignUp,
  readDiscordReturn,
  readLink,
  recover,
  sendCode,
  signUp,
  startPasskeySignUp,
  verifyCode,
  type Answer,
} from "./api";
import { CodeForm } from "./CodeForm";
import type { DiscordVerified, PasskeyChallenge, SignedIn, Verified } from "./generated/protocol";
import { PasskeyNameForm } from "./PasskeyNameForm";
import { problemOf, type Problem } from "./problem";
import { SignInFrame } from "./SignInFrame";
import {
  AddressStep,
  AgeStep,
  DiscordAdded,
  NewRecoveryCodes,
  SignInDone,
  TurnedAway,
} from "./SignInSteps";
import { makePasskey, passkeysWork } from "./webauthn";
import "../board/board.css";
import "./account.css";

/** Where signing in has got to. */
type Step =
  | { step: "address" }
  | { step: "code"; challenge: string; address: string }
  | { step: "checking" }
  | { step: "age"; signup: string; refused?: boolean }
  | { step: "recovery" }
  | { step: "turned-away" }
  | { step: "passkey-age"; refused?: boolean }
  | { step: "passkey-make"; challenge: PasskeyChallenge }
  | { step: "codes"; codes: string[] }
  | { step: "added" }
  | { step: "done"; deletionCancelled: boolean };

/**
 * Signing in, and signing up (ADR 0026): by email, an address, then the code sent to it, and for a
 * new address the age screen; or by passkey, with nothing typed, and the age screen to make an
 * account. A recovery code is the other way in.
 */
export function SignInScreen() {
  return <SignIn first={{ step: "address" }} />;
}

/**
 * Where an email's link leads: the code is in the link's fragment, so it's checked at once. The
 * fragment is cleared, so the code isn't left in the address bar or the history.
 */
export function EmailLinkScreen() {
  const [link] = useState(() => readLink(window.location.hash));
  useEffect(() => {
    if (window.location.hash) {
      window.history.replaceState(window.history.state, "", window.location.pathname);
    }
  }, []);
  return <SignIn first={{ step: "address" }} link={link} />;
}

/**
 * Where Discord sends the browser back: with a code to finish signing in, or because the person
 * said no. The query is cleared, so the code isn't left in the address bar or the history.
 */
export function DiscordReturnScreen() {
  const [back] = useState(() => readDiscordReturn(window.location.search));
  useEffect(() => {
    if (window.location.search) {
      window.history.replaceState(window.history.state, "", window.location.pathname);
    }
  }, []);
  return <SignIn first={{ step: "address" }} discord={back} />;
}

/**
 * Signing in without leaving a room. `onDone` is called once they're signed in, and have saved any
 * recovery codes.
 */
export function SignInHere({ onDone }: { onDone: () => void }) {
  return <SignIn first={{ step: "address" }} onDone={onDone} />;
}

function SignIn({
  first,
  link,
  discord,
  onDone,
}: {
  first: Step;
  link?: { challenge: string; code: string } | undefined;
  discord?: { code: string; state: string } | { error: string } | undefined;
  onDone?: () => void;
}) {
  const { t } = useTranslation();
  usePageTitle(t("account.signIn.title"));
  const { state, signedIn } = useAccount();
  const [step, setStep] = useState<Step>(
    link || (discord && "code" in discord) ? { step: "checking" } : first,
  );
  const [problem, setProblem] = useState<Problem | null>(null);
  // Shown beside the Discord button, since it's about Discord, not the address.
  const [discordProblem, setDiscordProblem] = useState<Problem | null>(
    discord && "error" in discord ? { reason: "discord-cancelled", triesLeft: null } : null,
  );
  const screen = useStepFocus<HTMLDivElement>(step.step);

  const fail = (answer: Answer<unknown> & { ok: false }) => setProblem(problemOf(answer));

  const finish = (done: SignedIn) => {
    signedIn(done.account);
    setProblem(null);
    if (done.recovery_codes) setStep({ step: "codes", codes: done.recovery_codes });
    else if (onDone && !done.deletion_cancelled) onDone();
    else setStep({ step: "done", deletionCancelled: done.deletion_cancelled });
  };

  const methods = instance.accounts.methods;
  const email = methods.includes("email");
  const passkey = methods.includes("passkey") && passkeysWork();
  const withDiscord = methods.includes("discord");

  const verified = (
    answer: Answer<Verified | DiscordVerified>,
    back: Step,
    failed: (answer: Answer<unknown> & { ok: false }) => void = fail,
  ) => {
    if (!answer.ok) {
      failed(answer);
      setStep(back);
      return;
    }
    setProblem(null);
    const value = answer.value;
    if (value.outcome === "new-account") setStep({ step: "age", signup: value.signup });
    else if (value.outcome === "added") {
      signedIn(value);
      setStep({ step: "added" });
    } else finish(value);
  };

  /** An age that can't be used: asked again if it isn't a date, and otherwise the end of it. */
  const ageRefused = (answer: Answer<unknown> & { ok: false }, again: Step) => {
    if (answer.reason === "bad-date") {
      setStep(again);
      return;
    }
    if (answer.reason === "refused") {
      setStep({ step: "turned-away" });
      return;
    }
    fail(answer);
    setStep({ step: "address" });
  };

  const checked = useRef(false);
  useEffect(() => {
    if (checked.current) return;
    if (link) {
      checked.current = true;
      void verifyCode(link.challenge, link.code).then((answer) =>
        verified(answer, { step: "address" }),
      );
    } else if (discord && "code" in discord) {
      checked.current = true;
      void discordVerify(discord.code, discord.state).then((answer) =>
        verified(answer, { step: "address" }, (refused) =>
          setDiscordProblem({ reason: refused.reason, triesLeft: null }),
        ),
      );
    }
    // Checked once, when the screen opens from a link.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [link, discord]);

  if (state.status === "off") {
    return (
      <SignInFrame screen={screen} title={t("account.signIn.title")}>
        <p>{t("account.off")}</p>
      </SignInFrame>
    );
  }

  switch (step.step) {
    case "address":
      return (
        <AddressStep
          screen={screen}
          methods={{ email, passkey, discord: withDiscord }}
          problem={problem}
          discordProblem={discordProblem}
          onAddress={async (address) => {
            const answer = await sendCode(address);
            if (!answer.ok) {
              fail(answer);
              return;
            }
            setProblem(null);
            setStep({ step: "code", challenge: answer.value.challenge, address });
          }}
          onSignedIn={finish}
          onNewPasskey={() => {
            setProblem(null);
            setStep({ step: "passkey-age" });
          }}
          onRecovery={() => {
            setProblem(null);
            setStep({ step: "recovery" });
          }}
        />
      );
    case "code":
      return (
        <SignInFrame screen={screen} title={t("account.code.title")}>
          <p>{t("account.code.lead", { address: step.address })}</p>
          <CodeForm
            label={t("account.code.label")}
            problem={problem}
            onSubmit={async (code) => {
              verified(await verifyCode(step.challenge, code), step);
            }}
          />
          <p>
            <button
              type="button"
              className="account__link"
              onClick={() => {
                setProblem(null);
                setStep({ step: "address" });
              }}
            >
              {t("account.code.again")}
            </button>
          </p>
        </SignInFrame>
      );
    case "checking":
      return (
        <SignInFrame screen={screen} title={t("account.signIn.title")}>
          <p role="status">{t("account.code.checking")}</p>
        </SignInFrame>
      );
    case "age":
      return (
        <AgeStep
          screen={screen}
          refused={step.refused}
          onAge={async (born) => {
            const answer = await signUp(step.signup, born);
            if (answer.ok) finish(answer.value);
            else ageRefused(answer, { ...step, refused: true });
          }}
        />
      );
    case "passkey-age":
      return (
        <AgeStep
          screen={screen}
          refused={step.refused}
          onAge={async (born) => {
            const answer = await startPasskeySignUp(born);
            if (!answer.ok) {
              ageRefused(answer, { step: "passkey-age", refused: true });
              return;
            }
            setProblem(null);
            setStep({ step: "passkey-make", challenge: answer.value });
          }}
        />
      );
    case "passkey-make":
      return (
        <SignInFrame screen={screen} title={t("account.passkey.makeTitle")}>
          <p>{t("account.passkey.makeLead", { name: instance.identity.name })}</p>
          <PasskeyNameForm
            problem={problem}
            submitLabel={t("account.passkey.make")}
            onSubmit={async (name) => {
              const made = await makePasskey(step.challenge.options);
              if (!made.ok) {
                fail(made);
                return;
              }
              const answer = await passkeySignUp(step.challenge.ceremony, made.value, name);
              if (answer.ok) {
                finish(answer.value);
                return;
              }
              fail(answer);
              // The ceremony is used or has run out: start again from the age screen.
              if (answer.reason !== "bad-name") setStep({ step: "passkey-age" });
            }}
          />
        </SignInFrame>
      );
    case "added":
      return <DiscordAdded screen={screen} />;
    case "codes":
      return (
        <NewRecoveryCodes
          screen={screen}
          codes={step.codes}
          onSaved={() => {
            if (onDone) onDone();
            else setStep({ step: "done", deletionCancelled: false });
          }}
        />
      );
    case "turned-away":
      return <TurnedAway screen={screen} />;
    case "recovery":
      return (
        <SignInFrame screen={screen} title={t("account.recovery.title")}>
          <p>{t("account.recovery.lead")}</p>
          <CodeForm
            label={t("account.recovery.label")}
            problem={problem}
            onSubmit={async (code) => {
              const answer = await recover(code);
              if (answer.ok) finish(answer.value);
              else fail(answer);
            }}
          />
          <p>
            <button
              type="button"
              className="account__link"
              onClick={() => {
                setProblem(null);
                setStep({ step: "address" });
              }}
            >
              {email ? t("account.recovery.email") : t("account.recovery.back")}
            </button>
          </p>
        </SignInFrame>
      );
    case "done":
      return (
        <SignInDone screen={screen} deletionCancelled={step.deletionCancelled} onBack={onDone} />
      );
  }
}
