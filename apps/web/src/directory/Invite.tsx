import { Button, useAnnounce } from "@hushfire/ui";
import { useCallback, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { LinkToShare } from "../shared/LinkToShare";
import type { Answer } from "../spaces/api";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { fetchInvitations, inviteTo, linkListing } from "./api";
import type { Invitations } from "./generated/protocol";
import { Field } from "./ListingFields";

interface InviteProps {
  listing: string;
  /** What to do once someone has been invited. */
  onChange: () => void;
}

/** Inviting people to a game, by name or by its link, for whoever runs it. */
export function Invite({ listing, onChange }: InviteProps) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const id = useId();
  const [found, setFound] = useState<Invitations>();
  const [member, setMember] = useState("");
  const [problem, setProblem] = useState<SpaceRefused>();
  const load = useCallback(
    () =>
      fetchInvitations(listing).then((answer) => {
        if (answer.ok) setFound(answer.value);
        else setProblem(answer.reason);
      }),
    [listing],
  );
  useEffect(() => void load(), [load]);

  const act = async (doing: Promise<Answer<null>>, done: string) => {
    const answer = await doing;
    setProblem(answer.ok ? undefined : answer.reason);
    if (answer.ok) announce(done);
    await load();
    return answer.ok;
  };
  const people = found?.people ?? [];
  const chosen = people.find((one) => one.id === member) ?? people[0];
  const send = async () => {
    if (!chosen) return;
    const told = t("directory.invite.done", { name: chosen.name });
    if (await act(inviteTo(listing, chosen.id), told)) onChange();
  };
  return (
    <section className="spaces__part" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-heading">
        {t("directory.invite.title")}
      </h2>
      <p>{t("directory.invite.lead")}</p>
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${problem}`)}
        </p>
      ) : null}
      {chosen ? (
        <form
          className="board__start"
          onSubmit={(event) => {
            event.preventDefault();
            void send();
          }}
        >
          <Field
            id={`${id}-who`}
            label={t("directory.invite.who")}
            help={t("directory.invite.whoHelp")}
          >
            <select
              id={`${id}-who`}
              value={chosen.id}
              aria-describedby={`${id}-who-help`}
              onChange={(event) => setMember(event.target.value)}
            >
              {people.map((one) => (
                <option key={one.id} value={one.id}>
                  {one.name}
                </option>
              ))}
            </select>
          </Field>
          <div className="board__buttons">
            <Button type="submit">{t("directory.invite.go")}</Button>
          </div>
        </form>
      ) : null}
      {found?.invite ? (
        <LinkToShare
          url={`${window.location.origin}/games/${listing}/invited/${found.invite}`}
          label={t("directory.invite.link")}
          help={t("directory.invite.linkHelp")}
        />
      ) : null}
      {found ? (
        <div className="board__buttons">
          <Button
            onClick={() => void act(linkListing(listing, true), t("directory.invite.linkMade"))}
          >
            {t(found.invite ? "directory.invite.relink" : "directory.invite.makeLink")}
          </Button>
          {found.invite ? (
            <Button
              onClick={() =>
                void act(linkListing(listing, false), t("directory.invite.linkStopped"))
              }
            >
              {t("directory.invite.unlink")}
            </Button>
          ) : null}
        </div>
      ) : null}
    </section>
  );
}
