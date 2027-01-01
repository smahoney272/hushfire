import { useTranslation } from "react-i18next";
import type { SpaceRefused } from "./generated/protocol";

/** The parts of a space's page or a group's, each with changes of its own. */
export type Part =
  | "invite"
  | "games"
  | "reports"
  | "bans"
  | "join"
  | "groups"
  | "members"
  | "roles"
  | "me"
  | "joining"
  | "listing"
  | "discord"
  | "discord-roles"
  | "recaps"
  | "keeping"
  | "leagues"
  | `league-${string}`
  | "name"
  | "leave"
  | "delete";

/** What became of the last change, and which part of the page it was made in. */
export type SpaceNews = { at: Part; done: string } | { at: Part; problem: SpaceRefused };

/** Says it beside what was changed, where they're looking. */
export function News({ at, news }: { at: Part; news: SpaceNews | undefined }) {
  const { t } = useTranslation();
  const here = news?.at === at ? news : undefined;
  return (
    <>
      <p role="status" className="spaces__done">
        {here && "done" in here ? here.done : ""}
      </p>
      {here && "problem" in here ? (
        <p role="alert" className="board__problem">
          {t(`spaces.problem.${here.problem}`)}
        </p>
      ) : null}
    </>
  );
}
