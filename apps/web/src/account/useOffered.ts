import { useAccount } from "./AccountProvider";

/** What someone's profile starts a form with. */
export interface Offered {
  name?: string | undefined;
  pronouns?: string | undefined;
}

/**
 * What a form in a space, or in a room that isn't known to be in one, starts with. Pronouns come only where
 * the profile says the people there may see them.
 */
export function useOffered(where: "space" | "room"): Offered {
  const { state } = useAccount();
  if (state.status !== "signed-in") return {};
  const { name, pronouns, pronouns_for: whom } = state.account.profile;
  const shares = whom === "everyone" || (where === "space" && whom === "spaces");
  return { name: name ?? undefined, pronouns: (shares && pronouns) || undefined };
}
