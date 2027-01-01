import { Button, Picture, useAnnounce } from "@hushfire/ui";
import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { removePhoto, uploadPhoto, type Answer } from "../account/api";
import type { AccountView } from "../account/generated/protocol";
import { problemOf, type Problem } from "../account/problem";
import { ProblemText } from "../account/ProblemText";
import { instance } from "../instance";
import { photoOf } from "../shared/photoOf";
import { smaller } from "./smaller";

/**
 * A photo of their own, for accounts that are 18 or over where the instance has them (ADR 0060). It's kept as
 * soon as it's chosen, and one they have can always be removed.
 */
export function Photo({ account }: { account: AccountView }) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const { signedIn, signedOut } = useAccount();
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const [problem, setProblem] = useState<Problem>();
  const [doing, setDoing] = useState<"sending" | "removing">();
  const { photo } = account;
  const offered = instance.safety.photos && account.age_band === "18+" && !account.banned;
  if (!offered && !photo) return null;

  const change = async (what: "sending" | "removing", ask: () => Promise<Answer<AccountView>>) => {
    if (doing) return;
    setProblem(undefined);
    setDoing(what);
    const answer = await ask();
    setDoing(undefined);
    // So choosing the same file again is a change.
    if (input.current) input.current.value = "";
    if (answer.ok) {
      signedIn(answer.value);
      announce(t(what === "sending" ? "profile.photo.saved" : "profile.photo.removed"));
      // The button they pressed is gone.
      if (what === "removing") heading.current?.focus();
    } else if (answer.reason === "signed-out") signedOut();
    else setProblem(problemOf(answer));
  };

  return (
    <section className="profile__photo" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} ref={heading} tabIndex={-1} className="hf-subheading">
        {t("profile.photo.title")}
      </h2>
      <p>{t("profile.photo.who")}</p>
      {photo ? (
        <Picture
          name={account.profile.name ?? ""}
          picture={account.profile.picture ?? undefined}
          photo={photoOf(photo)}
          size={96}
          label={t("profile.photo.yours")}
        />
      ) : null}
      {offered ? (
        <div className="board__field">
          <label htmlFor={`${id}-file`}>
            {t(photo ? "profile.photo.another" : "profile.photo.choose")}
          </label>
          <p id={`${id}-help`} className="hf-small board__muted">
            {t("profile.photo.help")}
          </p>
          <input
            id={`${id}-file`}
            ref={input}
            type="file"
            accept="image/jpeg,image/png,image/webp"
            aria-invalid={problem !== undefined}
            aria-describedby={`${id}-help${problem ? ` ${id}-problem` : ""}`}
            onChange={(event) => {
              const file = event.target.files?.[0];
              if (file) void change("sending", async () => uploadPhoto(await smaller(file)));
            }}
          />
        </div>
      ) : (
        <p>{t("profile.photo.off")}</p>
      )}
      {/* Always there, so a screen reader hears what's put in it. */}
      <p role="status" className="profile__doing">
        {doing === "sending" ? t("profile.photo.sending") : null}
      </p>
      <ProblemText id={`${id}-problem`} problem={problem ?? null} />
      {photo ? (
        <div className="board__buttons">
          <Button
            aria-disabled={doing !== undefined}
            onClick={() => void change("removing", removePhoto)}
          >
            {t("profile.photo.remove")}
          </Button>
        </div>
      ) : null}
    </section>
  );
}
