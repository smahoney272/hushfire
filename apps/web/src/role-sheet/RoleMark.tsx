/** The frame each group of roles has, so a group can be told without colour. */
const frames = [
  "M24 3a21 21 0 1 0 0 42 21 21 0 1 0 0-42Z",
  "M5 5H43V43H5Z",
  "M24 2 46 24 24 46 2 24Z",
  "M13 4H35L46 24 35 44H13L2 24Z",
  "M24 3 45 19 37 44H11L3 19Z",
];

/** The first letters of a name's first two words. */
const initials = (name: string) =>
  name
    .split(/\s+/)
    .slice(0, 2)
    .map((word) => Array.from(word)[0] ?? "")
    .join("")
    .toLocaleUpperCase();

interface RoleMarkProps {
  /** What the role is called, which is written beside it. */
  name: string;
  /** Which group on the sheet it's in, from 0. */
  group: number;
}

/** What stands in for the picture of a role that has none: its initials, in its group's shape. */
export function RoleMark({ name, group }: RoleMarkProps) {
  return (
    <svg viewBox="0 0 48 48" className="role-sheet__picture role-sheet__mark" aria-hidden="true">
      <path d={frames[group % frames.length]} />
      <text x="24" y="24" dy="0.35em" textAnchor="middle">
        {initials(name)}
      </text>
    </svg>
  );
}
