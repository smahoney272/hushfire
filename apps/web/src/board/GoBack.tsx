import type { Line, Name, WentBack } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { BoardTools } from "./NarratorBoard";

interface GoBackProps {
  lines: Line[];
  /** What corrections have left to put right, if there were any. */
  back: WentBack | undefined;
  /** Whether there's anything to go back over, for someone who can. */
  canUndo: boolean;
  /** Why the last thing done was refused, if it was. */
  refused: Name | undefined;
  tools: BoardTools;
}

/** Going back over the last step or to an earlier one, and what that leaves to put right (ADR 0178). */
export function GoBack({ lines, back, canUndo, refused, tools }: GoBackProps) {
  const { t } = useTranslation();
  const { act, players } = tools;
  return (
    <>
      <PutRight back={back} canPutBack={canUndo || players === "here"} tools={tools} />
      {canUndo ? (
        <>
          <div className="board__buttons board__back">
            <Button onClick={() => act("undo")}>{t("board.game.undo")}</Button>
          </div>
          <ToAStep lines={lines} refused={refused} tools={tools} />
        </>
      ) : null}
    </>
  );
}

/** What was said that no longer stands, and doing again what was undone. */
function PutRight({
  back,
  canPutBack,
  tools,
}: Pick<GoBackProps, "back" | "tools"> & { canPutBack: boolean }) {
  const { t } = useTranslation();
  const id = useId();
  const { act, seatName, wording } = tools;
  // The last correction whose news they've dealt with.
  const [dealt, setDealt] = useState(-1);
  if (!back) return null;
  const said = back.said.filter(({ by }) => by > dealt);
  const again = canPutBack ? back.again : 0;
  if (said.length + again === 0) return null;
  return (
    <section className="board__section" aria-labelledby={id}>
      <h3 id={id} className="hf-subheading">
        {t("board.back.title")}
      </h3>
      {again > 0 ? (
        <>
          <p>{t("board.back.again.lead")}</p>
          <div className="board__buttons">
            <Button onClick={() => act("play-again")}>
              {t("board.back.again.go", { count: again })}
            </Button>
          </div>
        </>
      ) : null}
      {said.length > 0 ? (
        <>
          <p>{t("board.back.said")}</p>
          <ul>
            {said.map(({ seat, text }, i) => (
              <li key={i}>
                <span className="hf-small board__muted">
                  {seat === undefined
                    ? t("board.back.everyone")
                    : t("board.story.to", { names: seatName(seat) })}
                </span>{" "}
                {wording.say(text)}
              </li>
            ))}
          </ul>
          <div className="board__buttons">
            <Button onClick={() => setDealt(back.at)}>{t("board.back.dealt")}</Button>
          </div>
        </>
      ) : null}
    </section>
  );
}

/** Choosing the step to go back to. */
function ToAStep({ lines, refused, tools }: Pick<GoBackProps, "lines" | "refused" | "tools">) {
  const { t } = useTranslation();
  const id = useId();
  const { act, seatName, wording } = tools;
  const [chosen, setChosen] = useState<number>();
  const [asked, setAsked] = useState(false);
  const steps = new Map<number, string[]>();
  for (const { step, text, to } of lines) {
    if (step === undefined) continue;
    const said = wording.say(text);
    const told =
      to.length > 0
        ? `${t("board.story.to", { names: wording.list(to.map(seatName)) })} ${said}`
        : said;
    steps.set(step, [...(steps.get(step) ?? []), told]);
  }
  // The last one has a button of its own.
  const offered = [...steps].reverse().slice(1);
  if (offered.length === 0) return null;
  const to = offered.some(([step]) => step === chosen) ? chosen : undefined;
  const over = [...steps].filter(([step]) => to !== undefined && step >= to);
  const sure = asked && refused === "needs-confirmation";
  return (
    <details className="board__more" data-part="back">
      <summary>{t("board.back.further")}</summary>
      <div className="board__field">
        <label htmlFor={id}>{t("board.back.where")}</label>
        <select
          id={id}
          value={to ?? ""}
          onChange={(event) => {
            setChosen(event.target.value === "" ? undefined : Number(event.target.value));
            setAsked(false);
          }}
        >
          <option value="">{t("board.back.choose")}</option>
          {offered.map(([step, said]) => (
            <option key={step} value={step}>
              {said.join(" ")}
            </option>
          ))}
        </select>
      </div>
      {to === undefined ? null : (
        <>
          <p>{t("board.back.over")}</p>
          <ol>
            {over.map(([step, said]) => (
              <li key={step}>{said.join(" ")}</li>
            ))}
          </ol>
          {sure ? <p>{t("board.back.sureLead")}</p> : null}
          <div className="board__buttons">
            <Button
              onClick={() => {
                setAsked(!sure);
                act({ "undo-to": { to, confirmed: sure } });
              }}
            >
              {t(sure ? "board.back.sure" : "board.back.go")}
            </Button>
          </div>
        </>
      )}
    </details>
  );
}
