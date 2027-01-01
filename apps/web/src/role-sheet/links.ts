/**
 * Where a game's role sheet is, such as `/roles/werewolf`, or `/roles/werewolf?without=seer` where a changed
 * setup leaves the seer out.
 */
export function sheetPath(game: string, leftOut: readonly string[] = []): string {
  const path = `/roles/${encodeURIComponent(game)}`;
  return leftOut.length === 0 ? path : `${path}?without=${leftOut.map(encodeURIComponent).join()}`;
}

/** The roles left out, as the sheet's address says. */
export function leftOutInSearch({ without }: Record<string, unknown>): { without?: string } {
  return typeof without === "string" && without !== "" ? { without } : {};
}

/** The role sheet's whole address, for a QR code another phone can open. */
export function sheetAddress(
  game: string,
  leftOut?: readonly string[],
  origin: string = window.location.origin,
): string {
  return new URL(sheetPath(game, leftOut), origin).href;
}
