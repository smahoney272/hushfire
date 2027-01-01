import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { LinkToShare } from "../../shared/LinkToShare";
import { overlayAddress, overlayParts, type OverlayPart } from "./parts";

/** The address of an overlay for a stream, for someone who watches a room, and what's on it. */
export function OverlayLink({ link, secret }: { link: string; secret: string }) {
  const { t } = useTranslation();
  const id = useId();
  const [parts, setParts] = useState<readonly OverlayPart[]>(overlayParts);
  const toggle = (part: OverlayPart, on: boolean) =>
    setParts(overlayParts.filter((one) => (one === part ? on : parts.includes(one))));
  return (
    <details className="board__more">
      <summary>{t("overlay.make")}</summary>
      <p>{t("overlay.help")}</p>
      <fieldset className="room__run-by" aria-describedby={`${id}-none`}>
        <legend className="hf-label">{t("overlay.shows")}</legend>
        {overlayParts.map((part) => (
          <label key={part} className="board__check">
            <input
              type="checkbox"
              checked={parts.includes(part)}
              onChange={(event) => toggle(part, event.target.checked)}
            />
            {t(`overlay.parts.${part}`)}
          </label>
        ))}
      </fieldset>
      <p id={`${id}-none`} role="status">
        {parts.length === 0 ? t("overlay.none") : ""}
      </p>
      {parts.length > 0 ? (
        <LinkToShare
          url={overlayAddress(link, secret, parts)}
          label={t("overlay.link")}
          help={t("overlay.linkHelp")}
        />
      ) : null}
    </details>
  );
}
