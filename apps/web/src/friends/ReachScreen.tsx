import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import type { Reach, SpaceRefused } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { chooseReach, fetchReach } from "./api";
import "../board/board.css";
import "../spaces/spaces.css";

/** Each choice, with what it can be from the most people to none. */
const choices: { [K in keyof Reach]: readonly Reach[K][] } = {
  messages: ["everyone", "members", "friends", "nobody"],
  requests: ["everyone", "members", "nobody"],
  status: ["members", "friends", "nobody"],
  friends: ["members", "friends", "nobody"],
};
const about = ["messages", "requests", "status", "friends"] as const;

/** What's at `/friends/reach`: who can reach someone, and who sees what they do (ADR 0136). */
export function ReachScreen() {
  const { t } = useTranslation();
  usePageTitle(t("friends.reach.title"));
  const [now, setNow] = useState<Reach>();
  const [problem, setProblem] = useState<SpaceRefused>();
  const look = useCallback(() => {
    void fetchReach().then((answer) => {
      setProblem(answer.ok ? undefined : answer.reason);
      if (answer.ok) setNow(answer.value);
    });
  }, []);
  useEffect(look, [look]);
  return (
    <div className="board">
      <p>
        <Link to="/friends">{t("friends.title")}</Link>
      </p>
      <h1 className="hf-title">{t("friends.reach.title")}</h1>
      <p>{t("friends.reach.lead")}</p>
      {problem ? <SpaceProblem reason={problem} onRetry={look} /> : null}
      {!now && !problem ? <p role="status">{t("friends.reach.loading")}</p> : null}
      {now ? <Form chosen={now} /> : null}
    </div>
  );
}

/** What they want, to change and save. */
function Form({ chosen }: { chosen: Reach }) {
  const { t } = useTranslation();
  const id = useId();
  const [wanted, setWanted] = useState(chosen);
  const [said, setSaid] = useState<"saved" | SpaceRefused>();
  const save = () => {
    setSaid(undefined);
    void chooseReach(wanted).then((answer) => setSaid(answer.ok ? "saved" : answer.reason));
  };
  return (
    <form
      className="board__start"
      onSubmit={(event) => {
        event.preventDefault();
        save();
      }}
    >
      {about.map((what) => (
        <div key={what} className="board__field">
          <label htmlFor={`${id}-${what}`}>{t(`friends.reach.${what}.label`)}</label>
          <select
            id={`${id}-${what}`}
            value={wanted[what]}
            aria-describedby={`${id}-${what}-help`}
            onChange={(event) => {
              setSaid(undefined);
              setWanted({ ...wanted, [what]: event.target.value });
            }}
          >
            {choices[what].map((who) => (
              <option key={who} value={who}>
                {what === "requests" && who === "members"
                  ? t("friends.reach.who.sharing")
                  : t(`friends.reach.who.${who}`)}
              </option>
            ))}
          </select>
          <p id={`${id}-${what}-help`} className="hf-small board__muted">
            {t(`friends.reach.${what}.help`)}
          </p>
        </div>
      ))}
      {said && said !== "saved" ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${said}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary">
          {t("friends.reach.save")}
        </Button>
      </div>
      <p role="status">{said === "saved" ? t("friends.reach.saved") : ""}</p>
    </form>
  );
}
