import { Button } from "@hushfire/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { QrCode } from "../../role-sheet/QrCode";
import { Cover, useCover } from "../../shared/Cover";
import { LinkToShare } from "../../shared/LinkToShare";
import { save } from "../../shared/save";
import type { Playing } from "../useInPersonGame";
import { savedText } from "../useInPersonGame";
import { movingLink } from "./link";

interface MoveGameProps {
  game: Playing;
  /** Whether the last step has reached the server. */
  backedUp: boolean | undefined;
  giveUp: () => void;
}

/** Moving the game to another device, by a link while there's a connection or by a file without one (ADR 0168). */
export function MoveGame({ game, backedUp, giveUp }: MoveGameProps) {
  const { t } = useTranslation();
  const cover = useCover();
  const [saved, setSaved] = useState(false);
  const { phones } = game;
  const link = phones && movingLink(phones);
  return (
    <details className="board__more">
      <summary>{t("inPerson.moving.title")}</summary>
      {link ? (
        <>
          <p>{t("inPerson.moving.byLink")}</p>
          {backedUp === false ? (
            <p role="alert" className="board__problem">
              {t("inPerson.phones.notBackedUp")}
            </p>
          ) : null}
          <Cover what={t("inPerson.moving.code")} cover={cover}>
            <QrCode value={link} label={t("inPerson.moving.code")} />
          </Cover>
          <LinkToShare
            url={link}
            label={t("inPerson.moving.link")}
            help={t("inPerson.moving.linkHelp")}
          />
        </>
      ) : null}
      <p>{t(link ? "inPerson.moving.byFileToo" : "inPerson.moving.byFile")}</p>
      <p className="hf-small board__muted">{t("inPerson.moving.secrets")}</p>
      <div className="board__buttons">
        <Button
          onClick={() => {
            save(savedText({ ...game, phones: undefined }), "application/json", "game.json");
            setSaved(true);
          }}
        >
          {t("inPerson.moving.save")}
        </Button>
        {saved ? <Button onClick={giveUp}>{t("inPerson.moving.done")}</Button> : null}
      </div>
    </details>
  );
}
