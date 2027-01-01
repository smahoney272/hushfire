import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useId, useState, type RefObject } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { AgeScreen } from "./AgeScreen";
import type { Born } from "../room/generated/protocol";
import { AddressForm } from "./AddressForm";
import { DiscordSignIn } from "./DiscordSignIn";
import type { SignedIn } from "./generated/protocol";
import { PasskeySignIn } from "./PasskeySignIn";
import type { Problem } from "./problem";
import { ProblemText } from "./ProblemText";
import { RecoveryCodeList } from "./RecoveryCodeList";
import { returnInvite, returnRoom } from "./returnRoom";
import { HomeLink, SignInFrame } from "./SignInFrame";

/** The element `useStepFocus` finds a step's heading in. */
type Screen = RefObject<HTMLDivElement | null>;

/** The first step: every way in that the instance offers. */
export function AddressStep({
  screen,
  methods,
  problem,
  discordProblem,
  onAddress,
  onSignedIn,
  onNewPasskey,
  onRecovery,
}: {
  screen: Screen;
  methods: { email: boolean; passkey: boolean; discord: boolean };
  problem: Problem | null;
  discordProblem: Problem | null;
  onAddress: (address: string) => Promise<void>;
  onSignedIn: (done: SignedIn) => void;
  onNewPasskey: () => void;
  onRecovery: () => void;
}) {
  const { t } = useTranslation();
  const problemId = useId();
  return (
    <SignInFrame screen={screen} title={t("account.signIn.title")}>
      {methods.email ? (
        <>
          <p>{t("account.signIn.lead", { name: instance.identity.name })}</p>
          <AddressForm problem={problem} onSubmit={onAddress} />
        </>
      ) : (
        // The address form shows it otherwise.
        <ProblemText id={problemId} problem={problem} />
      )}
      {methods.discord ? (
        <DiscordSignIn alone={!methods.email && !methods.passkey} problem={discordProblem} />
      ) : null}
      {methods.passkey ? (
        <PasskeySignIn alone={!methods.email} onSignedIn={onSignedIn} onNew={onNewPasskey} />
      ) : null}
      <p>
        <button type="button" className="account__link" onClick={onRecovery}>
          {t("account.recovery.instead")}
        </button>
      </p>
    </SignInFrame>
  );
}

/** The age screen, for a new account. */
export function AgeStep({
  screen,
  refused,
  onAge,
}: {
  screen: Screen;
  refused: boolean | undefined;
  onAge: (born: Born) => Promise<void>;
}) {
  const { t } = useTranslation();
  return (
    <div ref={screen}>
      <AgeScreen
        title={t("account.signUp.title")}
        help={t("account.signUp.help")}
        problem={refused}
        onAnswer={(born) => {
          void onAge(born);
        }}
      />
    </div>
  );
}

/** A Discord account was added to the signed-in account. */
export function DiscordAdded({ screen }: { screen: Screen }) {
  const { t } = useTranslation();
  return (
    <SignInFrame screen={screen} title={t("account.discord.addedTitle")}>
      <p role="status">{t("account.discord.added")}</p>
      <div className="board__buttons">
        <Link to="/account" className="hf-button hf-button--primary">
          {t("account.done.account")}
        </Link>
      </div>
    </SignInFrame>
  );
}

/** A new account's recovery codes, to save before going on. */
export function NewRecoveryCodes({
  screen,
  codes,
  onSaved,
}: {
  screen: Screen;
  codes: string[];
  onSaved: () => void;
}) {
  const { t } = useTranslation();
  return (
    <SignInFrame screen={screen} title={t("account.passkey.codesTitle")}>
      <p>{t("account.passkey.codesLead")}</p>
      <RecoveryCodeList codes={codes} />
      <p>{t("account.passkey.second")}</p>
      <div className="board__buttons">
        <Button variant="primary" onClick={onSaved}>
          {t("account.passkey.saved")}
        </Button>
      </div>
    </SignInFrame>
  );
}

/** Someone too young for this instance. */
export function TurnedAway({ screen }: { screen: Screen }) {
  const { t } = useTranslation();
  return (
    <SignInFrame screen={screen} title={t("account.signUp.title")}>
      <p role="alert">{t("room.age.here")}</p>
      <HomeLink />
    </SignInFrame>
  );
}

/** Signed in, with the way back to the room they came from, if they came from one. */
export function SignInDone({
  screen,
  deletionCancelled,
  onBack,
}: {
  screen: Screen;
  deletionCancelled: boolean;
  /** Goes back to the room this screen is shown in. */
  onBack?: (() => void) | undefined;
}) {
  const { t } = useTranslation();
  const [room] = useState(() => returnRoom());
  const [invite] = useState(() => returnInvite());
  return (
    <SignInFrame screen={screen} title={t("account.done.title")}>
      <p role="status">{t("account.done.lead")}</p>
      {deletionCancelled ? <p role="alert">{t("account.done.cancelled")}</p> : null}
      <div className="board__buttons">
        {onBack ? (
          <Button variant="primary" onClick={onBack}>
            {t("account.done.room")}
          </Button>
        ) : (
          <>
            {room ? (
              <Link to="/online/$room" params={{ room }} className="hf-button hf-button--primary">
                {t("account.done.room")}
              </Link>
            ) : null}
            {invite ? (
              <Link to="/join/$invite" params={{ invite }} className="hf-button hf-button--primary">
                {t("account.done.invite")}
              </Link>
            ) : null}
            <Link
              to="/account"
              className={`hf-button hf-button--${room || invite ? "secondary" : "primary"}`}
            >
              {t("account.done.account")}
            </Link>
            <Link to="/" className="hf-button hf-button--secondary">
              {t("nav.home")}
            </Link>
          </>
        )}
      </div>
    </SignInFrame>
  );
}
