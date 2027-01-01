import type { NewRole, Recipe } from "../generated/maker";

/** Where this device keeps the packs someone is making. */
export const draftsKey = "hushfire.maker.v1";

/** A few letters nobody chose, so that two packs with the same name aren't taken for one. */
const unlike = () => crypto.randomUUID().slice(0, 8);

export const newRole = (team: string): NewRole => ({
  id: `role-${unlike()}`,
  name: "",
  card: "",
  team,
  always: true,
  asks: null,
  abilities: [],
});

export const newRecipe = (base: string, team: string): Recipe => ({
  id: `made-${unlike()}`,
  name: "",
  base,
  release: 1,
  rating: "everyone",
  roles: [newRole(team)],
});

const isRecipe = (value: unknown): value is Recipe => {
  const { id, name, base, roles } = (value ?? {}) as Partial<Record<keyof Recipe, unknown>>;
  return [id, name, base].every((part) => typeof part === "string") && Array.isArray(roles);
};

/** The ones on this device, the last changed first. Anything that can't be read is left out. */
export function readDrafts(): Recipe[] {
  try {
    const found: unknown = JSON.parse(localStorage.getItem(draftsKey) ?? "[]");
    return Array.isArray(found) ? found.filter(isRecipe) : [];
  } catch {
    return [];
  }
}

function write(drafts: Recipe[]) {
  try {
    localStorage.setItem(draftsKey, JSON.stringify(drafts));
    return true;
  } catch {
    return false;
  }
}

/** Keeps one as it is now. Returns whether there was room. */
export const keepDraft = (draft: Recipe) =>
  write([draft, ...readDrafts().filter(({ id }) => id !== draft.id)]);

export const dropDraft = (gone: string) => write(readDrafts().filter(({ id }) => id !== gone));
