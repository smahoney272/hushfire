import { Button } from "@hushfire/ui";
import { Link, useNavigate } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { useInstanceNow } from "../instance/useInstanceNow";
import type { Audience } from "../safety/generated/protocol";
import { usePageTitle } from "../shared/usePageTitle";
import { fetchSpaces, makeSpace, type Answer } from "./api";
import type { MySpaces, SpaceRefused } from "./generated/protocol";
import { isAboutName, MOST_IN_A_NAME, MOST_IN_A_SPACE_NAME, NameField } from "./NameField";
import { SpaceProblem } from "./SpaceProblem";
import "../board/board.css";
import "./spaces.css";

/** The spaces someone is in, and making another. */
export function SpacesScreen() {
  const { t } = useTranslation();
  usePageTitle(t("spaces.title"));
  const [mine, setMine] = useState<Answer<MySpaces>>();
  const load = useCallback(() => {
    void fetchSpaces().then(setMine);
  }, []);
  useEffect(load, [load]);

  return (
    <div className="board">
      <h1 className="hf-title">{t("spaces.title")}</h1>
      <p>{t("spaces.lead")}</p>
      {!mine ? <p role="status">{t("spaces.loading")}</p> : null}
      {mine && !mine.ok ? <SpaceProblem reason={mine.reason} onRetry={load} /> : null}
      {mine?.ok ? (
        <>
          <section className="spaces__part" aria-labelledby="spaces-mine">
            <h2 id="spaces-mine" className="hf-heading">
              {t("spaces.mine")}
            </h2>
            {mine.value.spaces.length === 0 ? (
              <p>{t("spaces.none")}</p>
            ) : (
              <ul className="spaces__list">
                {mine.value.spaces.map(({ id, name, members }) => (
                  <li key={id}>
                    <Link to="/spaces/$space" params={{ space: id }} className="spaces__link">
                      {name}
                    </Link>
                    <span className="hf-small board__muted">
                      {t("spaces.people", { count: members })}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </section>
          <section className="spaces__part" aria-labelledby="spaces-make">
            <h2 id="spaces-make" className="hf-heading">
              {t("spaces.make.title")}
            </h2>
            {mine.value.cant_make ? (
              <p>{t(`spaces.cantMake.${reasonNot(mine.value.cant_make)}`)}</p>
            ) : (
              <MakeForm />
            )}
          </section>
        </>
      ) : null}
    </div>
  );
}

const reasonsNot = ["under-18", "too-many-spaces", "operators-only"] as const;

/** Why they can't make one, of the reasons there's something to say about. */
const reasonNot = (given: SpaceRefused) => reasonsNot.find((r) => r === given) ?? "other";

/** Makes a space, and goes to it. */
function MakeForm() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const id = useId();
  const { safety } = useInstanceNow();
  const [name, setName] = useState("");
  const { state } = useAccount();
  const profile = state.status === "signed-in" ? state.account.profile : undefined;
  const [called, setCalled] = useState(profile?.name ?? "");
  const [chosen, setChosen] = useState<Audience>();
  const [problem, setProblem] = useState<{ why: SpaceRefused; mine: boolean }>();
  const [sending, setSending] = useState(false);
  const offered = safety.audiences;
  const audience = chosen && offered.includes(chosen) ? chosen : (offered[0] ?? "mixed");

  const submit = async () => {
    if (sending) return;
    if (!name.trim() || !called.trim()) {
      setProblem({ why: "bad-name", mine: name.trim() !== "" });
      return;
    }
    setProblem(undefined);
    setSending(true);
    const made = await makeSpace({ name: name.trim(), called: called.trim(), audience });
    setSending(false);
    if (made.ok) void navigate({ to: "/spaces/$space", params: { space: made.value.space } });
    else setProblem({ why: made.reason, mine: false });
  };
  // The server doesn't say which of the two names it means, so both point to what it said.
  const wrong = (mine: boolean) =>
    isAboutName(problem?.why) && (problem?.why !== "bad-name" || problem.mine === mine)
      ? `${id}-problem`
      : undefined;
  return (
    <form
      className="board__start"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <NameField
        label={t("spaces.make.name")}
        help={t("spaces.make.nameHelp", { count: MOST_IN_A_SPACE_NAME })}
        value={name}
        most={MOST_IN_A_SPACE_NAME}
        problem={wrong(false)}
        onChange={setName}
      />
      <NameField
        label={t("spaces.called.label")}
        help={t("spaces.called.help")}
        value={called}
        most={MOST_IN_A_NAME}
        autoComplete="nickname"
        problem={wrong(true)}
        onChange={setCalled}
      />
      <fieldset className="spaces__choice">
        <legend className="hf-subheading">{t("spaces.make.audience")}</legend>
        <p id={`${id}-audience`} className="hf-small board__muted">
          {t("spaces.make.audienceHelp")}
        </p>
        {offered.map((one) => (
          <label key={one} className="board__check">
            <input
              type="radio"
              name={`${id}-audience`}
              checked={audience === one}
              aria-describedby={`${id}-audience`}
              onChange={() => setChosen(one)}
            />
            {t(`room.audience.${one}`, { least: safety.minimum_age })}
          </label>
        ))}
      </fieldset>
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`spaces.problem.${problem.why}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary" aria-disabled={sending}>
          {t("spaces.make.go")}
        </Button>
      </div>
    </form>
  );
}
