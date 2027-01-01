import type { Answer, Prompt, SeatId, Text } from "@hushfire/engine";
import { useId, useState, type ReactNode } from "react";
import { Button } from "./Button";

/** The words that belong to the screen rather than to the prompt. */
export interface PromptWords {
  yes: string;
  no: string;
  /** The button that sends a choice, such as "Confirm". */
  confirm: string;
  /** How many to pick, such as "Pick 2" or "Pick 1 to 3". */
  pick: (least: number, most: number) => string;
  /** Who chooses together, and who made the choice as it stands. */
  together: (seats: SeatId[], by: SeatId | undefined) => string;
  /** How much has been written, such as "12 of 280 characters". */
  characters: (count: number, most: number) => string;
  /** Shown for written words that are no longer kept. */
  unavailable: string;
}

/** Props for {@link PromptControl}. */
export interface PromptControlProps {
  prompt: Prompt;
  /** Words a message from the game's text. */
  say: (text: Text) => string;
  seatName: (seat: SeatId) => string;
  words: PromptWords;
  onAnswer: (answer: Answer) => void;
  /** An answer is on its way, so nothing can be pressed. */
  busy?: boolean;
  /** The words of a stored text, from beside the view, if they're still kept. */
  written?: (id: string) => string | undefined;
}

interface Option {
  key: string;
  label: string;
  answer: string | number;
}

/**
 * The general version of a prompt, for any mechanic. It shows what's asked, the choices and the
 * answer as it stands.
 *
 * Nothing is sent until it's confirmed, so a slip of the finger in a dark room can be put right.
 * Yes, no, passing and a single button are sent at once. Once answered, a prompt that can't be
 * changed only shows its answer. Words are written in a labelled text box and sent with the
 * confirm button.
 */
export function PromptControl(props: PromptControlProps) {
  const { prompt, say, seatName, words, onAnswer, busy = false, written } = props;
  const { kind, current } = prompt;
  const locked = busy || (current !== undefined && !prompt.canChange);

  if (kind === "acknowledge") {
    return (
      <Button
        variant={prompt.standing === "asked" ? "primary" : "secondary"}
        disabled={locked}
        onClick={() => onAnswer("acknowledge")}
      >
        {say(prompt.wording)}
      </Button>
    );
  }

  const pass = prompt.pass ? (
    <Toggle on={current === "pass"} disabled={locked} onPress={() => onAnswer("pass")}>
      {say(prompt.pass)}
    </Toggle>
  ) : null;

  if (typeof kind === "object" && "write" in kind) {
    const stored =
      typeof current === "object" && "written" in current ? current.written : undefined;
    const kept = stored === undefined ? undefined : written?.(stored);
    return (
      <Write
        // A new question or a new answer replaces what was being written here.
        key={`${prompt.id} ${stored ?? ""}`}
        label={say(prompt.wording)}
        prompt={prompt}
        most={kind.write.most}
        wrote={kept}
        gone={stored !== undefined && kept === undefined}
        locked={locked}
        words={words}
        onSend={(text) => onAnswer({ text })}
      >
        {pass}
      </Write>
    );
  }

  let controls;
  if (kind === "yes-no") {
    const said = typeof current === "object" && "yes-no" in current ? current["yes-no"] : undefined;
    controls = (
      <div className="hf-prompt__choices">
        {[true, false].map((yes) => (
          <Toggle
            key={String(yes)}
            on={said === yes}
            disabled={locked}
            onPress={() => onAnswer({ "yes-no": yes })}
          >
            {yes ? words.yes : words.no}
          </Toggle>
        ))}
        {pass}
      </div>
    );
  } else {
    const seats = "choose-seats" in kind;
    const { least, most } = seats ? kind["choose-seats"] : kind["choose-options"];
    const options: Option[] = seats
      ? kind["choose-seats"].choices.map((s) => ({ key: `${s}`, label: seatName(s), answer: s }))
      : kind["choose-options"].choices.map((c) => ({
          key: c.id,
          label: say(c.wording),
          answer: c.id,
        }));
    const chosen = chosenKeys(current);
    // An answer filled in, such as a random draw, which is sent only once it's confirmed.
    const start = chosen.length > 0 ? chosen : chosenKeys(prompt.suggested);
    controls = (
      <Choose
        // A new question or a new answer, such as a teammate's, replaces what was picked here.
        key={`${prompt.id} ${chosen.join(" ")} ${start.join(" ")}`}
        options={options}
        start={start}
        least={least}
        most={most}
        chosen={chosen}
        locked={locked}
        words={words}
        onConfirm={(picked) =>
          onAnswer(
            seats
              ? { seats: picked.map((o) => Number(o.answer)) }
              : { options: picked.map((o) => String(o.answer)) },
          )
        }
      >
        {pass}
      </Choose>
    );
  }

  return (
    <fieldset className="hf-prompt" data-standing={prompt.standing} data-label={prompt.label}>
      <legend className="hf-subheading">{say(prompt.wording)}</legend>
      {prompt.together ? (
        <p className="hf-small">{words.together(prompt.together.seats, prompt.together.by)}</p>
      ) : null}
      {prompt.hints?.length ? (
        <ul className="hf-prompt__hints">
          {prompt.hints.map((hint, i) => (
            <li key={i}>{say(hint)}</li>
          ))}
        </ul>
      ) : null}
      {controls}
    </fieldset>
  );
}

