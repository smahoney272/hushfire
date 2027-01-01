import { Button, useAnnounce } from "@hushfire/ui";
import { useEffect, useId, useMemo } from "react";
import { useTranslation } from "react-i18next";
import { useChannelName } from "../../board/useChannelName";
import { useTableWords } from "../../board/words";
import { useMotionLevel } from "../../settings/SettingsProvider";
import type { SeatFilms } from "../../table/seated";
import { channelKey } from "../chat/chat";
import type { RoomConnection, RoomState } from "../connection";
import type { PersonId, Reported, Voice, VoiceMay } from "../generated/protocol";
import { CamerasPart } from "./CamerasPart";
import { CaptionsPart } from "./CaptionsPart";
import { useVoiceChoices } from "./choices";
import { Cover, useCover } from "../../shared/Cover";
import { HoldToTalk } from "./HoldToTalk";
import { InVoice } from "./InVoice";
import { MicrophoneTest } from "./MicrophoneTest";
import { useSeatFilms } from "./useSeatFilms";
import { useVoice } from "./useVoice";
import { VoiceSettings } from "./VoiceSettings";
import "./voice.css";
import { useList } from "../../shared/formats";

interface VoicePanelProps {
  /** The end of the room's link, to keep how loud each person is. */
  room: string;
  connection: RoomConnection;
  state: RoomState;
  voice: Voice;
  /** Whether this person runs the game, so they choose where they talk. */
  narrator: boolean;
  /** Whether they lead the room, so they choose the rules for its voice. */
  leads: boolean;
  /** Who sits where, by seat number. */
  names: string[];
  /** The game being played, for its channels' names. */
  game: string | undefined;
  /** Starts a report about someone. */
  onReport: (about: Reported) => void;
  /** Takes the cameras to show in people's seats. */
  onFilms: (films: SeatFilms) => void;
}

