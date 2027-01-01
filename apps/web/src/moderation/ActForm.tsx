import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Acting, Category, MeasureKind, ModerationRefused } from "./generated/protocol";
import { ReasonForm } from "./ReasonForm";
import { inDays, LengthChoice, RuleChoice, type Length } from "./RuleAndLength";
import { useWords } from "./words";

interface ActFormProps {
  /** What can be done in this case. */
  measures: MeasureKind[];
  /** What the space or group they act for is called, if it isn't the instance. */
  place: string | undefined;
  /** What the case is about, which is the rule unless they choose another. */
  category: Category;
  /** The reported messages that can be taken down, with what they say. */
  messages: { id: string; words: string }[];
  send: (acting: Acting) => Promise<ModerationRefused | undefined>;
}

/** Doing something about a case. Whoever it's done to is told the rule and the reason. */
export function ActForm({ measures, place, category, messages, send }: ActFormProps) {
  const { t } = useTranslation();
  const words = useWords();
  const id = useId();
  const [chosen, setChosen] = useState<MeasureKind>("note");
  const [length, setLength] = useState<Length>("7");
  const [rule, setRule] = useState<Category>(category);
  const [picked, setPicked] = useState<string>();
  const message = messages.find(({ id }) => id === picked) ?? messages[0];
  // Something may have stopped being possible, such as once the room has gone.
  const kind = measures.includes(chosen) ? chosen : "note";
  const secret = kind === "note";
  // A ban can be for good, and a mute always ends.
  const mute = kind === "mute-chat" || kind === "mute-voice";
  const lasting = mute && length === "" ? "7" : length;
  return (
    <>
      <h3 className="hf-subheading">{t("moderation.act.title")}</h3>
      <ReasonForm
        label={t("moderation.act.reason")}
        help={t(secret ? "moderation.act.private" : "moderation.act.told")}
        go={t("moderation.act.go")}
        usual={secret ? undefined : words(kind, rule)}
        before={
          <>
            <div className="board__field">
              <label htmlFor={`${id}-kind`}>{t("moderation.act.kind")}</label>
              <select
                id={`${id}-kind`}
                value={kind}
                aria-describedby={`${id}-kind-help`}
                onChange={(event) => setChosen(event.target.value as MeasureKind)}
              >
                {measures.map((value) => (
                  <option key={value} value={value}>
                    {value === "ban" && place
                      ? t("moderation.measure.banHere", { name: place })
                      : t(`moderation.measure.${value}`)}
                  </option>
                ))}
              </select>
              <p id={`${id}-kind-help`} className="hf-small board__muted">
                {t(kind === "ban" && place ? "moderation.does.banHere" : `moderation.does.${kind}`)}
              </p>
            </div>
            {kind === "ban" || mute ? (
              <LengthChoice value={lasting} onChange={setLength} ends={mute} />
            ) : null}
            {kind === "remove-message" ? (
              <div className="board__field">
                <label htmlFor={`${id}-message`}>{t("moderation.act.message")}</label>
                <select
                  id={`${id}-message`}
                  value={message?.id}
                  onChange={(event) => setPicked(event.target.value)}
                >
                  {messages.map(({ id, words }) => (
                    <option key={id} value={id}>
                      {words.length > 60 ? `${words.slice(0, 60)}…` : words}
                    </option>
                  ))}
                </select>
              </div>
            ) : null}
            {secret ? null : <RuleChoice value={rule} onChange={setRule} />}
          </>
        }
        send={(reason) =>
          send({
            kind,
            reason,
            ...(secret ? {} : { rule }),
            ...(kind === "ban" || mute ? inDays(lasting) : {}),
            ...(kind === "remove-message" && message ? { message: message.id } : {}),
          })
        }
      />
    </>
  );
}
