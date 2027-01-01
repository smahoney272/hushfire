import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchOwnerless, giveOwner, type Answer } from "../console/api";
import type { ConsoleRefused, OwnerlessSpace } from "../console/generated/protocol";
import { Problem } from "../console/Problem";
import { usePageTitle } from "../shared/usePageTitle";
import { deletePlace, spaceAt } from "./api";
import { Sure } from "./Sure";
import "../board/board.css";
import "./spaces.css";

/** Where an operator gives an owner to a space that has lost its own. */
export function OwnerlessScreen() {
  const { t } = useTranslation();
  usePageTitle(t("spaces.ownerless.title"));
  const [spaces, setSpaces] = useState<OwnerlessSpace[]>();
  const [unseen, setUnseen] = useState<ConsoleRefused>();
  const [problem, setProblem] = useState<string>();
  const [done, setDone] = useState("");
  const busy = useRef(false);
  const heading = useRef<HTMLHeadingElement>(null);

  const take = useCallback((answer: Answer<OwnerlessSpace[]>) => {
    if (answer.ok) setSpaces(answer.value);
    setUnseen(answer.ok ? undefined : answer.refusal.reason);
  }, []);
  useEffect(() => {
    let live = true;
    void fetchOwnerless().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [take]);

  /** Makes a change that takes a space off the list. `asked` returns why it was refused, if it was. */
  const settle = async (asked: () => Promise<string | undefined>, said: string) => {
    if (busy.current) return;
    busy.current = true;
    setProblem(undefined);
    setDone("");
    const refused = await asked();
    if (refused === undefined) setDone(said);
    else setProblem(refused);
    take(await fetchOwnerless());
    busy.current = false;
    // What they pressed is gone.
    if (refused === undefined) heading.current?.focus();
  };
  return (
    <div className="board">
      <h1 ref={heading} tabIndex={-1} className="hf-title">
        {t("spaces.ownerless.title")}
      </h1>
      {unseen ? <Problem reason={unseen} onRetry={() => void fetchOwnerless().then(take)} /> : null}
      {!spaces && !unseen ? <p role="status">{t("console.loading")}</p> : null}
      {spaces && !unseen ? (
        <>
          <p>{t("spaces.ownerless.lead")}</p>
          <p role="status">{done}</p>
          {problem ? (
            <p role="alert" className="board__problem">
              {problem}
            </p>
          ) : null}
          {spaces.length === 0 ? <p>{t("spaces.ownerless.none")}</p> : null}
          {spaces.map((space) => (
            <Ownerless
              key={space.id}
              space={space}
              onGive={(member, name) =>
                void settle(
                  async () => {
                    const answer = await giveOwner(space.id, { member });
                    if (answer.ok) return undefined;
                    return t(`console.problem.${answer.refusal.reason}`);
                  },
                  t("spaces.ownerless.given", { name, space: space.name }),
                )
              }
              onDelete={() =>
                void settle(
                  async () => {
                    const answer = await deletePlace(spaceAt(space.id));
                    return answer.ok ? undefined : t(`spaces.problem.${answer.reason}`);
                  },
                  t("spaces.ownerless.deleted", { space: space.name }),
                )
              }
            />
          ))}
        </>
      ) : null}
      <div className="board__buttons">
        <Link to="/console" className="hf-button hf-button--secondary">
          {t("console.back")}
        </Link>
      </div>
    </div>
  );
}

interface OwnerlessProps {
  space: OwnerlessSpace;
  onGive: (member: string, name: string) => void;
  onDelete: () => void;
}

function Ownerless({ space, onGive, onDelete }: OwnerlessProps) {
  const { t } = useTranslation();
  const id = useId();
  const { name, members, owner_banned, owner_not_vetted, candidates } = space;
  const [chosen, setChosen] = useState(candidates[0]?.member);
  // Whoever was chosen may have gone since.
  const next = candidates.find(({ member }) => member === chosen) ?? candidates[0];
  return (
    <section className="spaces__part" aria-labelledby={id}>
      <h2 id={id} className="hf-heading">
        {name}
      </h2>
      <p>
        {t("spaces.ownerless.people", { count: members })}{" "}
        {t(
          owner_banned
            ? "spaces.ownerless.banned"
            : owner_not_vetted
              ? "spaces.ownerless.notVetted"
              : "spaces.ownerless.gone",
        )}
      </p>
      {next ? (
        <>
          <div className="board__field">
            <label htmlFor={`${id}-who`}>{t("spaces.ownerless.who")}</label>
            <p id={`${id}-help`} className="hf-small board__muted">
              {t("spaces.ownerless.help")}
            </p>
            <select
              id={`${id}-who`}
              value={next.member}
              aria-describedby={`${id}-help`}
              onChange={(event) => setChosen(event.target.value)}
            >
              {candidates.map((one) => (
                <option key={one.member} value={one.member}>
                  {one.role
                    ? t("console.log.withRole", {
                        who: one.name,
                        role: t(`spaces.role.${one.role}`),
                      })
                    : one.name}
                </option>
              ))}
            </select>
          </div>
          <div className="board__buttons">
            <Button
              variant="primary"
              aria-label={t("spaces.ownerless.giveLabel", { name })}
              onClick={() => onGive(next.member, next.name)}
            >
              {t("spaces.ownerless.give")}
            </Button>
          </div>
        </>
      ) : (
        <Sure
          lead={t("spaces.ownerless.nobody")}
          ask={t("spaces.ownerless.delete", { name })}
          sure={t("spaces.delete.sure", { name })}
          onSure={onDelete}
        />
      )}
    </section>
  );
}
