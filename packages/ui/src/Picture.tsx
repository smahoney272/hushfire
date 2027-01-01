import { useState, type ReactNode } from "react";

/**
 * The pictures people can choose, drawn as cut paper in the text colour, so none can be taken for a team's
 * colour or a state in a game. All are original.
 */
const drawings = {
  acorn: (
    <>
      <path d="M24 11V6" className="hf-picture__line" />
      <path d="M12 21C12 13 18 10 24 10S36 13 36 21Z" className="hf-picture__second" />
      <path d="M14 23H34C34 33 29 37 24 42C19 37 14 33 14 23Z" />
    </>
  ),
  boat: (
    <>
      <path d="M25 7V28H38Z" className="hf-picture__second" />
      <path d="M22 11V28H11ZM8 31H40L35 40H13Z" />
    </>
  ),
  cat: (
    <>
      <path d="M11 9L18 15Q24 13 30 15L37 9V26C37 35 31 40 24 40S11 35 11 26Z" />
      <g className="hf-picture__cut">
        <circle cx="19" cy="25" r="2.2" />
        <circle cx="29" cy="25" r="2.2" />
        <path d="M22 30H26L24 32.5Z" />
      </g>
    </>
  ),
  comet: (
    <>
      <path
        d="M23 14L8 28M24.5 19L6 38M29 24L13 41"
        className="hf-picture__line hf-picture__line--second"
      />
      <circle cx="31" cy="17" r="8.5" />
    </>
  ),
  fish: (
    <>
      <path d="M31 24L42 15V33Z" className="hf-picture__second" />
      <path d="M6 24C13 13 27 13 34 24C27 35 13 35 6 24Z" />
      <circle cx="14" cy="22" r="2" className="hf-picture__cut" />
      <path d="M21 18Q24.5 24 21 30" className="hf-picture__line hf-picture__line--cut" />
    </>
  ),
  kite: (
    <>
      <path d="M24 32Q15 34 18 38T11 44" className="hf-picture__line hf-picture__line--second" />
      <path d="M27 5L40 18L24 33L14 18Z" />
      <path d="M27 5L24 33M14 18H40" className="hf-picture__line hf-picture__line--cut" />
    </>
  ),
  leaf: (
    <>
      <path d="M9 39C7 20 18 8 40 8C41 29 29 41 9 39Z" />
      <path d="M9 39L32 16M18 30V20M18 30H28" className="hf-picture__line hf-picture__line--cut" />
    </>
  ),
  mountain: (
    <>
      <circle cx="36" cy="13" r="4.5" className="hf-picture__second" />
      <path d="M4 39L19 13L28 28L32 22L44 39Z" />
      <path d="M19 13L14.4 21L18 19.5L20.5 22.5L23.8 21Z" className="hf-picture__cut" />
    </>
  ),
  mushroom: (
    <>
      <path d="M18 27H30C29 33 30 37 32 41H16C18 37 19 33 18 27Z" className="hf-picture__second" />
      <path d="M7 26C7 14 15 8 24 8S41 14 41 26Z" />
      <g className="hf-picture__cut">
        <circle cx="16" cy="19" r="2.8" />
        <circle cx="26" cy="14" r="2.4" />
        <circle cx="33" cy="20.5" r="2.4" />
      </g>
    </>
  ),
  owl: (
    <>
      <path d="M12 8L18 12Q24 10 30 12L36 8V29C36 37 31 42 24 42S12 37 12 29Z" />
      <g className="hf-picture__cut">
        <circle cx="18.5" cy="20" r="4.8" />
        <circle cx="29.5" cy="20" r="4.8" />
        <path d="M22 26H26L24 30Z" />
      </g>
      <circle cx="18.5" cy="20" r="2" />
      <circle cx="29.5" cy="20" r="2" />
      <path
        d="M18 35Q20.5 37.5 23 35M25 35Q27.5 37.5 30 35"
        className="hf-picture__line hf-picture__line--cut"
      />
    </>
  ),
  snail: (
    <>
      <path d="M39 24L36 16M41 23L44 16" className="hf-picture__line hf-picture__line--second" />
      <path
        d="M6 40C6 36 10 35 14 35H33C37 35 37 30 36.5 24L41.5 22C45 32 42 40 35 40Z"
        className="hf-picture__second"
      />
      <circle cx="21" cy="24" r="12" />
      <path
        d="M21 25A2.5 2.5 0 1 1 23.5 27.5A6 6 0 0 1 16 21A7.5 7.5 0 0 1 28 19"
        className="hf-picture__line hf-picture__line--cut"
      />
    </>
  ),
  teapot: (
    <>
      <path d="M13 25C4 22 4 36 14 35M34 30C40 29 37 21 42 19" className="hf-picture__line" />
      <path d="M15 19C16 13 30 13 31 19Z" className="hf-picture__second" />
      <circle cx="23" cy="11.5" r="2.4" />
      <path d="M13 21H33C37 28 35 36 30 40H16C11 36 9 28 13 21Z" />
    </>
  ),
} satisfies Record<string, ReactNode>;

