import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";

/** Says to someone signed in, before they come into a room, that they'll be there as their account. */
export function AsYourAccount() {
  const { t } = useTranslation();
  const { state } = useAccount();
  return state.status === "signed-in" ? <p>{t("room.form.signedIn")}</p> : null;
}
