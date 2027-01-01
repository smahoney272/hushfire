import type { NightSlot, RoleSheet } from "@hushfire/engine/board";

/** A sheet for a changed setup: without the roles that are never dealt, or the times only they'd wake. */
export function leaveOut(sheet: RoleSheet, leftOut: readonly string[]): RoleSheet {
  if (leftOut.length === 0) return sheet;
  const stays = (role: string) => !leftOut.includes(role);
  const slots = (all: NightSlot[]) =>
    all.flatMap((slot) => {
      const roles = slot.roles.filter(stays);
      return roles.length > 0 || slot.roles.length === 0 ? [{ ...slot, roles }] : [];
    });
  const { nights, groups, dropIns } = sheet;
  return {
    ...sheet,
    groups: groups
      .map((group) => ({ ...group, roles: group.roles.filter(stays) }))
      .filter(({ roles }) => roles.length > 0),
    ...(dropIns ? { dropIns: dropIns.filter(stays) } : {}),
    ...(nights ? { nights: { first: slots(nights.first), later: slots(nights.later) } } : {}),
  };
}
