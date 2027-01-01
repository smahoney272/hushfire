import { useTranslation } from "react-i18next";
import type { PlaceRoles, SpaceRole } from "./generated/protocol";

/** What the built-in roles are called in a space: its own names, or the app's. */
export function useRoleNames({ named }: PlaceRoles) {
  const { t } = useTranslation();
  return (role: SpaceRole) =>
    named.find((own) => own.role === role)?.name ?? t(`spaces.role.${role}`);
}
