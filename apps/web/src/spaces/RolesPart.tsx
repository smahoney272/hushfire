import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { deleteRole, editRole, makeRole, nameRole, type Answer } from "./api";
import type { CustomRoleView, SpaceRefused, SpaceRole, SpaceView } from "./generated/protocol";
import { isAboutName, MOST_IN_A_ROLE_NAME, NameField } from "./NameField";
import type { SpaceNews } from "./News";
import { Part } from "./Part";
import { RoleForm } from "./RoleForm";
import { spaceRoles } from "./roles";
import { Sure } from "./Sure";
import type { Change } from "./usePlace";
import { useRoleNames } from "./useRoleNames";

interface RolesPartProps {
  /** Where the server has the space. */
  at: string;
  view: SpaceView;
  news: SpaceNews | undefined;
  change: Change;
}

/** Where a space's owners make roles of its own, and choose what every role in it is called. */
export function RolesPart({ at, view, news, change }: RolesPartProps) {
  const { t } = useTranslation();
  const { custom } = view.roles;
  // Makes the form for another one start empty once one is made.
  const [made, setMade] = useState(0);
  if (!view.changes_roles) return null;
  const did = (said: string) =>
    change("roles", () => Promise.resolve({ ok: true, value: null }), said);
  return (
    <Part at="roles" news={news} title={t("spaces.roles.title")}>
      <p>{t("spaces.roles.lead")}</p>
      {custom.length > 0 ? (
        <ul className="spaces__list">
          {custom.map((role) => (
            <li key={role.id}>
              <span className="spaces__who">
                <strong>{role.name}</strong>
              </span>
              <span className="hf-small">
                {role.can.length > 0
                  ? role.can.map((one) => t(`spaces.can.${one}`)).join(". ")
                  : t("spaces.roles.nothing")}
              </span>
              <details className="spaces__manage">
                <summary>{t("spaces.roles.change", { name: role.name })}</summary>
                <RoleForm
                  key={`${role.name} ${role.can.join()}`}
                  now={role}
                  send={(wanted) => editRole(at, role.id, wanted)}
                  onDone={(name) => void did(t("spaces.roles.saved", { name }))}
                />
                <DeleteRole
                  role={role}
                  view={view}
                  onSure={() =>
                    void change(
                      "roles",
                      () => deleteRole(at, role.id),
                      t("spaces.roles.deleted", { name: role.name }),
                    ).then((gone) => {
                      // The button they pressed is gone.
                      if (gone) document.getElementById("space-roles")?.focus();
                    })
                  }
                />
              </details>
            </li>
          ))}
        </ul>
      ) : null}
      <details className="board__more">
        <summary>{t("spaces.roles.another")}</summary>
        <RoleForm
          key={made}
          send={(wanted) => makeRole(at, wanted)}
          onDone={(name) => {
            setMade(made + 1);
            void did(t("spaces.roles.made", { name }));
          }}
        />
      </details>
      <details className="board__more">
        <summary>{t("spaces.roles.names")}</summary>
        <p>{t("spaces.roles.namesLead")}</p>
        {spaceRoles.map((role) => (
          <BuiltIn
            key={role}
            role={role}
            view={view}
            send={(name) => nameRole(at, { role, name })}
            onDone={(name) => void did(t("spaces.roles.saved", { name }))}
          />
        ))}
      </details>
    </Part>
  );
}

function DeleteRole({
  role,
  view,
  onSure,
}: {
  role: CustomRoleView;
  view: SpaceView;
  onSure: () => void;
}) {
  const { t } = useTranslation();
  const count = view.members.filter(({ custom }) => custom.includes(role.id)).length;
  return (
    <Sure
      lead={t("spaces.roles.deleteLead", { count })}
      ask={t("spaces.roles.delete", { name: role.name })}
      sure={t("spaces.delete.sure", { name: role.name })}
      onSure={onSure}
    />
  );
}

interface BuiltInProps {
  role: SpaceRole;
  view: SpaceView;
  send: (name: string | null) => Promise<Answer<null>>;
  onDone: (name: string) => void;
}

/** What the space calls one of the roles every space has. */
function BuiltIn({ role, view, send, onDone }: BuiltInProps) {
  const { t } = useTranslation();
  const id = useId();
  const usual = t(`spaces.role.${role}`);
  const now = useRoleNames(view.roles)(role);
  const [name, setName] = useState(now);
  const [problem, setProblem] = useState<SpaceRefused>();
  const [sending, setSending] = useState(false);
  const save = async () => {
    if (sending) return;
    const called = name.trim();
    // Its usual name follows the app, in anyone's language.
    const own = called === "" || called === usual ? null : called;
    setProblem(undefined);
    setSending(true);
    const answer = await send(own);
    setSending(false);
    if (answer.ok) {
      setName(own ?? usual);
      onDone(own ?? usual);
    } else setProblem(answer.reason);
  };
  return (
    <form
      className="board__start"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <NameField
        label={t("spaces.roles.instead", { role: usual })}
        help={t("spaces.roles.insteadHelp", { role: usual })}
        value={name}
        most={MOST_IN_A_ROLE_NAME}
        problem={isAboutName(problem) ? `${id}-problem` : undefined}
        onChange={setName}
      />
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" aria-disabled={sending}>
          {t("spaces.roles.rename", { role: usual })}
        </Button>
      </div>
    </form>
  );
}
