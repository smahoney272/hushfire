/** The flame-and-crescent mark. Its colour comes from `--ember-mark`, so instances recolour it. */

const flame =
  "M32 3C38 13 50 21 50 38C50 50 42 58 32 58C22 58 14 50 14 38C14 29 19 23 24 18C24 24 26 28 29 29C28 20 29 11 32 3Z M30.96 31.06A10 10 0 1 0 41.38 44.46A7.2 7.2 0 0 1 30.96 31.06Z";

/** Props for {@link Mark}. */
export interface MarkProps {
  size?: number;
  /** An accessible name. Leave it out when the mark sits beside the instance name. */
  label?: string;
  className?: string;
}

/** The flame mark, drawn in `--ember-mark`. Decorative unless given a label. */
export function Mark({ size = 32, label, className }: MarkProps) {
  const a11y = label
    ? ({ role: "img", "aria-label": label } as const)
    : ({ "aria-hidden": true, focusable: false } as const);
  return (
    <svg
      className={className}
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="var(--ember-mark)"
      {...a11y}
    >
      <path fillRule="evenodd" d={flame} />
    </svg>
  );
}
