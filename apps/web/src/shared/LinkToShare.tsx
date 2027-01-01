import { Button, useAnnounce } from "@hushfire/ui";
import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Cover, useCover } from "./Cover";

/** A link to copy or share, with what it does. */
export function LinkToShare({ url, label, help }: { url: string; label: string; help: string }) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const id = useId();
  const field = useRef<HTMLInputElement>(null);
  const [copied, setCopied] = useState<string>();
  const [failed, setFailed] = useState(false);
  const cover = useCover(url);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(url);
      setCopied(url);
      setFailed(false);
      announce(t("room.invite.copied"));
    } catch {
      // Not allowed here, so select it for them to copy, unless it's covered.
      setFailed(!field.current);
      field.current?.select();
    }
  };
  return (
    <div className="board__start">
      <Cover what={label} cover={cover}>
        <div className="board__field">
          <label htmlFor={id}>{label}</label>
          <p id={`${id}-help`} className="hf-small board__muted">
            {help}
          </p>
          <input
            ref={field}
            id={id}
            readOnly
            value={url}
            aria-describedby={`${id}-help`}
            onFocus={(event) => event.target.select()}
          />
        </div>
      </Cover>
      {failed && cover.covered ? (
        <p role="alert" className="board__problem">
          {t("streaming.notCopied")}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button onClick={() => void copy()}>
          {t(copied === url ? "room.invite.copied" : "room.invite.copy")}
        </Button>
        {"share" in navigator ? (
          // Closing the share sheet is a refusal, and needs nothing done.
          <Button onClick={() => void navigator.share({ url }).catch(() => undefined)}>
            {t("room.invite.share")}
          </Button>
        ) : null}
      </div>
    </div>
  );
}
