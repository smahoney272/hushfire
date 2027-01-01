import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { passkeySignIn, startPasskeySignIn } from "./api";
import type { PasskeyChallenge, SignedIn } from "./generated/protocol";
import type { Problem } from "./problem";
import { ProblemText } from "./ProblemText";
import { answerWithPasskey } from "./webauthn";

/** How long a passkey ceremony is good for, less a margin for the person to answer it. */
const CEREMONY_FRESH_MS = 4 * 60 * 1000;

/**
 * Signing in with a passkey. The ceremony is fetched before the button is pressed, so the browser
 * asks for the passkey straight from the press, as some browsers require.
 */
export function PasskeySignIn({
  alone,
  onSignedIn,
  onNew,
}: {
  alone: boolean;
  onSignedIn: (done: SignedIn) => void;
  onNew: () => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busy, setBusy] = useState(false);
  const ready = useRef<{ challenge: PasskeyChallenge; at: number } | null>(null);
  const prepare = async () => {
    const answer = await startPasskeySignIn();
    ready.current = answer.ok ? { challenge: answer.value, at: Date.now() } : null;
  };
  useEffect(() => {
    void prepare();
  }, []);
  const signIn = async () => {
    let challenge = ready.current;
    ready.current = null;
    if (!challenge || Date.now() - challenge.at > CEREMONY_FRESH_MS) {
      const answer = await startPasskeySignIn();
      if (!answer.ok) {
        setProblem({ reason: answer.reason, triesLeft: null });
        return;
      }
      challenge = { challenge: answer.value, at: Date.now() };
    }
    const used = await answerWithPasskey(challenge.challenge.options);
    const answer = used.ok ? await passkeySignIn(challenge.challenge.ceremony, used.value) : used;
    if (answer.ok) {
      onSignedIn(answer.value);
      return;
    }
    setProblem({ reason: answer.reason, triesLeft: null });
    void prepare();
  };
  return (
    <section className="account__passkey" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-subheading">
        {t("account.passkey.title")}
      </h2>
      <p>{alone ? t("account.passkey.leadAlone") : t("account.passkey.lead")}</p>
      <ProblemText id={`${id}-problem`} problem={problem} />
      <div className="board__buttons">
        <Button
          variant={alone ? "primary" : "secondary"}
          disabled={busy}
          onClick={() => {
            setBusy(true);
            void signIn().finally(() => setBusy(false));
          }}
        >
          {t("account.passkey.signIn")}
        </Button>
        <Button onClick={onNew}>{t("account.passkey.new")}</Button>
      </div>
    </section>
  );
}
