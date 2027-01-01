import { Button, useAnnounce } from "@hushfire/ui";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccount } from "../account/AccountProvider";
import { keepSeat } from "../account/api";
import type { AccountRoom } from "../account/generated/protocol";
import { problemOf, type Problem } from "../account/problem";
import { ProblemText } from "../account/ProblemText";
import { clearReturnRoom, returnRoom } from "../account/returnRoom";

interface KeepSeatProps {
  room: string;
  /** This device's key. Without one, it's here because the account already is. */
  secret: string | undefined;
  /** What they're called in the room. */
  name: string;
  /** The rooms the account is in, once that's known. */
  rooms: AccountRoom[] | undefined;
  onKept: (room: AccountRoom) => void;
  onSignIn: () => void;
}

/**
 * Keeping a place in the room with an account, so any device signed in to it can take it (ADR
 * 0026). Someone who went to sign in from here gets it at once; anyone else already signed in is
 * asked.
 */
export function KeepSeat({ room, secret, name, rooms, onKept, onSignIn }: KeepSeatProps) {
  const { t } = useTranslation();
  const { state } = useAccount();
  const announce = useAnnounce();
  const id = useId();
  const title = useRef<HTMLHeadingElement>(null);
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busy, setBusy] = useState(false);

  const kept =
    secret === undefined || (rooms?.some((r) => r.room === room && r.name === name) ?? false);

  const keep = useCallback(async () => {
    if (secret === undefined) return;
    setBusy(true);
    const answer = await keepSeat(room, secret);
    setBusy(false);
    if (!answer.ok) {
      setProblem(problemOf(answer));
      return;
    }
    setProblem(null);
    onKept({ room, name });
    announce(t("room.keep.kept"));
    // The button they pressed is gone.
    title.current?.focus();
  }, [announce, name, onKept, room, secret, t]);

  // They went to sign in to keep this place, so there's nothing more to ask.
  useEffect(() => {
    if (rooms === undefined || returnRoom() !== room) return;
    clearReturnRoom();
    // eslint-disable-next-line react-hooks/set-state-in-effect -- it says it's busy, once
    if (!kept) void keep();
  }, [keep, kept, room, rooms]);

  if (state.status === "off" || state.status === "loading") return null;
  const signedIn = state.status === "signed-in";
  if (signedIn && rooms === undefined) return null;
  return (
    <section className="board__section room__keep" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} ref={title} tabIndex={-1} className="hf-subheading">
        {t("room.keep.title")}
      </h2>
      {signedIn && kept ? (
        <p>{t("room.keep.kept")}</p>
      ) : (
        <>
          <p>{t(signedIn ? "room.keep.offer" : "room.keep.lead")}</p>
          <ProblemText id={`${id}-problem`} problem={problem} />
          <div className="board__buttons">
            {signedIn ? (
              <Button disabled={busy} onClick={() => void keep()}>
                {t("room.keep.go")}
              </Button>
            ) : (
              <Button onClick={onSignIn}>{t("room.keep.signIn")}</Button>
            )}
          </div>
        </>
      )}
    </section>
  );
}
