import { Link, useParams } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import type { Answer } from "../spaces/api";
import type { PersonView } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { About } from "./About";
import { fetchPerson, type Knows } from "./api";
import "../board/board.css";
import "../spaces/spaces.css";

/** What's at `/friends/$friend`: a friend's page. */
export function FriendRoute() {
  const friend = useParams({
    strict: false,
    select: (params: { friend?: string }) => params.friend ?? "",
  });
  return <PersonScreen key={friend} knows={{ friend }} />;
}

/** What's at `/friends/played/$mate`: the page of someone they played with lately. */
export function MateRoute() {
  const mate = useParams({
    strict: false,
    select: (params: { mate?: string }) => params.mate ?? "",
  });
  return <PersonScreen key={mate} knows={{ mate }} />;
}

/** What's at `/spaces/$space/members/$member`: a member's page. */
export function MemberRoute() {
  const { space, member } = useParams({
    strict: false,
    select: ({ space = "", member = "" }: { space?: string; member?: string }) => ({
      space,
      member,
    }),
  });
  return <PersonScreen key={member} knows={{ space, member }} />;
}

/** Someone's page, for whoever knows them from there (ADR 0151). */
function PersonScreen({ knows }: { knows: Knows }) {
  const { t } = useTranslation();
  const [found, setFound] = useState<Answer<PersonView>>();
  // It's only ever shown for one person, so what they're known by doesn't change.
  const [whom] = useState(knows);
  const load = useCallback(() => void fetchPerson(whom).then(setFound), [whom]);
  useEffect(load, [load]);
  const title = found?.ok ? found.value.name : t("person.title");
  usePageTitle(title);
  return (
    <div className="board">
      <h1 className="hf-title">{title}</h1>
      {found?.ok ? (
        <About person={found.value} level={2} />
      ) : !found ? (
        <p role="status">{t("person.loading")}</p>
      ) : found.reason === "not-found" ? (
        <p role="alert" className="board__problem">
          {t("person.gone")}
        </p>
      ) : (
        <SpaceProblem reason={found.reason} onRetry={load} />
      )}
      <div className="board__buttons">
        {"space" in knows ? (
          <Link
            to="/spaces/$space"
            params={{ space: knows.space }}
            className="hf-button hf-button--secondary"
          >
            {t("person.toSpace")}
          </Link>
        ) : (
          <Link to="/friends" className="hf-button hf-button--secondary">
            {t("friends.title")}
          </Link>
        )}
      </div>
    </div>
  );
}
