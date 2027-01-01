import { Button } from "@hushfire/ui";
import { useTranslation } from "react-i18next";
import { LinkToShare } from "../shared/LinkToShare";
import { setInvite } from "./api";
import type { SpaceNews } from "./News";
import { Part } from "./Part";
import type { Change } from "./usePlace";

interface InvitePartProps {
  /** Where the server has the place. */
  at: string;
  /** The secret in its link, if there is one. */
  invite: string | null;
  /** Who the link lets in. */
  help: string;
  news: SpaceNews | undefined;
  change: Change;
}

/** The link that lets people in, for whoever can change it. */
export function InvitePart({ at, invite, help, news, change }: InvitePartProps) {
  const { t } = useTranslation();
  return (
    <Part at="invite" news={news} title={t("spaces.invite.title")}>
      {invite ? (
        <LinkToShare
          url={`${window.location.origin}/join/${invite}`}
          label={t("room.invite.link")}
          help={help}
        />
      ) : (
        <p>{t("spaces.invite.none")}</p>
      )}
      <div className="board__buttons">
        <Button
          onClick={() => void change("invite", () => setInvite(at, true), t("spaces.invite.made"))}
        >
          {t(invite ? "spaces.invite.replace" : "spaces.invite.make")}
        </Button>
        {invite ? (
          <Button
            onClick={() =>
              void change("invite", () => setInvite(at, false), t("spaces.invite.stopped"))
            }
          >
            {t("spaces.invite.stop")}
          </Button>
        ) : null}
      </div>
    </Part>
  );
}
