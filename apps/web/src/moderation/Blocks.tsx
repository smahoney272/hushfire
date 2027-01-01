import { Button, useAnnounce } from "@hushfire/ui";
import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useWhen } from "../shared/useWhen";
import { fetchBlocks, undoBlock } from "./api";
import { useFetched } from "./useFetched";
import "./moderation.css";

/** Whom the signed-in account has blocked, and undoing it. Nothing, if it's nobody. */
export function Blocks() {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const when = useWhen();
  const id = useId();
  const title = useRef<HTMLHeadingElement>(null);
  const blocks = useFetched(fetchBlocks).value;
  const [undone, setUndone] = useState<string[]>([]);
  const [failed, setFailed] = useState(false);
  if (!blocks || blocks.length === 0) return null;
  const left = blocks.filter((block) => !undone.includes(block.id));

  const undo = async (block: string, name: string) => {
    const answer = await undoBlock(block);
    // It may have been undone on another device.
    const gone = answer.ok || answer.reason === "not-found";
    setFailed(!gone);
    if (!gone) return;
    setUndone((before) => [...before, block]);
    announce(t("block.undone", { name }));
    // The button they pressed is gone.
    title.current?.focus();
  };

  return (
    <section className="account__section hf-paper" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} ref={title} tabIndex={-1} className="hf-subheading">
        {t("block.list")}
      </h2>
      <p>{left.length > 0 ? t("block.lead") : t("block.none")}</p>
      <ul className="account__list">
        {left.map(({ id: block, name, made }) => (
          <li key={block} className="account__item">
            <span>
              {name}
              <br />
              <span className="hf-small board__muted">{t("block.when", { when: when(made) })}</span>
            </span>
            <Button
              aria-label={t("block.undoLabel", { name })}
              onClick={() => void undo(block, name)}
            >
              {t("block.undo")}
            </Button>
          </li>
        ))}
      </ul>
      {failed ? (
        <p role="alert" className="board__problem">
          {t("block.refused.unavailable")}
        </p>
      ) : null}
    </section>
  );
}
