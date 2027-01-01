import { Button, Picture, useAnnounce } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { Blocks } from "../moderation/Blocks";
import { Standing } from "../moderation/Standing";
import { photoOf } from "../shared/photoOf";
import { usePageTitle } from "../shared/usePageTitle";
import { useAccount } from "./AccountProvider";
import { AddressForm } from "./AddressForm";
import { AgeGroup } from "./AgeGroup";
import { CountryPart } from "./CountryPart";
import {
  addEmail,
  addPasskey,
  deleteAccount,
  endOtherSessions,
  endSession,
  fetchSessions,
  newRecoveryCodes,
  removeMethod,
  sendAddCode,
  startAddingDiscord,
  startAddingPasskey,
} from "./api";
import { CodeForm } from "./CodeForm";
import { goToDiscord } from "./discord";
import { DownloadData } from "./DownloadData";
import type { AccountView, PasskeyChallenge, SessionView } from "./generated/protocol";
import { PasskeyNameForm } from "./PasskeyNameForm";
import { problemOf, type Problem } from "./problem";
import { ProblemText } from "./ProblemText";
import { RecoveryCodeList } from "./RecoveryCodeList";
import { makePasskey, passkeysWork } from "./webauthn";
import "../board/board.css";
import "./account.css";

/** Runs an async handler from an event, which expects nothing back. */
const act = (run: () => Promise<void>) => (): void => {
  void run();
};

/**
 * The signed-in account (ADR 0026): its ways in, where it's signed in, recovery codes, signing out
 * downloading its data and deleting it.
 */
export function AccountScreen() {
  const { t } = useTranslation();
  usePageTitle(t("account.title"));
  const { state } = useAccount();
  if (state.status === "off") {
    return (
      <div className="board account">
        <h1 className="hf-title">{t("account.title")}</h1>
        <p>{t("account.off")}</p>
      </div>
    );
  }
  if (state.status === "loading") {
    return (
      <div className="board account">
        <h1 className="hf-title">{t("account.title")}</h1>
        <p role="status">{t("account.loading")}</p>
      </div>
    );
  }
  if (state.status === "signed-out") {
    return (
      <div className="board account">
        <h1 className="hf-title">{t("account.title")}</h1>
        {state.deleting ? (
          <p role="alert">{t("account.delete.started")}</p>
        ) : (
          <p>{t("account.signedOut")}</p>
        )}
        <div className="board__buttons">
          <Link to="/sign-in" className="hf-button hf-button--primary">
            {t("nav.signIn")}
          </Link>
        </div>
      </div>
    );
  }
  return <SignedInAccount account={state.account} />;
}

function SignedInAccount({ account }: { account: AccountView }) {
  const { t } = useTranslation();
  const { signOut, refresh } = useAccount();
  return (
    <div className="board account">
      <h1 className="hf-title">{t("account.title")}</h1>
      <p>{t("account.lead", { name: instance.identity.name })}</p>
      <Standing banned={account.banned} unseen={account.unseen} onSeen={refresh} />
      <section className="account__section hf-paper" aria-labelledby="account-profile">
        <h2 id="account-profile" className="hf-subheading">
          {t("profile.title")}
        </h2>
        <p className="account__who">
          <Picture
            name={account.profile.name ?? ""}
            picture={account.profile.picture ?? undefined}
            photo={photoOf(account.photo)}
            size={52}
          />
          <span>{account.profile.name ?? t("profile.noName")}</span>
        </p>
        <div className="board__buttons">
          <Link to="/account/profile" className="hf-button hf-button--secondary">
            {t("profile.change")}
          </Link>
          <Link to="/you/games" className="hf-button hf-button--secondary">
            {t("history.title")}
          </Link>
          <Link to="/friends" className="hf-button hf-button--secondary">
            {t("friends.title")}
          </Link>
          <Link to="/friends/reach" className="hf-button hf-button--secondary">
            {t("friends.reach.title")}
          </Link>
          <Link to="/messages" className="hf-button hf-button--secondary">
            {t("messages.title")}
          </Link>
        </div>
      </section>
      {instance.rooms.online === "off" ? null : <Blocks />}
      <AgeGroup account={account} />
      {account.country ? <CountryPart kept={account.country} /> : null}
      <Methods account={account} />
      <Sessions />
      <Recovery account={account} />
      <section className="account__section hf-paper" aria-labelledby="account-sign-out">
        <h2 id="account-sign-out" className="hf-subheading">
          {t("account.signOut.title")}
        </h2>
        <div className="board__buttons">
          <Button onClick={() => void signOut()}>{t("account.signOut.go")}</Button>
        </div>
      </section>
      <section className="account__section hf-paper" aria-labelledby="account-data">
        <h2 id="account-data" className="hf-subheading">
          {t("account.data.title")}
        </h2>
        <p>{t("account.data.about")}</p>
        <p>{t("account.data.leftOut")}</p>
        <DownloadData />
      </section>
      <Deletion />
    </div>
  );
}

