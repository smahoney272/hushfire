import { Button } from "@hushfire/ui";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import { textOf } from "../game/library";
import { titleIn } from "../game/wording";
import type { NewerPack, PackChange, RoomRequest } from "./generated/protocol";

interface NewVersionProps {
  newer: NewerPack;
  /** The version the room has, which names what changed. */
  pack: string | undefined;
  ask: (request: RoomRequest) => void;
}

/** Tells whoever runs the games what a new version of the pack plays differently, for them to choose. */
export function NewVersion({ newer, pack, ask }: NewVersionProps) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const { from, to, changes } = newer;
  const words = pack === undefined ? undefined : textOf(pack);
  const say = ({ what, named }: PackChange) => {
    if (what === "rules" || named === undefined) return t("room.lobby.newer.rules");
    const name = (words && titleIn(words, named, i18n.language)) ?? named;
    return t(`room.lobby.newer.${what}`, { name });
  };
  return (
    <section className="board__now" aria-labelledby={id}>
      <h2 id={id} className="hf-heading">
        {t("room.lobby.newer.title")}
      </h2>
      <p>{t("room.lobby.newer.lead", { from, to })}</p>
      <ul>
        {changes.map((change) => (
          <li key={`${change.what} ${change.named ?? ""}`}>{say(change)}</li>
        ))}
      </ul>
      <p>{t("room.lobby.newer.either")}</p>
      <div className="board__buttons">
        <Button onClick={() => ask({ "play-version": { pack: newer.pack } })}>
          {t("room.lobby.newer.play", { to })}
        </Button>
      </div>
    </section>
  );
}
