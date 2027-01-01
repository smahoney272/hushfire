import { Button, useAnnounce } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import { askToBeFriends, type Answer } from "../spaces/api";
import type { FriendsView, Known, SpaceRefused } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { DoingNow } from "../spaces/DoingNow";
import { WriteTo } from "../spaces/WriteTo";
import { answerFriend, fetchFriends } from "./api";
import "../board/board.css";
import "../spaces/spaces.css";

type Change = (doing: () => Promise<Answer<null>>, said: string) => Promise<void>;

/** What's at `/friends`: someone's friends, and those who could be (ADR 0134). */
export function FriendsScreen() {
  const { t } = useTranslation();
  usePageTitle(t("friends.title"));
  const announce = useAnnounce();
  const [view, setView] = useState<FriendsView>();
  const [problem, setProblem] = useState<SpaceRefused>();
  const heading = useRef<HTMLHeadingElement>(null);
  const busy = useRef(false);
  const look = useCallback(
    () =>
      fetchFriends().then((answer) => {
        setProblem(answer.ok ? undefined : answer.reason);
        if (answer.ok) setView(answer.value);
      }),
    [],
  );
  useEffect(() => void look(), [look]);
  /** Does one thing, then shows how they all stand. */
  const change: Change = async (doing, said) => {
    if (busy.current) return;
    busy.current = true;
    const answer = await doing();
    if (answer.ok) {
      await look();
      announce(said);
      // The button they pressed is gone.
      heading.current?.focus();
    } else setProblem(answer.reason);
    busy.current = false;
  };
  return (
    <div className="board">
      <h1 ref={heading} tabIndex={-1} className="hf-title">
        {t("friends.title")}
      </h1>
      <p>{t("friends.lead")}</p>
      {problem ? <SpaceProblem reason={problem} onRetry={() => void look()} /> : null}
      {!view && !problem ? <p role="status">{t("friends.loading")}</p> : null}
      {view ? <Lists view={view} change={change} /> : null}
      <div className="board__buttons">
        <Link to="/messages" className="hf-button hf-button--secondary">
          {t("messages.title")}
        </Link>
        <Link to="/friends/reach" className="hf-button hf-button--secondary">
          {t("friends.reach.title")}
        </Link>
      </div>
    </div>
  );
}

function Lists({ view, change }: { view: FriendsView; change: Change }) {
  const { t } = useTranslation();
  const end = (list: "friends" | "asking" | "asked", { id, name }: Known) => (
    <Button
      aria-label={t(`friends.${list}.endOne`, { name })}
      onClick={() =>
        void change(() => answerFriend(id, "remove"), t(`friends.${list}.ended`, { name }))
      }
    >
      {t(`friends.${list}.end`)}
    </Button>
  );
  return (
    <>
      <List
        title={t("friends.asking.title")}
        people={view.asking}
        buttons={(person) => (
          <>
            <Button
              variant="primary"
              aria-label={t("friends.asking.yesOne", { name: person.name })}
              onClick={() =>
                void change(
                  () => answerFriend(person.id, "accept"),
                  t("friends.asking.accepted", { name: person.name }),
                )
              }
            >
              {t("friends.asking.yes")}
            </Button>
            {end("asking", person)}
          </>
        )}
      />
      <List
        title={t("friends.friends.title")}
        people={view.friends}
        none={t("friends.friends.none")}
        about={(friend) => <DoingNow {...friend} />}
        buttons={(person) => (
          <>
            <Link
              to="/friends/$friend"
              params={{ friend: person.id }}
              className="hf-button hf-button--secondary"
              aria-label={t("friends.pageOne", { name: person.name })}
            >
              {t("friends.page")}
            </Link>
            {view.writes_to_friends ? (
              <WriteTo to={{ friend: person.id }} name={person.name} />
            ) : null}
            {end("friends", person)}
          </>
        )}
      />
      <List
        title={t("friends.asked.title")}
        people={view.asked}
        buttons={(person) => end("asked", person)}
      />
      <List
        title={t("friends.played.title")}
        lead={t("friends.played.lead")}
        people={view.played}
        none={t("friends.played.none")}
        buttons={({ id, name }) => (
          <>
            <Link
              to="/friends/played/$mate"
              params={{ mate: id }}
              className="hf-button hf-button--secondary"
              aria-label={t("friends.pageOne", { name })}
            >
              {t("friends.page")}
            </Link>
            {view.writes_to_played ? <WriteTo to={{ played: id }} name={name} /> : null}
            <Button
              aria-label={t("friends.played.askOne", { name })}
              onClick={() =>
                void change(() => askToBeFriends({ played: id }), t("friends.asked.done", { name }))
              }
            >
              {t("friends.played.ask")}
            </Button>
          </>
        )}
      />
    </>
  );
}

interface ListProps<Person extends Known> {
  title: string;
  lead?: string;
  people: Person[];
  /** What to say when it's empty. Without it, there's no list then. */
  none?: string;
  /** What else there is to say of someone. */
  about?: (person: Person) => ReactNode;
  buttons: (person: Person) => ReactNode;
}

function List<Person extends Known>(props: ListProps<Person>) {
  const { title, lead, people, none, about, buttons } = props;
  const id = useId();
  if (people.length === 0 && none === undefined) return null;
  return (
    <section className="spaces__part" aria-labelledby={id}>
      <h2 id={id} className="hf-heading">
        {title}
      </h2>
      {lead ? <p className="hf-small board__muted">{lead}</p> : null}
      {people.length === 0 ? <p>{none}</p> : null}
      {people.length > 0 ? (
        <ul className="spaces__list">
          {people.map((person) => (
            <li key={person.id}>
              <div className="spaces__who friends__who">
                <strong>{person.name}</strong>
                {about?.(person)}
              </div>
              <div className="board__buttons">{buttons(person)}</div>
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}
