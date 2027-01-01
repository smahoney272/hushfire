import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { NameReview } from "../report/NameReview";
import type { Answer } from "./api";
import type { Can, CustomRoleView, DefiningRole, SpaceRefused } from "./generated/protocol";
import { isAboutName, MOST_IN_A_ROLE_NAME, NameField, reviewed } from "./NameField";

const everything: readonly Can[] = [
  "run-games",
  "run-beside",
  "moderate",
  "manage-members",
  "change-settings",
  "add-groups",
  "add-packs",
  "read-log",
];

interface RoleFormProps {
  /** The role as it is, unless this makes one. */
  now?: CustomRoleView;
  send: (role: DefiningRole) => Promise<Answer<null>>;
  onDone: (name: string) => void;
}

/** What a space's own role is called, and what it lets people do. */
export function RoleForm({ now, send, onDone }: RoleFormProps) {
  const { t } = useTranslation();
  const id = useId();
  const [name, setName] = useState(now?.name ?? "");
  const [can, setCan] = useState<readonly Can[]>(now?.can ?? []);
  const [problem, setProblem] = useState<{ why: SpaceRefused; name: string }>();
  const [sending, setSending] = useState(false);
  const adults = can.some((one) => one !== "run-games" && one !== "run-beside");

  const submit = async () => {
    if (sending) return;
    const called = name.trim();
    if (!called) {
      setProblem({ why: "bad-name", name: called });
      return;
    }
    setProblem(undefined);
    setSending(true);
    const answer = await send({ name: called, can: everything.filter((one) => can.includes(one)) });
    setSending(false);
    if (answer.ok) onDone(called);
    else setProblem({ why: answer.reason, name: called });
  };
  return (
    <>
      <form
        className="board__start"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          void submit();
        }}
      >
        <NameField
          label={t("spaces.roles.name")}
          help={t("spaces.roles.nameHelp", { count: MOST_IN_A_ROLE_NAME })}
          value={name}
          most={MOST_IN_A_ROLE_NAME}
          problem={isAboutName(problem?.why) ? `${id}-problem` : undefined}
          onChange={setName}
        />
        <fieldset className="spaces__choice" aria-describedby={`${id}-age`}>
          <legend>{t("spaces.roles.can")}</legend>
          {everything.map((one) => (
            <label key={one} className="board__check">
              <input
                type="checkbox"
                checked={can.includes(one)}
                onChange={() =>
                  setCan(can.includes(one) ? can.filter((other) => other !== one) : [...can, one])
                }
              />
              {t(`spaces.can.${one}`)}
            </label>
          ))}
        </fieldset>
        <p id={`${id}-age`} role="status" className="hf-small board__muted">
          {t(
            adults
              ? "spaces.roles.adults"
              : can.length > 0
                ? "spaces.roles.anyone"
                : "spaces.roles.label",
          )}
        </p>
        {problem ? (
          <p id={`${id}-problem`} role="alert" className="board__problem">
            {t(`spaces.problem.${problem.why}`)}
          </p>
        ) : null}
        <div className="board__buttons">
          <Button type="submit" aria-disabled={sending}>
            {t(now ? "spaces.roles.save" : "spaces.roles.make")}
          </Button>
        </div>
      </form>
      {/* A form of its own, so it can't be inside the other. */}
      {problem && reviewed.includes(problem.why) ? (
        <NameReview key={problem.name} part="name" text={problem.name} />
      ) : null}
    </>
  );
}
