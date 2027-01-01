import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { startDiscord } from "./api";
import { goToDiscord } from "./discord";
import type { Problem } from "./problem";
import { ProblemText } from "./ProblemText";

/** Signing in with Discord: off to Discord's own page, which sends the browser back here. */
export function DiscordSignIn({ alone, problem }: { alone: boolean; problem: Problem | null }) {
  const { t } = useTranslation();
  const id = useId();
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<Problem | null>(null);
  return (
    <section className="account__passkey" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-subheading">
        {t("account.discord.title")}
      </h2>
      <p>{t("account.discord.lead")}</p>
      <ProblemText id={`${id}-problem`} problem={refused ?? problem} />
      <div className="board__buttons">
        <Button
          variant={alone ? "primary" : "secondary"}
          disabled={busy}
          onClick={() => {
            setBusy(true);
            void goToDiscord(startDiscord).then((answer) => {
              setBusy(false);
              if (answer) setRefused(answer);
            });
          }}
        >
          {t("account.discord.signIn")}
        </Button>
      </div>
    </section>
  );
}
