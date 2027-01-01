import { Button, Picture } from "@hushfire/ui";
import { useRef, type RefObject } from "react";
import { useTranslation } from "react-i18next";
import { ReportPhoto } from "../report/ReportPhoto";
import { photoOf } from "../shared/photoOf";
import { giveCustomRole, giveRole, removeMember, type Answer } from "./api";
import { BanForm } from "./BanForm";
import type { GroupView, MemberView, SpaceView } from "./generated/protocol";
import { MemberNotes } from "./MemberNotes";
import { News, type SpaceNews } from "./News";
import { spaceRoles } from "./roles";
import type { Change } from "./usePlace";
import { useRoleNames } from "./useRoleNames";
import { WriteAsTeam } from "./WriteAsTeam";
import { useList } from "../shared/formats";

interface MembersProps {
  /** Its heading, for whoever needs to move there. */
  heading?: RefObject<HTMLHeadingElement | null>;
  /** Where the server has the place. */
  at: string;
  view: SpaceView | GroupView;
  news: SpaceNews | undefined;
  /** What to know before taking someone out. */
  removeHelp: string;
  change: Change;
}

/** Everyone in a space or a group, with their roles, and changing those for whoever can. */
export function Members({ heading: given, news, ...rest }: MembersProps) {
  const { t } = useTranslation();
  const own = useRef<HTMLHeadingElement>(null);
  const heading = given ?? own;
  return (
    <section className="spaces__part" aria-labelledby="space-members">
      <h2 id="space-members" ref={heading} tabIndex={-1} className="hf-heading">
        {t("spaces.members.title", { count: rest.view.members.length })}
      </h2>
      <News at="members" news={news} />
      <ul className="spaces__list">
        {rest.view.members.map((member) => (
          <Member
            key={member.id}
            {...rest}
            member={member}
            onRemoved={() => heading.current?.focus()}
          />
        ))}
      </ul>
    </section>
  );
}

interface MemberProps extends Omit<MembersProps, "news" | "heading"> {
  member: MemberView;
  onRemoved: () => void;
}

function Member({ at, view, removeHelp, member, change, onRemoved }: MemberProps) {
  const { t } = useTranslation();
  const { id, name } = member;
  const mine = id === view.me;
  // Anyone can give up a role of their own, and nobody says of themself that they're trusted.
  const changes = spaceRoles.filter((role) =>
    mine && (role === "trusted-narrator" || !view.gives.includes(role))
      ? member.roles.includes(role)
      : view.gives.includes(role),
  );
  const called = useRoleNames(view.roles);
  const theirs = view.roles.custom.filter((role) => member.custom.includes(role.id));
  const others = view.roles.custom.filter(
    (role) => view.gives_custom.includes(role.id) || (mine && theirs.includes(role)),
  );
  const removable =
    !mine &&
    view.manages_members &&
    member.roles.every((role) => view.gives.includes(role)) &&
    theirs.every((role) => view.gives_custom.includes(role.id));
  // Whoever deals with reports isn't judged by the others who do.
  const moderates = !(
    member.roles.every((role) => role === "narrator" || role === "trusted-narrator") &&
    !theirs.some((role) => role.can.includes("moderate"))
  );
  const bannable = !mine && view.bans !== null && !moderates;
  const notes = !mine && "writes_as_team" in view && view.writes_as_team;
  const writes = !mine && !moderates && "writes_as_team" in view && view.writes_as_team;
  const list = useList();
  const has = [
    ...member.roles.map(called),
    ...theirs.map((role) => role.name),
    ...(mine ? [t("spaces.members.you")] : []),
  ];
  const give = (role: string, held: boolean, asked: () => Promise<Answer<null>>) =>
    void change(
      "members",
      asked,
      t(held ? "spaces.members.took" : "spaces.members.gave", { name, role }),
    );
  return (
    <li>
      <span className="spaces__who">
        <Picture
          name={name}
          picture={member.picture ?? undefined}
          photo={photoOf(member.photo)}
          size={40}
        />
        <span>
          <strong>{name}</strong>
          {member.pronouns ? <span className="hf-small"> ({member.pronouns})</span> : null}
          {has.length > 0 ? <span className="hf-small"> {list(has, "beside")}</span> : null}
          {member.kept_out ? (
            <span className="hf-small"> {t("spaces.members.keptOut")}</span>
          ) : null}
        </span>
      </span>
      {changes.length + others.length > 0 || removable ? (
        <details className="spaces__manage">
          <summary>{t("spaces.members.change", { name })}</summary>
          {changes.length + others.length > 0 ? (
            <fieldset className="spaces__choice">
              <legend>{t("spaces.members.roles", { name })}</legend>
              {changes.map((role) => {
                const held = member.roles.includes(role);
                return (
                  <label key={role} className="board__check">
                    <input
                      type="checkbox"
                      checked={held}
                      onChange={() =>
                        give(called(role), held, () =>
                          giveRole(at, { member: id, role, has: !held }),
                        )
                      }
                    />
                    {t(`spaces.does.${role}`, { role: called(role) })}
                  </label>
                );
              })}
              {others.map((role) => {
                const held = theirs.includes(role);
                const does = role.can.map((one) => t(`spaces.can.${one}`)).join(". ");
                return (
                  <label key={role.id} className="board__check">
                    <input
                      type="checkbox"
                      checked={held}
                      onChange={() =>
                        give(role.name, held, () =>
                          giveCustomRole(at, { member: id, role: role.id, has: !held }),
                        )
                      }
                    />
                    {t("spaces.does.custom", {
                      role: role.name,
                      does: does || t("spaces.roles.nothing"),
                    })}
                  </label>
                );
              })}
            </fieldset>
          ) : null}
          {removable ? (
            <>
              <p className="hf-small board__muted">{removeHelp}</p>
              <div className="board__buttons">
                <Button
                  onClick={() => {
                    const said = t("spaces.members.removed", { name });
                    void change("members", () => removeMember(at, id), said).then((gone) => {
                      // The button they pressed is gone.
                      if (gone) onRemoved();
                    });
                  }}
                >
                  {t("spaces.members.remove", { name })}
                </Button>
              </div>
            </>
          ) : null}
        </details>
      ) : null}
      {member.photo && !mine ? <ReportPhoto photo={member.photo} name={name} /> : null}
      {writes ? <WriteAsTeam at={at} member={id} name={name} /> : null}
      {notes ? <MemberNotes at={at} member={id} name={name} /> : null}
      {bannable ? (
        <BanForm
          at={at}
          member={id}
          name={name}
          onBanned={async () => {
            const done = () => Promise.resolve({ ok: true as const, value: null });
            await change("members", done, t("spaces.bans.done", { name }));
            onRemoved();
          }}
        />
      ) : null}
    </li>
  );
}
