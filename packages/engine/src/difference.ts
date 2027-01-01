/** Where two texts first differ, with a little of each around it. `null` when they're the same. */
export function difference(a: string, b: string, around = 60): { a: string; b: string } | null {
  if (a === b) return null;
  let at = 0;
  while (at < a.length && a[at] === b[at]) at += 1;
  const part = (text: string) => text.slice(Math.max(0, at - around), at + around);
  return { a: part(a), b: part(b) };
}
