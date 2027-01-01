import type { Answer, Prompt } from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { Button, PromptControl } from "@hushfire/ui";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useTableWords } from "../board/words";

interface HostPromptsProps {
  /** What the host can do now, as everyone is told. */
  prompts: Prompt[];
  names: string[];
  /** The game being played, for its words. */
  game?: string | undefined;
  act: (action: Action) => void;
  onTaken: () => void;
}

/** What the game offers its host now, such as closing the vote. Nobody can go back over it, so a button asks first. */
export function HostPrompts({ prompts, names, game, act, onTaken }: HostPromptsProps) {
  const { t } = useTranslation();
  const { wording, seatName, promptWords } = useTableWords(names, game);
  const [sure, setSure] = useState<string>();
  const list = useRef<HTMLDivElement>(null);
  if (prompts.length === 0) return null;
  return (
    <div
      ref={list}
      className="board__asked"
      role="group"
      aria-label={t("room.host.now")}
      tabIndex={-1}
    >
      {prompts.map((prompt) => {
        const answer = (given: Answer) => {
          act({ answer: { prompt: prompt.id, answer: given } });
          onTaken();
        };
        if (prompt.kind !== "acknowledge")
          return (
            <PromptControl
              key={prompt.id}
              prompt={prompt}
              say={wording.say}
              seatName={seatName}
              words={promptWords}
              onAnswer={answer}
            />
          );
        const what = wording.say(prompt.wording);
        return sure === prompt.id ? (
          <div key={prompt.id} className="board__buttons">
            <p role="alert">{t("room.host.sure")}</p>
            <Button
              onClick={() => {
                answer("acknowledge");
              }}
            >
              {t("room.host.sureYes", { what })}
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                setSure(undefined);
                list.current?.focus();
              }}
            >
              {t("room.host.sureNo")}
            </Button>
          </div>
        ) : (
          <div key={prompt.id} className="board__buttons">
            <Button
              onClick={() => {
                setSure(prompt.id);
              }}
            >
              {what}
            </Button>
          </div>
        );
      })}
    </div>
  );
}
