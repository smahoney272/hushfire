import { PHONE_USES, type Aid, type SeatId } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { Cover, useCover } from "../../shared/Cover";
import { instance } from "../../instance";
import { QrCode } from "../../role-sheet/QrCode";
import { AgeScreen } from "../../account/AgeScreen";
import type { JoinError, LobbyPerson, PersonId } from "../../room/generated/protocol";
import { AidChoice } from "../../room/AidChoice";
import { Invite } from "../../room/LobbyScreen";
import type { Phones } from "../storage";
import type { Playing } from "../useInPersonGame";
import { openPhones } from "./api";
import { PhoneUses } from "./PhoneUses";
import type { usePhones } from "./usePhones";

interface PhonesPanelProps {
  game: Playing;
  /** The room phones reach the game through, once there is one. */
  relayed: ReturnType<typeof usePhones>;
  setPhones: (phones: Phones | undefined) => void;
}

/**
 * Players' phones, for the Narrator (ADR 0037): opening a room they join by link, the backup
 * code, and who holds which seat. Only where the instance has rooms on.
 */
export function PhonesPanel(props: PhonesPanelProps) {
  const { t } = useTranslation();
  if (instance.rooms.online === "off") return null;
  return (
    <section aria-labelledby="phones-title" className="board__section">
      <h2 id="phones-title" className="hf-heading">
        {t("inPerson.phones.title")}
      </h2>
      {props.game.phones ? (
        <Relayed {...props} phones={props.game.phones} />
      ) : (
        <Opening game={props.game} setPhones={props.setPhones} />
      )}
    </section>
  );
}

/** Before there's a room: what it's for, then the age screen, then it opens. */
function Opening({ game, setPhones }: Pick<PhonesPanelProps, "game" | "setPhones">) {
  const { t } = useTranslation();
  const [step, setStep] = useState<"ask" | "age" | "opening">("ask");
  const [refused, setRefused] = useState<JoinError>();
  const [uses, setUses] = useState(PHONE_USES);
  const [without, setWithout] = useState<Aid[]>([]);
  if (step === "ask") {
    return (
      <>
        <p>{t("inPerson.phones.lead")}</p>
        <PhoneUses uses={uses} onChange={setUses} />
        <AidChoice without={without} onChange={setWithout} />
        <div className="board__buttons">
          <Button onClick={() => setStep("age")}>{t("inPerson.phones.open")}</Button>
        </div>
      </>
    );
  }
  return (
    <AgeScreen
      title={t("inPerson.phones.ageTitle")}
      problem={refused === "bad-date"}
      onAnswer={(born) => {
        setStep("opening");
        void openPhones(game.shown, t("inPerson.phones.narratorName"), born, without).then(
          (opened) => {
            if ("phones" in opened) {
              setPhones({ ...opened.phones, uses });
            } else {
              setRefused(opened.refused);
              setStep("age");
            }
          },
        );
      }}
    >
      {refused && refused !== "bad-date" ? (
        <p role="alert" className="board__problem">
          {t(`room.refused.${refused}`)}
        </p>
      ) : null}
      {step === "opening" ? <p role="status">{t("room.connecting")}</p> : null}
    </AgeScreen>
  );
}

