import type { Caption, PersonId, Voice } from "../generated/protocol";

/** How long a caption is kept on this device, in milliseconds, which is as far back as a report goes. */
const KEPT = 600_000;

/** The most that are kept, and shown with a report. */
const MOST = 200;
export const MOST_SHOWN = 30;

/** A caption this device was sent, and who said it. */
export interface Captioned extends Caption {
  name: string;
  seat?: number | undefined;
  /** When it came, on this device's clock. */
  came: number;
}

/** Takes in a caption. More of a phrase takes the place of what there was. It's kept in memory alone. */
export function hearCaption(
  before: readonly Captioned[],
  caption: Caption,
  people: Voice["people"],
  now = Date.now(),
): Captioned[] {
  const who = people.find(({ id }) => id === caption.person);
  const next = { ...caption, name: who?.name ?? "", seat: who?.seat, came: now };
  const at = before.findIndex((c) => isSame(c, caption) && !c.proof);
  const kept = at < 0 ? [...before, next] : before.map((c, i) => (i === at ? next : c));
  return kept.filter(({ came }) => came > now - KEPT).slice(-MOST);
}

const isSame = (one: Caption, other: Caption) =>
  one.person === other.person && one.phrase === other.phrase;

/** Those of one person's captions that can go with a report, latest last. */
export const captionsOf = (
  captions: readonly Captioned[] | undefined,
  about: { person: PersonId } | { seat: number },
): Captioned[] =>
  (captions ?? [])
    .filter(
      (c) =>
        c.proof !== undefined &&
        ("person" in about ? c.person === about.person : c.seat === about.seat),
    )
    .slice(-MOST_SHOWN);