/** A picture someone can choose. */
export type PictureName = keyof typeof drawings;

/** Every picture someone can choose, in the order they're offered. */
export const pictureNames = Object.keys(drawings) as PictureName[];

/** What's behind the letter when nobody chose a picture. Each is quiet, so the letter stays easy to read. */
const patterns: readonly ReactNode[] = [
  <path key="hills" d="M0 36Q12 26 24 36T48 36V48H0Z" />,
  <path key="rays" d="M24 24L0 6V0H8ZM24 24L40 0H48V6ZM24 24L48 42V48H40ZM24 24L8 48H0V42Z" />,
  <path key="half" d="M0 48V0L48 48Z" />,
  <path key="bands" d="M0 8H48V15H0ZM0 33H48V40H0Z" />,
  <path key="corner" d="M48 0V26A26 26 0 0 1 22 0ZM0 48V34A14 14 0 0 1 14 48Z" />,
  <path key="peaks" d="M0 48V38L8 30L16 38L24 30L32 38L40 30L48 38V48Z" />,
];

/** The same pattern for the same name, everywhere and every time. */
const patternFor = (name: string) => {
  let sum = 0;
  for (const letter of name) sum = (sum * 31 + (letter.codePointAt(0) ?? 0)) % 9973;
  return patterns[sum % patterns.length];
};

const isPicture = (name: string | undefined): name is PictureName =>
  name !== undefined && Object.hasOwn(drawings, name);

/** Whole, even when it's a letter that takes two parts to store. */
const firstLetter = (name: string) => (name.match(/^\P{M}\p{M}*/u)?.[0] ?? "").toUpperCase();

/** Props for {@link Picture}. */
export interface PictureProps {
  /** Whose it is, for the letter and pattern when they chose no picture. */
  name: string;
  /** The picture they chose. One this version of the app doesn't have shows as if they chose none. */
  picture?: string | undefined;
  /** The address of a photo to show instead. If it can't be shown, this is as without it. */
  photo?: string | undefined;
  /** The letter, when they chose none. Defaults to the name's first letter. */
  initial?: string;
  /** Its width and height, in pixels. Without this it fills what it's in. */
  size?: number;
  /** An accessible name. Leave it out when their name is beside it, which says it already. */
  label?: string;
}

/** Someone's picture: their photo, the one they chose, or one made from their name. */
export function Picture({
  name,
  picture,
  photo,
  initial = firstLetter(name),
  size,
  label,
}: PictureProps) {
  // Which photo couldn't be shown, so another is tried.
  const [gone, setGone] = useState<string>();
  if (photo !== undefined && photo !== gone) {
    return (
      <img
        className="hf-picture hf-picture--photo"
        src={photo}
        alt={label ?? ""}
        decoding="async"
        draggable={false}
        data-picture="photo"
        {...(size === undefined ? {} : { width: size, height: size })}
        onError={() => setGone(photo)}
      />
    );
  }
  const a11y = label
    ? ({ role: "img", "aria-label": label } as const)
    : ({ "aria-hidden": true, focusable: false } as const);
  const shown = isPicture(picture) ? picture : undefined;
  return (
    <svg
      className="hf-picture"
      viewBox="0 0 48 48"
      data-picture={shown ?? "made"}
      {...(size === undefined ? {} : { width: size, height: size })}
      {...a11y}
    >
      {shown ? (
        // Drawn a little smaller, so a round frame cuts nothing off.
        <g transform="translate(6 6) scale(0.75)">{drawings[shown]}</g>
      ) : (
        <>
          <g className="hf-picture__pattern">{patternFor(name)}</g>
          <text x="24" y="24" dy="0.36em" textAnchor="middle" className="hf-picture__letter">
            {initial}
          </text>
        </>
      )}
    </svg>
  );
}
