import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { useList } from "../../shared/formats";
import type { CaptionAsk, PersonId, Voice } from "../generated/protocol";
import type { Captioned } from "./captions";
import type { VoiceChoices } from "./choices";
import type { OwnCaptions } from "./useCaptions";

interface CaptionsPartProps {
  voice: Voice;
  you: PersonId | undefined;
  own: OwnCaptions;
  captions: readonly Captioned[];
  choices: VoiceChoices;
  onChoose: (change: Partial<VoiceChoices>) => void;
  ask: (ask: CaptionAsk) => void;
  /** Whom they've muted, whose captions they don't want either. */
  muted: readonly PersonId[];
  /** Whether what's private is covered, as other people can see the screen. */
  covered: boolean;
}

/** How many captions stay on the page. */
const SHOWN = 8;

/** Captions of what others say, and choosing to have what this person says captioned (ADR 0169). */
export function CaptionsPart(props: CaptionsPartProps) {
  const { voice, you, own, choices, onChoose, ask, muted, covered } = props;
  const { t } = useTranslation();
  const list = useList();
  const id = useId();
  const [asked, setAsked] = useState(false);
  const makers = voice.captions?.made_by ?? [];
  const others = voice.people.filter((person) => person.id !== you);
  const made = others.filter((person) => makers.includes(person.id)).map(({ name }) => name);
  const seen = props.captions
    .filter((c) => !muted.includes(c.person) && !(covered && c.private))
    .slice(-SHOWN);
  const line = (caption: Captioned) => (
    <li key={`${caption.person}-${caption.phrase}-${caption.proof?.at ?? "now"}`}>
      <strong>
        {t(caption.private ? "voice.captions.inPrivate" : "voice.captions.said", {
          name: caption.name || t("voice.captions.someone"),
        })}
      </strong>{" "}
      {caption.words}
    </li>
  );
  const makes = choices.captions === true;
  return (
    <section className="voice__captions" aria-labelledby={`${id}-title`}>
      <h3 id={`${id}-title`} className="hf-subheading">
        {t("voice.captions.title")}
      </h3>
      <label className="board__check">
        <input
          type="checkbox"
          checked={choices.reads === true}
          onChange={({ target }) => onChoose({ reads: target.checked })}
        />
        {t("voice.captions.read")}
      </label>
      {choices.reads ? (
        <>
          <div className={choices.large ? "captions captions--large" : "captions"}>
            {/* Only whole phrases are read out, as the start of one changes with every word. */}
            <div role="log" aria-label={t("voice.captions.lately")}>
              <ol>{seen.filter(({ proof }) => proof).map(line)}</ol>
            </div>
            <ol aria-label={t("voice.captions.now")}>
              {seen.filter(({ proof }) => !proof).map(line)}
            </ol>
            {seen.length === 0 ? <p>{t("voice.captions.none")}</p> : null}
          </div>
          <p>
            {made.length > 0
              ? t("voice.captions.from", { names: list(made) })
              : t("voice.captions.fromNobody")}
          </p>
          <label className="board__check">
            <input
              type="checkbox"
              checked={choices.large === true}
              onChange={({ target }) => onChoose({ large: target.checked })}
            />
            {t("voice.captions.large")}
          </label>
          {made.length < others.length ? (
            <>
              <div className="board__buttons">
                <Button
                  onClick={() => {
                    ask("wish");
                    setAsked(true);
                  }}
                  aria-describedby={`${id}-wish`}
                >
                  {t("voice.captions.wish")}
                </Button>
              </div>
              <p id={`${id}-wish`} className="hf-small board__muted" role="status">
                {t(asked ? "voice.captions.wished" : "voice.captions.wishHelp")}
              </p>
            </>
          ) : null}
        </>
      ) : null}
      {voice.captions?.wished && !choices.reads && !makes ? (
        <p role="status">{t("voice.captions.wanted")}</p>
      ) : null}
      {choices.silent ? null : own.can ? (
        <>
          <label className="board__check">
            <input
              type="checkbox"
              checked={makes}
              aria-describedby={`${id}-make`}
              onChange={({ target }) => {
                onChoose({ captions: target.checked });
                if (target.checked) own.make();
              }}
            />
            {t("voice.captions.make")}
          </label>
          <p id={`${id}-make`} className="hf-small board__muted">
            {t("voice.captions.makeHelp")}
          </p>
          <div role="status">
            {own.at === "preparing" ? <p>{t("voice.captions.preparing")}</p> : null}
            {own.at === "on" ? <p>{t("voice.captions.making")}</p> : null}
            {own.at === "failed" ? (
              <p className="board__problem">{t("voice.captions.failed")}</p>
            ) : null}
          </div>
        </>
      ) : (
        <p className="hf-small board__muted">{t("voice.captions.cant")}</p>
      )}
    </section>
  );
}