/** The room is open: its link, the backup code, and the seats. */
function Relayed({ game, relayed, setPhones, phones }: PhonesPanelProps & { phones: Phones }) {
  const { t } = useTranslation();
  const { connection, state } = relayed;
  const { room } = state;
  const cover = useCover();
  const address = `${window.location.origin}/online/${phones.room}`;
  const seats = game.shown.update.view.table.seats.map(({ seat }) => ({
    seat,
    name: game.names[seat] || t("table.seatNumber", { n: seat + 1 }),
  }));
  const holders = room.table?.room.people ?? [];
  const status = room.closed
    ? t(`room.closed.${room.closed}`)
    : room.link === "open"
      ? t("inPerson.phones.connected")
      : t("inPerson.phones.offline");

  return (
    <>
      <p role="status" className={room.link === "open" ? undefined : "board__problem"}>
        {status}
      </p>
      <Invite room={phones.room} />
      <Cover what={t("streaming.what.phones")} cover={cover}>
        <QrCode value={address} label={t("inPerson.phones.qr", { address })} />
        <BackupCode code={phones.code} backedUp={state.backedUp} />
      </Cover>
      <PhoneUses
        uses={phones.uses ?? PHONE_USES}
        onChange={(uses) => setPhones({ ...phones, uses })}
      />
      {room.link === "open" && connection ? (
        <>
          <Waiting
            waiting={room.waiting ?? []}
            seats={seats}
            onGive={(person, seat) => connection.give(person, seat)}
          />
          {holders.length > 0 ? (
            <ul aria-label={t("inPerson.phones.seated")}>
              {holders.map((held) => (
                <li key={held.seat} className="board__fix">
                  {t(held.connected ? "inPerson.phones.holds" : "inPerson.phones.holdsAway", {
                    name: held.name,
                    seat: seats.find((s) => s.seat === held.seat)?.name ?? "",
                  })}
                </li>
              ))}
            </ul>
          ) : null}
        </>
      ) : null}
      <div className="board__buttons">
        <Button
          onClick={() => {
            connection?.ask("close");
            setPhones(undefined);
          }}
        >
          {t("inPerson.phones.stop")}
        </Button>
      </div>
    </>
  );
}

/** The backup code, to write down: with it, the game can carry on from another device. */
function BackupCode({ code, backedUp }: { code: string; backedUp: boolean | undefined }) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <div className="board__field">
      <p id={id}>{t("inPerson.phones.codeLead")}</p>
      <p aria-describedby={id}>
        <code className="phones__code">{code}</code>
      </p>
      {backedUp === undefined ? null : (
        <p role="status" className={backedUp ? "hf-small board__muted" : "board__problem"}>
          {t(backedUp ? "inPerson.phones.backedUp" : "inPerson.phones.notBackedUp")}
        </p>
      )}
    </div>
  );
}

interface WaitingProps {
  waiting: LobbyPerson[];
  seats: { seat: SeatId; name: string }[];
  onGive: (person: PersonId, seat: SeatId) => void;
}

/** Who has joined on a phone and is waiting: each is given a seat of the game on this device. */
function Waiting({ waiting, seats, onGive }: WaitingProps) {
  const { t } = useTranslation();
  if (waiting.length === 0) return <p>{t("inPerson.phones.nobodyWaiting")}</p>;
  return (
    <ul className="room__waiting" aria-label={t("room.waiting.title")}>
      {waiting.map((person) => (
        <WaitingPerson key={person.id} person={person} seats={seats} onGive={onGive} />
      ))}
    </ul>
  );
}

function WaitingPerson({
  person,
  seats,
  onGive,
}: Omit<WaitingProps, "waiting"> & { person: LobbyPerson }) {
  const { t } = useTranslation();
  const id = useId();
  // The seat whose name matches theirs, if the Narrator typed the same one.
  const same = seats.find((s) => s.name.toLowerCase() === person.name.toLowerCase());
  const [seat, setSeat] = useState(String(same?.seat ?? seats[0]?.seat ?? ""));
  return (
    <li className="board__fix">
      <div className="board__field">
        <label htmlFor={id}>{t("inPerson.phones.whichSeat", { name: person.name })}</label>
        <select id={id} value={seat} onChange={(event) => setSeat(event.target.value)}>
          {seats.map((s) => (
            <option key={s.seat} value={String(s.seat)}>
              {s.name}
            </option>
          ))}
        </select>
      </div>
      <Button variant="primary" onClick={() => onGive(person.id, Number(seat))}>
        {t("inPerson.phones.give", { name: person.name })}
      </Button>
    </li>
  );
}