/** The account's ways in, and adding or removing one. */
function Methods({ account }: { account: AccountView }) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const { signedIn } = useAccount();
  const [problem, setProblem] = useState<Problem | null>(null);
  const [adding, setAdding] = useState<{ challenge: string; address: string } | null>(null);
  const id = useId();
  const only = account.methods.length === 1;
  return (
    <section className="account__section hf-paper" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-subheading">
        {t("account.methods.title")}
      </h2>
      <ul className="account__list">
        {account.methods.map((method) => (
          <li key={method.id} className="account__item">
            <span>
              <span className="account__kind">
                {t(`account.methods.kind.${method.kind}`, { defaultValue: method.kind })}
              </span>{" "}
              {method.label}
            </span>
            {only ? (
              <span className="hf-small board__muted">{t("account.methods.last")}</span>
            ) : (
              <Button
                aria-label={t("account.methods.removeLabel", { label: method.label })}
                onClick={act(async () => {
                  const answer = await removeMethod(method.id);
                  if (!answer.ok) {
                    setProblem(problemOf(answer));
                    return;
                  }
                  setProblem(null);
                  signedIn(answer.value);
                  announce(t("account.methods.removed", { label: method.label }));
                })}
              >
                {t("account.methods.remove")}
              </Button>
            )}
          </li>
        ))}
      </ul>
      {instance.accounts.methods.includes("email") ? (
        <>
          <h3 className="hf-small account__minor">{t("account.methods.add")}</h3>
          {adding ? (
            <>
              <p>{t("account.code.lead", { address: adding.address })}</p>
              <CodeForm
                label={t("account.code.label")}
                problem={problem}
                onSubmit={async (code) => {
                  const answer = await addEmail(adding.challenge, code);
                  if (!answer.ok) {
                    setProblem(problemOf(answer));
                    return;
                  }
                  setProblem(null);
                  setAdding(null);
                  signedIn(answer.value);
                  announce(t("account.methods.added", { label: adding.address }));
                }}
              />
            </>
          ) : (
            <AddressForm
              problem={problem}
              submitLabel={t("account.methods.send")}
              onSubmit={async (address) => {
                const answer = await sendAddCode(address);
                if (!answer.ok) {
                  setProblem(problemOf(answer));
                  return;
                }
                setProblem(null);
                setAdding({ challenge: answer.value.challenge, address });
              }}
            />
          )}
        </>
      ) : null}
      {instance.accounts.methods.includes("passkey") && passkeysWork() ? <AddPasskey /> : null}
      {instance.accounts.methods.includes("discord") &&
      !account.methods.some((m) => m.kind === "discord") ? (
        <AddDiscord />
      ) : null}
    </section>
  );
}

/**
 * Adding a passkey. The ceremony is fetched first, then the person names the passkey and presses
 * the button, so the browser asks straight from the press.
 */
function AddPasskey() {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const { signedIn } = useAccount();
  const [problem, setProblem] = useState<Problem | null>(null);
  const [challenge, setChallenge] = useState<PasskeyChallenge | null>(null);
  return (
    <>
      <h3 className="hf-small account__minor">{t("account.passkey.add")}</h3>
      <p>{t("account.passkey.addLead")}</p>
      {challenge ? (
        <PasskeyNameForm
          problem={problem}
          submitLabel={t("account.passkey.make")}
          onSubmit={async (name) => {
            const made = await makePasskey(challenge.options);
            if (!made.ok) {
              setProblem(problemOf(made));
              return;
            }
            const answer = await addPasskey(challenge.ceremony, made.value, name);
            if (!answer.ok) {
              setProblem(problemOf(answer));
              if (answer.reason !== "bad-name") setChallenge(null);
              return;
            }
            setProblem(null);
            setChallenge(null);
            signedIn(answer.value);
            announce(t("account.methods.added", { label: name }));
          }}
        />
      ) : (
        <>
          <ProblemText id="account-passkey-problem" problem={problem} />
          <div className="board__buttons">
            <Button
              onClick={act(async () => {
                const answer = await startAddingPasskey();
                if (!answer.ok) {
                  setProblem(problemOf(answer));
                  return;
                }
                setProblem(null);
                setChallenge(answer.value);
              })}
            >
              {t("account.passkey.add")}
            </Button>
          </div>
        </>
      )}
    </>
  );
}

/** Adding a Discord account: off to Discord's own page, which sends the browser back. */
function AddDiscord() {
  const { t } = useTranslation();
  const [problem, setProblem] = useState<Problem | null>(null);
  return (
    <>
      <h3 className="hf-small account__minor">{t("account.discord.add")}</h3>
      <ProblemText id="account-discord-problem" problem={problem} />
      <div className="board__buttons">
        <Button onClick={act(async () => setProblem(await goToDiscord(startAddingDiscord)))}>
          {t("account.discord.add")}
        </Button>
      </div>
    </>
  );
}

