import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { groupAt, joinGroup, makeGroup, type Answer } from "./api";
import type { GroupInSpace, Joining, SpaceRefused, SpaceView } from "./generated/protocol";
import { JoiningChoice } from "./JoiningChoice";
import { isAboutName, MOST_IN_A_SPACE_NAME, NameField } from "./NameField";
import type { SpaceNews } from "./News";
import { Part } from "./Part";
import { useList } from "../shared/formats";

interface GroupsPartProps {
  view: SpaceView;
  news: SpaceNews | undefined;
  /** Joins one, and goes to it. */
  onJoin: (group: string, asked: () => Promise<Answer<unknown>>) => void;
  /** Goes to one they made. */
  onMade: (group: string) => void;
}

/** The groups in a space that this member can see, and making one for whoever can. */
export function GroupsPart({ view, news, onJoin, onMade }: GroupsPartProps) {
  const { t } = useTranslation();
  // Whoever has a role in the space can look into every group.
  const reaches = view.members.some(({ id, roles }) => id === view.me && roles.length > 0);
  if (view.groups.length === 0 && !view.adds_groups) return null;
  return (
    <Part at="groups" news={news} title={t("spaces.groups.title")}>
      {view.groups.length === 0 ? (
        <p>{t("spaces.groups.none")}</p>
      ) : (
        <ul className="spaces__list">
          {view.groups.map((group) => (
            <Group
              key={group.id}
              group={group}
              opens={group.joined || reaches}
              onJoin={() => onJoin(group.id, () => joinGroup(groupAt(group.id)))}
            />
          ))}
        </ul>
      )}
      {view.adds_groups ? (
        <details className="spaces__manage">
          <summary>{t("spaces.groups.make")}</summary>
          <MakeGroup space={view.id} onMade={onMade} />
        </details>
      ) : null}
    </Part>
  );
}

interface GroupProps {
  group: GroupInSpace;
  /** Whether they can look into it. */
  opens: boolean;
  onJoin: () => void;
}

function Group({ group: { id, name, joining, members, joined }, opens, onJoin }: GroupProps) {
  const { t } = useTranslation();
  const list = useList();
  const about = [
    t("spaces.people", { count: members }),
    ...(joining === "by-link" ? [t("spaces.groups.byLink")] : []),
    ...(joined ? [t("spaces.groups.joined")] : []),
  ];
  return (
    <li>
      <span className="spaces__who">
        {opens ? (
          <Link to="/groups/$group" params={{ group: id }} className="spaces__link">
            {name}
          </Link>
        ) : (
          <strong>{name}</strong>
        )}
        <span className="hf-small"> {list(about, "beside")}</span>
      </span>
      {joined || joining === "by-link" ? null : (
        <Button onClick={onJoin}>{t("spaces.groups.join", { name })}</Button>
      )}
    </li>
  );
}

/** Makes a group in the space. */
function MakeGroup({ space, onMade }: { space: string; onMade: (group: string) => void }) {
  const { t } = useTranslation();
  const id = useId();
  const [name, setName] = useState("");
  const [joining, setJoining] = useState<Joining>("open");
  const [problem, setProblem] = useState<SpaceRefused>();
  const [sending, setSending] = useState(false);

  const submit = async () => {
    if (sending) return;
    if (!name.trim()) {
      setProblem("bad-name");
      return;
    }
    setProblem(undefined);
    setSending(true);
    const made = await makeGroup(space, { name: name.trim(), joining });
    setSending(false);
    if (!made.ok) setProblem(made.reason);
    else if (made.value.group) onMade(made.value.group);
  };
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
        label={t("spaces.groups.name")}
        help={t("spaces.groups.nameHelp", { count: MOST_IN_A_SPACE_NAME })}
        value={name}
        most={MOST_IN_A_SPACE_NAME}
        problem={isAboutName(problem) ? `${id}-problem` : undefined}
        onChange={setName}
      />
      <JoiningChoice chosen={joining} onChoose={setJoining} />
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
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
