import { askServer } from "../../shared/ask";
import type { Base, Recipe, RecipeProblem } from "../generated/maker";

const path = "/api/packs/make";

/** The games new roles can be added to, if the server could say. */
export async function fetchBases(): Promise<Base[] | undefined> {
  const answer = await askServer<Base[], unknown>(path);
  return answer.ok ? answer.value : undefined;
}

/** Has a pack made. Gives its zip, or what's wrong with the recipe, or neither if the server couldn't say. */
export async function makePack(
  recipe: Recipe,
): Promise<{ zip: File } | { problem: RecipeProblem | undefined }> {
  try {
    const response = await fetch(path, {
      method: "POST",
      credentials: "same-origin",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(recipe),
    });
    if (response.ok) {
      const zip = await response.blob();
      return { zip: new File([zip], `${recipe.id}.zip`, { type: "application/zip" }) };
    }
    const refused = response.status === 422;
    return { problem: refused ? ((await response.json()) as RecipeProblem) : undefined };
  } catch {
    // No connection, or something other than the server answered.
    return { problem: undefined };
  }
}
