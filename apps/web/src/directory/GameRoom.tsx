import { Link, useNavigate } from "@tanstack/react-router";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccountRooms } from "../account/useAccountRooms";
import { useOffered } from "../account/useOffered";
import { IntroductionForm } from "../room/IntroductionForm";
import { rememberRoom } from "../room/keys";
import type { JoinError } from "../room/generated/protocol";
import { enterGame } from "./api";
import type { ListingView } from "./generated/protocol";
import { useListingWords } from "./words";

/** How long before the start its room can be opened, in seconds. The server decides. */
const EARLY = 15 * 60;
/** How often to look whether it's open, in milliseconds. */
const EVERY = 20_000;

interface GameRoomProps {
  /** A game played online, which whoever's looking runs, has a chair in or stands by for. */
  listing: ListingView;
  /** Fetches it again, in case its room has opened. */
  onLook: () => void;
}

/** The way into a listed game's room, and for whoever runs the game, the way to open it. */
export function GameRoom({ listing, onLook }: GameRoomProps) {
  const { t } = useTranslation();
  const words = useListingWords();
  const id = useId();
  const navigate = useNavigate();
  const offered = useOffered("room");
  const { rooms } = useAccountRooms();
  const { mine, room, by, starts_at } = listing;
  const opens = starts_at - EARLY;
  const [now, setNow] = useState(() => Date.now() / 1000);
  const [problem, setProblem] = useState<"shut" | "early">();
  const inIt = room !== null && (rooms?.some((r) => r.room === room) ?? false);

  useEffect(() => {
    if (room !== null) return;
    const timer = setInterval(() => {
      const time = Date.now() / 1000;
      setNow(time);
      // Nothing can have changed until it can be opened.
      if (time >= opens) onLook();
    }, EVERY);
    return () => clearInterval(timer);
  }, [room, opens, onLook]);

  const refused = (reason: JoinError) => {
    if (reason === "already-here") {
      if (room !== null) void navigate({ to: "/online/$room", params: { room } });
      else onLook();
    } else if (reason === "audience" || reason === "no-seat" || reason === "not-found") {
      // Someone there and they are kept apart, or their chair was taken back. Which isn't said.
      setProblem("shut");
      onLook();
    } else if (reason === "not-yet") setProblem("early");
    else return false;
    return true;
  };
  const ready = room !== null || (mine && now >= opens);
  const state = room !== null ? "open" : mine ? (ready ? "ready" : "early") : "wait";
  return (
    <section className="spaces__part directory__take" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-heading">
        {t("directory.room.title")}
      </h2>
      {/* Always there, so a screen reader says when it opens, and nothing in it counts down. */}
      <p role="status">
        {t(`directory.room.now.${state}`, { name: by, when: words.at(opens, now) })}
      </p>
      {problem ? (
        <p role="alert" className="board__problem">
          {t(`directory.room.${problem}`)}
        </p>
      ) : null}
      {inIt ? (
        <div className="board__buttons">
          <Link to="/online/$room" params={{ room }} className="hf-button hf-button--primary">
            {t("directory.room.back")}
          </Link>
        </div>
      ) : ready ? (
        <IntroductionForm
          go={t(room === null ? "directory.room.go.open" : "directory.room.go.enter")}
          called={mine ? by : (listing.called ?? undefined)}
          offered={offered}
          send={(who) => {
            setProblem(undefined);
            return enterGame(listing.id, who);
          }}
          onRefused={refused}
          onJoined={(joined, name) => {
            rememberRoom({ ...joined, name });
            void navigate({ to: "/online/$room", params: { room: joined.room } });
          }}
        />
      ) : null}
    </section>
  );
}
