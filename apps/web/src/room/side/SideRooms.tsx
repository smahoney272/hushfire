import { Button } from "@hushfire/ui";
import { useCallback, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useList } from "../../shared/formats";
import type { SeatId, SideAsk, SideRoom, SideRooms as Side } from "../generated/protocol";
import { Knocks } from "./Knocks";
import { PrivateTalkRules } from "./PrivateTalkRules";
import { Refusing } from "./Refusing";
import { SideNewsLog } from "./SideNewsLog";
import { TalkPrivately } from "./TalkPrivately";
import { Talked } from "./Talked";
import { useWayBack } from "./useWayBack";
import "./side.css";

interface SideRoomsProps {
  side: Side;
  /** Whether this person runs the game, so they can send everyone back. */
  narrator: boolean;
  seatName: (seat: SeatId) => string;
  offline: boolean;
  go: (ask: SideAsk) => void;
}

const doors = ["open", "knock", "closed"] as const;

/** The side rooms: who's in each, the way in and out, and starting one (ADR 0091). */
export function SideRooms({ side, narrator, seatName, offline, go }: SideRoomsProps) {
  const { t } = useTranslation();
  const list = useList();
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const namesOf = useCallback((seats: SeatId[]) => list(seats.map(seatName)), [list, seatName]);
  // What's pressed often goes with what it did, and focus mustn't go with it.
  const act = (ask: SideAsk) => {
    go(ask);
    heading.current?.focus();
  };
  const read = side.limits?.narrator_reads === true;
  const lead = narrator
    ? read
      ? "side.leadNarratorReads"
      : "side.leadNarrator"
    : read
      ? "side.leadRead"
      : "side.lead";
  const own = side.rooms.find(({ you }) => you === "inside");
  useWayBack(own ? () => act("leave") : undefined);
  const spent = side.left === 0;
  const outside = side.others.filter((seat) => !own?.seats.includes(seat));
  const free = outside.filter((seat) => !own?.asked?.includes(seat));
  return (
    <section className="side" aria-labelledby={id}>
      <h3 id={id} ref={heading} className="hf-subheading" tabIndex={-1}>
        {t("side.title")}
      </h3>
      <p className="hf-small board__muted">{t(lead)}</p>
      {side.limits ? <PrivateTalkRules talk={side.limits} /> : null}
      {side.left === undefined ? null : <p>{t("side.left", { count: side.left })}</p>}
      {side.closing ? (
        <p>
          <strong>{t("side.news.closing")}</strong>
        </p>
      ) : null}
      {side.rooms.length === 0 ? <p>{t("side.none")}</p> : null}
      <ul className="side__rooms">
        {side.rooms.map((room) => (
          <li key={room.number} className="side__room" data-you={room.you}>
            <p>
              <strong>{t("side.room", { room: room.number })}</strong>{" "}
              {t("side.who", { names: namesOf(room.seats) })}{" "}
              <span className="board__muted">{t(`side.door.${room.door}`)}</span>
            </p>
            {room.you === "inside" ? null : (
              <Outside room={room} narrator={narrator} spent={spent} go={act} />
            )}
            {narrator ? (
              <MovePlayers
                room={room}
                free={side.closing ? [] : (side.free ?? [])}
                seatName={seatName}
                go={act}
              />
            ) : null}
            {room === own ? (
              <Inside room={own} namesOf={namesOf} seatName={seatName} go={act} />
            ) : null}
          </li>
        ))}
      </ul>
      {narrator && side.rooms.length > 0 ? (
        <Button onClick={() => act(side.closing ? { close: {} } : "call-back")}>
          {t(side.closing ? "side.closeAll" : "side.callBack")}
        </Button>
      ) : null}
      {own && free.length > 0 ? (
        <TalkPrivately
          key="ask"
          title={t("side.askMore")}
          send={t("side.ask")}
          choices={free}
          seatName={seatName}
          offline={offline}
          onSend={(seats) => seats.forEach((seat) => act({ ask: { seat } }))}
        />
      ) : null}
      {side.others.length > 0 && !side.closing && !spent ? (
        <TalkPrivately
          key="start"
          title={t(own ? "side.startAnother" : "side.start")}
          send={t("side.ask")}
          choices={side.others}
          seatName={seatName}
          offline={offline}
          onSend={(seats) => act({ start: { with: seats } })}
        />
      ) : null}
      <Talked talked={side.talked ?? []} namesOf={namesOf} />
      {side.others.length > 0 ? (
        <Refusing
          title={t("side.refuse.title")}
          help={t("side.refuse.help")}
          others={side.others}
          refusing={side.refusing ?? []}
          seatName={seatName}
          offline={offline}
          go={go}
        />
      ) : null}
      <SideNewsLog side={side} namesOf={namesOf} />
    </section>
  );
}

