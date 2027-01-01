import type { SpaceRole } from "./generated/protocol";

/** The roles every space has, those who can do the most first. */
export const spaceRoles: readonly SpaceRole[] = [
  "owner",
  "admin",
  "moderator",
  "trusted-narrator",
  "narrator",
];
