import type { CSSProperties, ReactNode } from "react";
import { Picture } from "./Picture";
import { FactionGlyph, StateGlyph, type FactionKind } from "./glyphs";

/** What a seat shows. Game packs supply the words; these are the visual states. */
export type SeatState = "alive" | "voted" | "on-the-block" | "dead" | "asleep";

/** A faction the viewer knows or suspects for a seat, always shown with its glyph and name. */
export interface SeatFaction {
  kind: FactionKind;
  label: string;
  /** A guess the viewer pinned, rather than something the game told them. */
  suspected?: boolean;
}

/** Props for {@link Seat}. */
export interface SeatProps {
  name: string;
  /** The letter on the token, when they chose no picture. Defaults to the name's first letter. */
  initial?: string;
  /** The picture they chose, from {@link pictureNames}. */
  picture?: string;
  /** The address of their photo, shown instead. */
  photo?: string;
  /** What their camera sees, shown instead of either while they're awake. Whatever it says isn't read out. */
  film?: ReactNode;
  pronouns?: string;
  state: SeatState;
  /** The status in words, from the game pack: "On the block", "Dead", "Alive". */
  status: string;
  /** Set on the viewer's own seat, with the word to show ("You") before its status. */
  youLabel?: string;
  faction?: SeatFaction;
  /** `circle` stacks the token over the words; `row` sets them side by side for lists. */
  layout?: "circle" | "row";
  selected?: boolean;
  onSelect?: () => void;
  /** Whether it's only to look at, so it isn't a button. */
  still?: boolean;
  /** Whether it stands out from the rest, which its status says in words. */
  pointed?: boolean;
  style?: CSSProperties;
}

const statusGlyph: Partial<Record<SeatState, "on-the-block" | "spark" | "dead">> = {
  "on-the-block": "on-the-block",
  voted: "spark",
  dead: "dead",
};

/**
 * A player's place in the circle: a round token, their name and a status line in words. The
 * whole seat is one button, named like "Theo, on the block".
 */
export function Seat({
  name,
  initial,
  picture,
  photo,
  film,
  pronouns,
  state,
  status,
  youLabel,
  faction,
  layout = "circle",
  selected = false,
  onSelect,
  still = false,
  pointed = false,
  style,
}: SeatProps) {
  const glyph = statusGlyph[state];
  // The visible words are the accessible name (WCAG 2.5.3); hidden commas make it read
  // "Theo he/him, On the block" rather than one run-on phrase.
  const comma = <span className="hf-visually-hidden">, </span>;
  const looks = {
    className: `hf-seat hf-seat--${layout}`,
    "data-state": state,
    "data-pointed": pointed ? "" : undefined,
    "data-you": youLabel !== undefined ? "" : undefined,
    style,
  };
  const shown = (
    <>
      <span className="hf-seat__token" aria-hidden="true">
        {state === "asleep" ? (
          <svg className="hf-seat__silhouette" viewBox="0 0 58 84" width="30" height="40">
            <circle cx="29" cy="18" r="15" />
            <path d="M4 84C4 52 14 38 29 38S54 52 54 84Z" />
          </svg>
        ) : film ? (
          film
        ) : (
          <Picture
            name={name}
            picture={picture}
            photo={photo}
            {...(initial === undefined ? {} : { initial })}
          />
        )}
        {state === "voted" ? <span className="hf-seat__spark" /> : null}
      </span>
      <span className="hf-seat__words">
        <span className="hf-seat__name">
          {name}
          {pronouns ? " " : null}
          {pronouns ? <span className="hf-seat__pronouns">{pronouns}</span> : null}
        </span>
        {comma}
        <span className="hf-seat__status">
          {glyph ? <StateGlyph state={glyph} size={12} /> : null}
          {youLabel !== undefined ? (
            <>
              <span className="hf-seat__you">{youLabel}</span>
              <span aria-hidden="true"> · </span>
              {comma}
            </>
          ) : null}
          <span className="hf-seat__status-text">{status}</span>
        </span>
      </span>
      {faction ? (
        <span
          className="hf-seat__faction"
          data-faction={faction.kind}
          data-suspected={faction.suspected ? "" : undefined}
        >
          {comma}
          <FactionGlyph faction={faction.kind} size={14} />
          {faction.suspected ? "? " : null}
          {faction.label}
        </span>
      ) : null}
    </>
  );
  if (still) return <div {...looks}>{shown}</div>;
  return (
    <button type="button" aria-pressed={selected} onClick={onSelect} {...looks}>
      {shown}
    </button>
  );
}
