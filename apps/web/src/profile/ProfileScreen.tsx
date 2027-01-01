import { Button, Picture, pictureNames, useAnnounce } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { changeProfile, type Refused } from "../account/api";
import type { ProfileView, PronounsFor } from "../account/generated/protocol";
import { problemOf, type Problem } from "../account/problem";
import { ProblemText } from "../account/ProblemText";
import { NameReview } from "../report/NameReview";
import { UsualPronouns } from "../shared/UsualPronouns";
import { usePageTitle } from "../shared/usePageTitle";
import { Photo } from "./Photo";
import { Thanks } from "./Thanks";
import "../board/board.css";
import "../account/account.css";
import "./profile.css";

/** Which field a refusal is about, and whether a moderator can look at it again. */
const about: Partial<Record<Refused, { part: "name" | "pronouns"; reviewed: boolean }>> = {
  "name-blocked": { part: "name", reviewed: true },
  impersonates: { part: "name", reviewed: true },
  "name-changed": { part: "name", reviewed: false },
  "pronouns-blocked": { part: "pronouns", reviewed: true },
};

const audiences: readonly PronounsFor[] = ["everyone", "spaces", "nobody"];

/** The most characters in a name, or in pronouns. */
const most = 24;

/** What rooms and spaces offer someone first: their name, pronouns and picture (ADR 0059). */
export function ProfileScreen() {
  const { t } = useTranslation();
  usePageTitle(t("profile.title"));
  const { state } = useAccount();
  return (
    <div className="board">
      <h1 className="hf-title">{t("profile.title")}</h1>
      {state.status === "loading" ? <p role="status">{t("account.loading")}</p> : null}
      {state.status === "off" ? <p>{t("account.off")}</p> : null}
      {state.status === "signed-out" ? (
        <>
          <p>{t("account.signedOut")}</p>
          <div className="board__buttons">
            <Link to="/sign-in" className="hf-button hf-button--primary">
              {t("nav.signIn")}
            </Link>
          </div>
        </>
      ) : null}
      {state.status === "signed-in" ? (
        <>
          <ProfileForm now={state.account.profile} />
          <Photo account={state.account} />
          <Thanks />
          <div className="board__buttons">
            <Link to="/profile/others" className="hf-button hf-button--secondary">
              {t("person.own.title")}
            </Link>
          </div>
        </>
      ) : null}
    </div>
  );
}

function ProfileForm({ now }: { now: ProfileView }) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const { signedIn, signedOut } = useAccount();
  const id = useId();
  const [name, setName] = useState(now.name ?? "");
  const [pronouns, setPronouns] = useState(now.pronouns ?? "");
  const [shown, setShown] = useState(now.pronouns_for);
  const [picture, setPicture] = useState(now.picture);
  const [problem, setProblem] = useState<Problem & { name: string; pronouns: string }>();
  const [sending, setSending] = useState(false);
  const [saved, setSaved] = useState(false);

  const submit = async () => {
    if (sending) return;
    const given = { name: name.trim(), pronouns: pronouns.trim() };
    setProblem(undefined);
    setSaved(false);
    setSending(true);
    const answer = await changeProfile({
      name: given.name || null,
      pronouns: given.pronouns || null,
      pronouns_for: shown,
      picture,
    });
    setSending(false);
    if (answer.ok) {
      signedIn(answer.value);
      setSaved(true);
      announce(t("profile.saved"));
    } else if (answer.reason === "signed-out") signedOut();
    else setProblem({ ...problemOf(answer), ...given });
  };

  const wrong = problem && about[problem.reason];
  const problemId = `${id}-problem`;
  /** Either could be what can't be shown, and the server doesn't say which. */
  const isWrong = (part: "name" | "pronouns") =>
    wrong?.part === part || problem?.reason === "bad-profile";
  return (
    <>
      <p>{t("profile.lead")}</p>
      <form
        className="board__start"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          void submit();
        }}
      >
        <div className="board__field">
          <label htmlFor={`${id}-name`}>{t("profile.name")}</label>
          <p id={`${id}-name-help`} className="hf-small board__muted">
            {t("profile.nameHelp")}
          </p>
          <input
            id={`${id}-name`}
            value={name}
            autoComplete="nickname"
            maxLength={most}
            aria-invalid={isWrong("name")}
            aria-describedby={`${id}-name-help${isWrong("name") ? ` ${problemId}` : ""}`}
            onChange={(event) => setName(event.target.value)}
          />
        </div>
        <div className="board__field">
          <label htmlFor={`${id}-pronouns`}>{t("profile.pronouns")}</label>
          <p id={`${id}-pronouns-help`} className="hf-small board__muted">
            {t("profile.pronounsHelp")}
          </p>
          <input
            id={`${id}-pronouns`}
            value={pronouns}
            list={`${id}-usual`}
            autoComplete="off"
            maxLength={most}
            aria-invalid={isWrong("pronouns")}
            aria-describedby={`${id}-pronouns-help${isWrong("pronouns") ? ` ${problemId}` : ""}`}
            onChange={(event) => setPronouns(event.target.value)}
          />
          <UsualPronouns id={`${id}-usual`} />
        </div>
        <fieldset className="profile__choice" aria-describedby={`${id}-shown-help`}>
          <legend className="hf-subheading">{t("profile.shown.title")}</legend>
          <p id={`${id}-shown-help`} className="hf-small board__muted">
            {t("profile.shownHelp")}
          </p>
          {audiences.map((audience) => (
            <label key={audience} className="board__check">
              <input
                type="radio"
                name={`${id}-shown`}
                checked={shown === audience}
                onChange={() => setShown(audience)}
              />
              {t(`profile.shown.${audience}`)}
            </label>
          ))}
        </fieldset>
        <fieldset className="profile__choice" aria-describedby={`${id}-picture-help`}>
          <legend className="hf-subheading">{t("profile.picture.title")}</legend>
          <p id={`${id}-picture-help`} className="hf-small board__muted">
            {t("profile.picture.help")}
          </p>
          <div className="profile__pictures">
            {[null, ...pictureNames].map((which) => (
              <label key={which ?? "made"} className="profile__picture">
                <input
                  type="radio"
                  name={`${id}-picture`}
                  checked={picture === which}
                  onChange={() => setPicture(which)}
                />
                <Picture name={name.trim()} picture={which ?? undefined} size={56} />
                <span>{t(`profile.picture.${which ?? "made"}`)}</span>
              </label>
            ))}
          </div>
        </fieldset>
        <p className="hf-small board__muted">{t("profile.kept")}</p>
        <ProblemText id={problemId} problem={problem ?? null} />
        <div className="board__buttons">
          <Button type="submit" variant="primary" aria-disabled={sending}>
            {t("profile.save")}
          </Button>
          <Link to="/account" className="hf-button hf-button--secondary">
            {t("profile.back")}
          </Link>
        </div>
        {/* Announced as it's saved. This is for whoever sees the screen. */}
        {saved ? <p>{t("profile.saved")}</p> : null}
      </form>
      {/* A form of its own, so it can't be inside the other. */}
      {wrong?.reviewed ? (
        <NameReview
          key={`${wrong.part} ${problem?.[wrong.part] ?? ""}`}
          part={wrong.part}
          text={problem?.[wrong.part] ?? ""}
        />
      ) : null}
    </>
  );
}