interface WriteProps {
  label: string;
  prompt: Prompt;
  most: number;
  /** The words as they stand, if any were written and are still kept. */
  wrote: string | undefined;
  /** Words were written, but they're no longer kept. */
  gone: boolean;
  locked: boolean;
  words: PromptWords;
  onSend: (text: string) => void;
  children: ReactNode;
}

/** A text box for words of the viewer's own, with how much is left. */
function Write({ label, prompt, most, wrote, gone, locked, words, onSend, children }: WriteProps) {
  const id = useId();
  const [text, setText] = useState(wrote ?? "");
  // Counted as the text box's limit counts, in UTF-16 units. That's never fewer than the
  // characters the engine counts, so whatever fits here fits there.
  const count = text.length;
  const blank = text.trim() === "";
  return (
    <div className="hf-prompt" data-standing={prompt.standing} data-label={prompt.label}>
      <label className="hf-subheading" htmlFor={id}>
        {label}
      </label>
      <textarea
        id={id}
        className="hf-write"
        value={text}
        maxLength={most}
        rows={3}
        readOnly={locked}
        aria-describedby={`${id}-count`}
        onChange={(event) => setText(event.target.value)}
      />
      <p id={`${id}-count`} className="hf-small">
        {gone ? `${words.unavailable} ` : ""}
        {words.characters(count, most)}
      </p>
      <div className="hf-prompt__actions">
        <Button
          variant="primary"
          disabled={locked || blank || text === wrote}
          onClick={() => onSend(text)}
        >
          {words.confirm}
        </Button>
        {children}
      </div>
    </div>
  );
}

/** The choices the answer as it stands names. */
function chosenKeys(current: Answer | undefined): string[] {
  if (typeof current !== "object") return [];
  if ("seats" in current) return current.seats.map(String);
  return "options" in current ? current.options : [];
}

interface ChooseProps {
  options: Option[];
  least: number;
  most: number;
  /** The answer as it stands. */
  chosen: string[];
  /** What's picked to begin with: the answer as it stands, or else one suggested. */
  start: string[];
  locked: boolean;
  words: PromptWords;
  onConfirm: (picked: Option[]) => void;
  children: ReactNode;
}

function Choose({
  options,
  least,
  most,
  chosen,
  start,
  locked,
  words,
  onConfirm,
  children,
}: ChooseProps) {
  const [picked, setPicked] = useState(start);
  const press = (key: string) => {
    if (picked.includes(key)) setPicked(picked.filter((k) => k !== key));
    else if (most === 1) setPicked([key]);
    else setPicked([...picked, key]);
  };
  const full = most > 1 && picked.length >= most;
  const same = picked.length === chosen.length && picked.every((key) => chosen.includes(key));
  const enough = picked.length >= least && picked.length <= most;
  return (
    <>
      {most > 1 ? <p className="hf-small">{words.pick(least, most)}</p> : null}
      <div className="hf-prompt__choices">
        {options.map((option) => (
          <Toggle
            key={option.key}
            on={picked.includes(option.key)}
            disabled={locked || (full && !picked.includes(option.key))}
            onPress={() => press(option.key)}
          >
            {option.label}
          </Toggle>
        ))}
      </div>
      <div className="hf-prompt__actions">
        <Button
          variant="primary"
          disabled={locked || !enough || (same && chosen.length > 0)}
          onClick={() => onConfirm(options.filter((o) => picked.includes(o.key)))}
        >
          {words.confirm}
        </Button>
        {children}
      </div>
    </>
  );
}

interface ToggleProps {
  on: boolean;
  disabled: boolean;
  onPress: () => void;
  children: string;
}

/** A choice. When picked, it has a tick as well as a colour. */
function Toggle({ on, disabled, onPress, children }: ToggleProps) {
  return (
    <button
      type="button"
      className="hf-button hf-button--secondary hf-choice"
      aria-pressed={on}
      disabled={disabled}
      onClick={onPress}
    >
      {on ? (
        <svg className="hf-choice__tick" viewBox="0 0 16 16" width="16" height="16" aria-hidden>
          <path d="M2.5 8.5l3.5 3.5 7.5-8" fill="none" stroke="currentColor" strokeWidth="2.5" />
        </svg>
      ) : null}
      {children}
    </button>
  );
}
