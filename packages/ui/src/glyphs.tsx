/**
 * Faction and state glyphs. Every coloured state also carries one of these shapes, so nothing is
 * told by colour alone (ADR 0005). They are decorative: the words beside them carry the meaning.
 */
import type { SVGProps } from "react";

/** The three faction kinds every game maps its teams onto. */
export type FactionKind = "town" | "shadow" | "wild";

type GlyphProps = Omit<SVGProps<SVGSVGElement>, "children"> & { size?: number };

function Glyph({ size = 16, ...props }: GlyphProps & { children: React.ReactNode }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
      {...props}
    />
  );
}

/** Town is a sun disc, shadow a crescent, wild a spiral. */
export function FactionGlyph({ faction, ...props }: GlyphProps & { faction: FactionKind }) {
  switch (faction) {
    case "town":
      return (
        <Glyph data-glyph="sun" {...props}>
          <circle cx="12" cy="12" r="5" fill="currentColor" />
          <path d="M12 2v2.5M12 19.5V22M2 12h2.5M19.5 12H22M4.9 4.9l1.8 1.8M17.3 17.3l1.8 1.8M4.9 19.1l1.8-1.8M17.3 6.7l1.8-1.8" />
        </Glyph>
      );
    case "shadow":
      return (
        <Glyph data-glyph="crescent" {...props}>
          <path d="M20 14.5A8.5 8.5 0 1 1 9.5 4a7 7 0 0 0 10.5 10.5Z" fill="currentColor" />
        </Glyph>
      );
    case "wild":
      return (
        <Glyph data-glyph="spiral" {...props}>
          <path d="M12 12a1.5 1.5 0 1 1 1.5 1.5A3 3 0 0 1 10.5 10.5a4.5 4.5 0 0 1 4.5-4.5 6 6 0 0 1 6 6 7.5 7.5 0 0 1-7.5 7.5A9 9 0 0 1 4.5 10.5" />
        </Glyph>
      );
  }
}

/** The state glyphs from the brand book. */
export type StateGlyphKind = "on-the-block" | "spark" | "dead" | "speaking" | "whispering";

/** On the block is an upward triangle; a vote is a diamond spark; dead is a cross. */
export function StateGlyph({ state, ...props }: GlyphProps & { state: StateGlyphKind }) {
  switch (state) {
    case "on-the-block":
      return (
        <Glyph data-glyph="triangle" {...props}>
          <path d="M12 4 21 20H3Z" fill="currentColor" />
        </Glyph>
      );
    case "spark":
      return (
        <Glyph data-glyph="diamond" {...props}>
          <path d="M12 3 20 12 12 21 4 12Z" fill="currentColor" />
        </Glyph>
      );
    case "dead":
      return (
        <Glyph data-glyph="cross" {...props}>
          <path d="M6 6l12 12M18 6 6 18" strokeWidth={2.5} />
        </Glyph>
      );
    case "speaking":
      return (
        <Glyph data-glyph="arcs" {...props}>
          <path d="M8 9a4 4 0 0 1 0 6M12 6a8 8 0 0 1 0 12M16 3a12 12 0 0 1 0 18" />
        </Glyph>
      );
    case "whispering":
      return (
        <Glyph data-glyph="bubble" {...props}>
          <path d="M4 5h16v11H10l-4 4v-4H4Z" />
          <path d="M8.5 10.5h.01M12 10.5h.01M15.5 10.5h.01" strokeWidth={2.5} />
        </Glyph>
      );
  }
}