interface RoomProps {
  room: SideRoom;
  go: (ask: SideAsk) => void;
}

/** What someone who isn't in a room can do about it. */
function Outside({
  room,
  narrator,
  spent,
  go,
}: RoomProps & {
  narrator: boolean;
  /** Whether they can't go into another today. */ spent: boolean;
}) {
  const { t } = useTranslation();
  const { number, door, you } = room;
  if (narrator)
    return (
      <Button onClick={() => go({ close: { room: number } })}>
        {t("side.close", { room: number })}
      </Button>
    );
  if (spent) return null;
  const knocking = you === "knocked" || you === "waiting";
  const enter = you === "asked" || door === "open";
  const mayKnock = door === "knock" && !knocking && you !== "turned-away";
  return (
    <>
      {you && you !== "inside" ? <p>{t(`side.you.${you}`)}</p> : null}
      <div className="board__buttons">
        {enter || mayKnock ? (
          <Button
            variant={you === "asked" ? "primary" : "secondary"}
            onClick={() => go({ enter: { room: number } })}
          >
            {t(enter ? "side.enter" : "side.knock", { room: number })}
          </Button>
        ) : null}
        {you === "asked" || knocking ? (
          <Button onClick={() => go({ decline: { room: number } })}>
            {t(knocking ? "side.stopKnocking" : "side.decline", { room: number })}
          </Button>
        ) : null}
      </div>
    </>
  );
}

/** Sends one player back to the others, or has one asked in. */
function MovePlayers({
  room,
  free,
  seatName,
  go,
}: RoomProps & {
  /** Who could go into one. */ free: SeatId[];
  seatName: (seat: SeatId) => string;
}) {
  const { t } = useTranslation();
  const id = useId();
  const outside = free.filter((seat) => !room.seats.includes(seat));
  const [chosen, setChosen] = useState<SeatId>();
  const whom = outside.find((seat) => seat === chosen) ?? outside[0];
  return (
    <>
      <div className="board__buttons">
        {room.seats.map((seat) => (
          <Button key={seat} onClick={() => go({ "send-back": { seat } })}>
            {t("side.sendBack", { name: seatName(seat) })}
          </Button>
        ))}
      </div>
      {whom === undefined ? null : (
        <div className="board__field">
          <label htmlFor={id}>{t("side.askInto", { room: room.number })}</label>
          <select
            id={id}
            value={whom}
            aria-describedby={`${id}-help`}
            onChange={(event) => setChosen(Number(event.target.value))}
          >
            {outside.map((seat) => (
              <option key={seat} value={seat}>
                {seatName(seat)}
              </option>
            ))}
          </select>
          <Button onClick={() => go({ "ask-into": { room: room.number, seat: whom } })}>
            {t("side.askIn", { name: seatName(whom) })}
          </Button>
          <p id={`${id}-help`} className="hf-small board__muted">
            {t("side.askIntoHelp")}
          </p>
        </div>
      )}
    </>
  );
}

/** What someone who's in a room can do about it. */
function Inside({
  room,
  namesOf,
  seatName,
  go,
}: RoomProps & { namesOf: (seats: SeatId[]) => string; seatName: (seat: SeatId) => string }) {
  const { t } = useTranslation();
  const id = useId();
  const { seats, door, ending = false, asked = [] } = room;
  const first = seats[0];
  return (
    <>
      <p>{t("side.you.inside")}</p>
      {ending ? (
        <p>
          <strong>{t("side.news.ending")}</strong>
        </p>
      ) : null}
      {asked.length > 0 ? <p>{t("side.asked", { names: namesOf(asked) })}</p> : null}
      <Knocks room={room} seatName={seatName} go={go} />
      <fieldset className="side__door" aria-describedby={`${id}-door`}>
        <legend>{t("side.door.title")}</legend>
        {doors.map((each) => (
          <Button
            key={each}
            aria-pressed={door === each}
            onClick={() => go({ "set-door": { door: each } })}
          >
            {t(`side.door.choose.${each}`)}
          </Button>
        ))}
        <p id={`${id}-door`} className="hf-small board__muted">
          {first === undefined ? null : t("side.door.whose", { name: seatName(first) })}
        </p>
      </fieldset>
      <Button aria-keyshortcuts="Alt+Q" aria-describedby={`${id}-key`} onClick={() => go("leave")}>
        {t("side.leave")}
      </Button>
      <p id={`${id}-key`} className="hf-small board__muted">
        {t("side.leaveKey")}
      </p>
    </>
  );
}
