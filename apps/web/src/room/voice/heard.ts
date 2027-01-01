import type { PersonId, Spoke } from "../generated/protocol";

/** How long it's remembered, in seconds, which is as far back as a report goes. */
const KEPT = 600;

/** Shorter gaps than this in someone's talking, in seconds, are only them taking a breath. */
const BREATH = 2;

/**
 * Whom this device has heard talking lately, and never what they said (ADR 0108). It's kept in memory alone, and goes
 * nowhere unless this person reports someone.
 */
export class HeardLately {
  #talking = new Set<PersonId>();
  #stretches: { person: PersonId; from: number; to?: number }[] = [];
  readonly #now: () => number;

  constructor(now: () => number = () => Date.now() / 1000) {
    this.#now = now;
  }

  /** Notes who can be heard talking now. */
  readonly talking = (people: readonly PersonId[]) => {
    const now = this.#now();
    const talking = new Set(people);
    for (const stretch of this.#stretches) {
      if (stretch.to === undefined && !talking.has(stretch.person)) stretch.to = now;
    }
    this.#stretches = this.#stretches.filter(({ to }) => to === undefined || to > now - KEPT);
    for (const person of talking) {
      if (this.#talking.has(person)) continue;
      const last = this.#stretches.findLast((stretch) => stretch.person === person);
      if (last?.to !== undefined && now - last.to < BREATH) delete last.to;
      else this.#stretches.push({ person, from: now });
    }
    this.#talking = talking;
  };

  /** All of it, in seconds before now. */
  readonly recent = (): Spoke[] => {
    const now = this.#now();
    const ago = (at: number) => Math.min(KEPT, Math.max(0, Math.round(now - at)));
    return this.#stretches
      .filter(({ to }) => to === undefined || to > now - KEPT)
      .map(({ person, from, to = now }) => ({ person, from: ago(from), to: ago(to) }));
  };
}