/** A room's voice: who's in it, joining and leaving, and who can hear this person now. */
export function VoicePanel(props: VoicePanelProps) {
  const { room, connection, state, voice, narrator, leads, names, game, onReport, onFilms } = props;
  const { t } = useTranslation();
  const id = useId();
  const announce = useAnnounce();
  const words = useTableWords(names, game);
  const nameOf = useChannelName(words, narrator);
  const { choices, levels, choose, setLevels } = useVoiceChoices(room);
  const { rules, may, limits = [] } = voice;
  const hold = choices.hold || rules.hold;
  const chosen = useMemo(() => ({ ...choices, hold }), [choices, hold]);
  const own = useVoice(connection, state, chosen, levels);
  const { at, problem, muted, silent, talking, join, leave, mute, holding } = own;
  const { people, route } = voice;
  const you = state.narrators?.you;
  const moves = useMotionLevel() === "full";
  const inSeats = choices.seats ?? moves;
  useSeatFilms({ voice, you, own, hidden: levels.hidden, shown: inSeats, onFilms });

  const side = state.chat?.channels.find(({ read_by }) => read_by === "side-room")?.channel.id;
  const listening =
    route?.channel?.line !== undefined && route.channel.id === side ? route.channel : undefined;
  let place = t("voice.place.off");
  if (silent) place = t("voice.silent.now");
  else if (may === "listen" && route?.mic === "off") place = t("voice.onlyListen");
  else if (route?.text_only && route.channel) {
    place = t("voice.place.text", { channel: nameOf(route.channel) });
  } else if (route?.mic === "square") place = t("voice.place.square");
  else if (route?.mic === "private" && route.channel) {
    place = t("voice.place.private", { channel: nameOf(route.channel) });
  } else if (narrator && listening) place = t("voice.listening");
  // Who can hear them changes without them doing anything, so it's said as well as shown.
  const inVoice = at === "in";
  useEffect(() => {
    if (inVoice) announce(place);
  }, [announce, inVoice, place]);

  const somewhere = state.chat?.channels.filter(
    ({ channel, write, on, read_by }) =>
      write && on !== false && channel.id !== undefined && read_by !== "everyone",
  );
  // A setup can have the Narrator hear private talk, which everyone was told before the game.
  const overhears = state.side?.limits?.narrator_reads === true;
  const rooms = state.chat?.channels.find(
    ({ on, read_by }) => read_by === "side-room" && on !== false,
  );
  const talks = (overhears && state.side?.rooms.filter(({ seats }) => seats.length > 1)) || [];
  const listenTo = talks.flatMap(({ number, seats }) => {
    const [seat] = seats;
    return rooms && seat !== undefined
      ? [{ number, seats, channel: { ...rooms.channel, line: seat } }]
      : [];
  });
  const out = limits.filter((limit) => limit.may === "nothing");
  const runs = (id: PersonId) =>
    state.narrators?.people.some((person) => person.id === id) ?? false;
  const allow = (person: PersonId, to: VoiceMay) =>
    connection.voice({ let: { about: { person }, may: to } });
  // Whoever they chose to listen to may not be the first in the side room any more.
  const { not_in_square, not_in_side_rooms, paused_for_private_talk } = voice.setup ?? {};
  const anywhere =
    (rules.cameras && !not_in_square) || (rules.side_cameras === true && !not_in_side_rooms);
  const signers = voice.cameras?.signs ?? [];
  const letSign = (id: PersonId) =>
    voice.cameras && (narrator || leads)
      ? {
          now: signers.includes(id),
          change: (on: boolean) => connection.voice({ sign: { about: { person: id }, on } }),
        }
      : undefined;
  // Where they're talking says which team they're on.
  const where = useCover();
  const heardRoom =
    listening && listenTo.find(({ seats }) => seats.some((seat) => seat === listening.line));
  const whereabouts = heardRoom ? heardRoom.channel : route?.channel;
  const list = useList();
  const places = [
    ...(somewhere ?? []).map(({ channel }) => ({ channel, name: nameOf(channel) })),
    ...listenTo.map(({ channel, seats }) => ({
      channel,
      name: t("voice.listenTo", { names: list(seats.map((seat) => names[seat] ?? "")) }),
    })),
  ];
  const here = whereabouts ? channelKey(whereabouts) : "";
  return (
    <>
      <section className="board__section voice" aria-labelledby={`${id}-title`}>
        <h2 id={`${id}-title`} className="hf-subheading">
          {t("voice.title")}
        </h2>
        <p>{t("voice.lead")}</p>
        {rules.hold ? <p>{t("voice.held")}</p> : null}
        {people.length > 0 ? (
          <ul className="room__people" aria-label={t("voice.people")}>
            {people.map((person) => (
              <InVoice
                key={person.id}
                person={person}
                you={person.id === state.narrators?.you}
                talking={!where.covered && talking.includes(person.id)}
                listening={inVoice}
                levels={levels}
                onLevels={setLevels}
                onReport={onReport}
                signs={letSign(person.id)}
                may={
                  narrator && !runs(person.id)
                    ? {
                        now: limits.find((limit) => limit.person === person.id)?.may ?? "talk",
                        change: (to) => allow(person.id, to),
                      }
                    : undefined
                }
              />
            ))}
          </ul>
        ) : (
          <p>{t("voice.nobody")}</p>
        )}
        <div role="status">
          {at === "coming" ? <p>{t("voice.coming")}</p> : null}
          {problem ? <p className="board__problem">{t(`voice.problem.${problem}`)}</p> : null}
        </div>
        {out.length > 0 ? (
          <>
            <h3 className="hf-subheading">{t("voice.keptOut")}</h3>
            <ul className="room__people" aria-label={t("voice.keptOut")}>
              {out.map(({ person, name }) => (
                <li key={person}>
                  <span>{name}</span>
                  <Button onClick={() => allow(person, "talk")}>
                    {t("voice.letBack", { name })}
                  </Button>
                </li>
              ))}
            </ul>
          </>
        ) : null}
        {leads ? (
          <label className="board__check">
            <input
              type="checkbox"
              checked={rules.hold}
              onChange={(event) =>
                connection.voice({ "set-rules": { ...rules, hold: event.target.checked } })
              }
            />
            {t("voice.rules.hold")}
          </label>
        ) : null}
        {leads && voice.cameras && !not_in_square ? (
          <label className="board__check">
            <input
              type="checkbox"
              checked={rules.cameras}
              onChange={(event) =>
                connection.voice({ "set-rules": { ...rules, cameras: event.target.checked } })
              }
            />
            {t("voice.rules.cameras")}
          </label>
        ) : null}
        {leads && voice.cameras && !not_in_side_rooms ? (
          <label className="board__check">
            <input
              type="checkbox"
              checked={rules.side_cameras === true}
              onChange={(event) =>
                connection.voice({ "set-rules": { ...rules, side_cameras: event.target.checked } })
              }
            />
            {t("voice.rules.sideCameras")}
          </label>
        ) : null}
        {not_in_square ? <p>{t("voice.rules.setup.square")}</p> : null}
        {not_in_side_rooms ? <p>{t("voice.rules.setup.side")}</p> : null}
        {paused_for_private_talk ? <p>{t("voice.rules.setup.paused")}</p> : null}
        {inVoice && voice.cameras && (anywhere || signers.length > 0) ? (
          <CamerasPart
            cameras={voice.cameras}
            forAll={anywhere}
            people={people}
            you={you}
            own={own.camera}
            pictures={own.pictures}
            talking={where.covered ? [] : talking}
            levels={levels}
            onLevels={setLevels}
            inSeats={inSeats}
            onSeats={(seats) => choose({ seats })}
            blurred={choices.blur === true}
            onBlur={(blur) => choose({ blur })}
          />
        ) : null}
        {inVoice ? (
          <CaptionsPart
            voice={voice}
            you={you}
            own={own.captions}
            captions={state.captions ?? []}
            choices={choices}
            onChoose={choose}
            ask={(captions) => connection.voice({ captions })}
            muted={levels.muted}
            covered={where.covered}
          />
        ) : null}
        {at === "out" && may !== "nothing" ? (
          <label className="board__check">
            <input
              type="checkbox"
              checked={choices.silent === true}
              onChange={(event) => choose({ silent: event.target.checked })}
            />
            {t("voice.silent.choose")}
          </label>
        ) : null}
        {/* One button throughout, so it keeps the focus. */}
        {may === "nothing" ? (
          <p>{t("voice.takenAway")}</p>
        ) : (
          <div className="board__buttons">
            <Button
              onClick={at === "out" ? join : leave}
              aria-describedby={at === "out" && !choices.silent ? `${id}-ask` : undefined}
            >
              {t(at === "out" ? "voice.join" : at === "coming" ? "voice.stop" : "voice.leave")}
            </Button>
          </div>
        )}
        {at === "out" && may !== "nothing" && !choices.silent ? <MicrophoneTest /> : null}
        <VoiceSettings held={rules.hold} choices={choices} onChoose={choose} />
        {at === "out" && may !== "nothing" && !choices.silent ? (
          <p id={`${id}-ask`} className="hf-small board__muted">
            {t("voice.ask")}
          </p>
        ) : null}
      </section>
      {inVoice ? (
        <section className="voice__yours" aria-label={t("voice.yours")}>
          <Cover what={t("streaming.what.voice")} cover={where}>
            <p>
              {place}
              {muted && !hold && !silent ? <strong> {t("voice.muted")}</strong> : null}
            </p>
            {narrator && places.length > 0 ? (
              <label className="voice__go">
                {t("voice.go")}
                <select
                  value={places.some(({ channel }) => channelKey(channel) === here) ? here : ""}
                  onChange={(event) => {
                    const to = places.find(
                      ({ channel }) => channelKey(channel) === event.target.value,
                    );
                    connection.voice({ go: to ? { to: to.channel } : {} });
                  }}
                >
                  <option value="">{t("voice.table")}</option>
                  {places.map(({ channel, name }) => (
                    <option key={channelKey(channel)} value={channelKey(channel)}>
                      {name}
                    </option>
                  ))}
                </select>
              </label>
            ) : null}
          </Cover>
          {silent ? null : hold ? (
            <HoldToTalk holding={holding} onHold={own.hold} />
          ) : (
            <Button onClick={() => mute(!muted)}>
              {t(muted ? "voice.microphoneOn" : "voice.microphoneOff")}
            </Button>
          )}
        </section>
      ) : null}
    </>
  );
}