/** Where the account is signed in, and ending those sessions. */
function Sessions() {
  const { t, i18n } = useTranslation();
  const announce = useAnnounce();
  const { signedOut } = useAccount();
  const [sessions, setSessions] = useState<SessionView[] | null>(null);
  const [problem, setProblem] = useState<Problem | null>(null);
  const id = useId();
  const load = useCallback(async () => {
    const answer = await fetchSessions();
    if (answer.ok) setSessions(answer.value);
    else setProblem(problemOf(answer));
  }, []);
  useEffect(() => {
    let live = true;
    void fetchSessions().then((answer) => {
      if (!live) return;
      if (answer.ok) setSessions(answer.value);
      else setProblem(problemOf(answer));
    });
    return () => {
      live = false;
    };
  }, []);
  const when = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "short" });
  const others = (sessions ?? []).filter((s) => !s.current).length;
  return (
    <section className="account__section hf-paper" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-subheading">
        {t("account.sessions.title")}
      </h2>
      {sessions === null ? (
        <p role="status">{t("account.loading")}</p>
      ) : (
        <ul className="account__list">
          {sessions.map((session) => {
            const kind = t(`account.sessions.device.${session.device}`, {
              defaultValue: t("account.sessions.device.unknown"),
            });
            // Where it was last used tells two phones apart, for a screen reader too.
            const device =
              session.place === null
                ? kind
                : t("account.sessions.deviceNear", { device: kind, place: session.place });
            const lastUsed = when.format(new Date(session.last_used * 1000));
            return (
              <li key={session.id} className="account__item">
                <span>
                  {kind}
                  {session.current ? ` (${t("account.sessions.current")})` : ""}
                  <br />
                  <span className="hf-small board__muted">
                    {session.place === null
                      ? t("account.sessions.lastUsed", { when: lastUsed })
                      : t("account.sessions.lastUsedNear", {
                          when: lastUsed,
                          place: session.place,
                        })}
                  </span>
                </span>
                {session.current ? null : (
                  <Button
                    aria-label={t("account.sessions.endLabel", { device })}
                    onClick={act(async () => {
                      const answer = await endSession(session.id);
                      if (!answer.ok) {
                        setProblem(problemOf(answer));
                        return;
                      }
                      announce(t("account.sessions.ended"));
                      await load();
                    })}
                  >
                    {t("account.sessions.end")}
                  </Button>
                )}
              </li>
            );
          })}
        </ul>
      )}
      <ProblemText id={`${id}-problem`} problem={problem} />
      {others > 0 ? (
        <div className="board__buttons">
          <Button
            onClick={act(async () => {
              const answer = await endOtherSessions();
              if (!answer.ok) {
                if (answer.reason === "signed-out") signedOut();
                setProblem(problemOf(answer));
                return;
              }
              announce(t("account.sessions.endedOthers"));
              await load();
            })}
          >
            {t("account.sessions.endOthers")}
          </Button>
        </div>
      ) : null}
    </section>
  );
}

/** Recovery codes: how many are left, and a new set, shown once. */
function Recovery({ account }: { account: AccountView }) {
  const { t } = useTranslation();
  const { refresh } = useAccount();
  const [codes, setCodes] = useState<string[] | null>(null);
  const [problem, setProblem] = useState<Problem | null>(null);
  const id = useId();
  return (
    <section className="account__section hf-paper" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-subheading">
        {t("account.recovery.title")}
      </h2>
      <p>{t("account.recovery.about")}</p>
      <p>{t("account.recovery.left", { count: account.recovery_codes_left })}</p>
      {codes ? <RecoveryCodeList codes={codes} /> : null}
      <ProblemText id={`${id}-problem`} problem={problem} />
      <div className="board__buttons">
        <Button
          onClick={act(async () => {
            const answer = await newRecoveryCodes();
            if (!answer.ok) {
              setProblem(problemOf(answer));
              return;
            }
            setProblem(null);
            setCodes(answer.value.codes);
            await refresh();
          })}
        >
          {account.recovery_codes_left > 0
            ? t("account.recovery.replace")
            : t("account.recovery.make")}
        </Button>
      </div>
    </section>
  );
}

/** Deleting the account, after a second tap: it waits seven days, and signing in cancels it. */
function Deletion() {
  const { t } = useTranslation();
  const { signedOut } = useAccount();
  const [asking, setAsking] = useState(false);
  const [problem, setProblem] = useState<Problem | null>(null);
  const id = useId();
  return (
    <section className="account__section hf-paper" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-subheading">
        {t("account.delete.title")}
      </h2>
      <p>{t("account.delete.about")}</p>
      <p>{t("account.delete.stays")}</p>
      <ProblemText id={`${id}-problem`} problem={problem} />
      {asking ? (
        <>
          <p role="alert">{t("account.delete.sure")}</p>
          <p>{t("account.delete.first")}</p>
          <DownloadData />
          <div className="board__buttons">
            <Button
              variant="danger"
              icon="×"
              onClick={act(async () => {
                const answer = await deleteAccount();
                if (!answer.ok) {
                  setProblem(problemOf(answer));
                  return;
                }
                signedOut(true);
              })}
            >
              {t("account.delete.yes")}
            </Button>
            <Button variant="primary" onClick={() => setAsking(false)}>
              {t("account.delete.no")}
            </Button>
          </div>
        </>
      ) : (
        <div className="board__buttons">
          <Button onClick={() => setAsking(true)}>{t("account.delete.ask")}</Button>
        </div>
      )}
    </section>
  );
}
