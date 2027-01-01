import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { askToBeFriends, fetchDoing } from "./api";
import { DoingNow } from "./DoingNow";
import { WriteTo } from "./WriteTo";
import type { Doing, SpaceRefused, SpaceView } from "./generated/protocol";

/** Asking one of a space's members to be friends (ADR 0134), or writing to them. */
export function AskFriend({ view }: { view: SpaceView }) {
  const { t } = useTranslation();
  const id = useId();
  const [whom, setWhom] = useState("");
  const [asked, setAsked] = useState<string>();
  const [problem, setProblem] = useState<SpaceRefused>();
  const others = view.members.filter((member) => member.id !== view.me && !member.kept_out);
  if (others.length === 0) return null;
  const person = others.find((member) => member.id === whom);
  const ask = async () => {
    setAsked(undefined);
    setProblem(undefined);
    if (!person) return;
    const answer = await askToBeFriends({ member: { space: view.id, member: person.id } });
    if (answer.ok) {
      setAsked(person.name);
      setWhom("");
    } else setProblem(answer.reason);
  };
  return (
    <section className="spaces__part" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-heading">
        {t("friends.member.title")}
      </h2>
      <form
        className="board__start"
        onSubmit={(event) => {
          event.preventDefault();
          void ask();
        }}
      >
        <div className="board__field">
          <label htmlFor={`${id}-whom`}>{t("friends.member.whom")}</label>
          <select
            id={`${id}-whom`}
            required
            value={person ? whom : ""}
            aria-describedby={`${id}-help`}
            onChange={(event) => setWhom(event.target.value)}
          >
            <option value="">{t("friends.member.choose")}</option>
            {others.map((member) => (
              <option key={member.id} value={member.id}>
                {member.name}
              </option>
            ))}
          </select>
          {person ? <Seen key={person.id} space={view.id} member={person.id} /> : null}
          <p id={`${id}-help`} className="hf-small board__muted">
            {t("friends.member.help")}
          </p>
        </div>
        {problem ? (
          <p role="alert" className="board__problem">
            {t(`spaces.problem.${problem}`)}
          </p>
        ) : null}
        <div className="board__buttons">
          <Button type="submit">{t("friends.member.ask")}</Button>
          {person ? (
            <>
              <Link
                to="/spaces/$space/members/$member"
                params={{ space: view.id, member: person.id }}
                className="hf-button hf-button--secondary"
                aria-label={t("friends.pageOne", { name: person.name })}
              >
                {t("friends.page")}
              </Link>
              <WriteTo
                key={person.id}
                to={{ member: { space: view.id, member: person.id } }}
                name={person.name}
              />
            </>
          ) : null}
        </div>
        <p role="status">{asked ? t("friends.asked.done", { name: asked }) : ""}</p>
      </form>
    </section>
  );
}

/** What the member someone chose lets them see. */
function Seen({ space, member }: { space: string; member: string }) {
  const [doing, setDoing] = useState<Doing>();
  useEffect(() => {
    let live = true;
    void fetchDoing(space, member).then((seen) => {
      if (live) setDoing(seen);
    });
    return () => {
      live = false;
    };
  }, [space, member]);
  return <p role="status">{doing ? <DoingNow {...doing} /> : null}</p>;
}
