import { Button } from "@hushfire/ui";
import { useEffect, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { fetchAccount } from "../account/api";
import { clearReturnRoom, setReturnRoom } from "../account/returnRoom";
import { SignInHere } from "../account/SignInScreen";
import { usePageTitle } from "../shared/usePageTitle";

interface RoomSignInProps {
  room: string;
  /** What the room's connection has to say. */
  notice: ReactNode;
  /** Whether the game is waiting for this person. */
  wanted: boolean;
  onBack: () => void;
}

/**
 * Signing in or making an account without leaving the room: the connection stays open, so nobody
 * sees them go, and they're told if the game needs them.
 */
export function RoomSignIn({ room, notice, wanted, onBack }: RoomSignInProps) {
  const { t } = useTranslation();
  const { state, signedIn } = useAccount();
  const signedOut = state.status === "signed-out";
  usePageTitle(t("account.signIn.title"));

  useEffect(() => setReturnRoom(room), [room]);

  // An email's link may have signed them in from another tab.
  useEffect(() => {
    if (!signedOut) return;
    let live = true;
    const look = () => {
      if (document.visibilityState === "hidden") return;
      void fetchAccount().then((answer) => {
        if (!live || !answer.ok) return;
        signedIn(answer.value);
        onBack();
      });
    };
    document.addEventListener("visibilitychange", look);
    return () => {
      live = false;
      document.removeEventListener("visibilitychange", look);
    };
  }, [onBack, signedIn, signedOut]);

  return (
    <div className="board">
      <SignInHere onDone={onBack} />
      {notice}
      <p role="status">{t(wanted ? "room.keep.wanted" : "room.keep.goesOn")}</p>
      <div className="board__buttons">
        <Button
          onClick={() => {
            clearReturnRoom();
            onBack();
          }}
        >
          {t("room.keep.back")}
        </Button>
      </div>
    </div>
  );
}
