import { useCallback, useEffect, useRef, useState } from "react";
import type { RoomConnection, RoomState } from "../connection";
import type { PersonId } from "../generated/protocol";
import type { Levels, VoiceChoices } from "./choices";
import { VoiceLine, type Picture } from "./line";
import { useCamera, type OwnCamera } from "./useCamera";
import { useCaptions, type OwnCaptions } from "./useCaptions";
import { useHolding } from "./useHolding";

/** Why someone isn't in voice, having asked to be. */
export type VoiceProblem =
  | "microphone"
  | "not-allowed"
  | "new-account"
  | "taken-away"
  | "unavailable"
  | "dropped"
  | "elsewhere";

/** This person's voice in a room. */
export interface OwnVoice {
  at: "out" | "coming" | "in";
  problem: VoiceProblem | undefined;
  muted: boolean;
  /** Whether they came in without a microphone. */
  silent: boolean;
  /** Who they can hear talking now. */
  talking: PersonId[];
  join: () => void;
  leave: () => void;
  mute: (muted: boolean) => void;
  /** Whether they're holding their key or button to talk, for someone who chose to. */
  holding: boolean;
  hold: (holding: boolean) => void;
  camera: OwnCamera;
  captions: OwnCaptions;
  /** Whose cameras they can see now. */
  pictures: Picture[];
}

/** Keeps this device in a room's voice, from joining until they leave it or the room. */
export function useVoice(
  connection: RoomConnection,
  { link, voice }: RoomState,
  choices: VoiceChoices,
  levels: Levels,
): OwnVoice {
  const [at, setAt] = useState<OwnVoice["at"]>("out");
  const [problem, setProblem] = useState<VoiceProblem>();
  const [muted, setMuted] = useState(false);
  const [silent, setSilent] = useState(false);
  const [talking, setTalking] = useState<PersonId[]>([]);
  const [pictures, setPictures] = useState<Picture[]>([]);
  const line = useRef<VoiceLine>(undefined);
  // Which time they came in it is, so one they gave up on ends by itself.
  const time = useRef(0);

  const stop = useCallback(
    (why?: VoiceProblem) => {
      time.current += 1;
      line.current?.close();
      line.current = undefined;
      setAt("out");
      setTalking([]);
      setPictures([]);
      connection.heard.talking([]);
      setProblem(why);
    },
    [connection],
  );

  const without = choices.silent === true;
  const join = useCallback(async () => {
    const mine = ++time.current;
    const over = () => time.current !== mine;
    setAt("coming");
    setProblem(undefined);
    let microphone: MediaStream | undefined;
    try {
      if (!without)
        microphone = await navigator.mediaDevices.getUserMedia({
          audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true },
        });
    } catch {
      if (!over()) stop("microphone");
      return;
    }
    const letGo = () => {
      for (const track of microphone?.getTracks() ?? []) track.stop();
    };
    const answer = over() ? undefined : await connection.joinVoice();
    if (!answer || over()) {
      letGo();
      return;
    }
    if ("refused" in answer) {
      letGo();
      stop(answer.refused === "not-here" ? "unavailable" : answer.refused);
      return;
    }
    try {
      const opened = await VoiceLine.open(answer.pass, microphone, {
        onTalking: (people) => {
          setTalking(people);
          connection.heard.talking(people);
        },
        onPictures: setPictures,
        onDropped: (elsewhere) => {
          if (over()) return;
          // Their other device is still in voice.
          if (!elsewhere) connection.voice("leave");
          stop(elsewhere ? "elsewhere" : "dropped");
        },
      });
      if (over()) {
        opened.close();
        return;
      }
      line.current = opened;
      setMuted(false);
      setSilent(without);
      setAt("in");
    } catch {
      if (over()) return;
      connection.voice("leave");
      stop("unavailable");
    }
  }, [connection, stop, without]);

  const [holding, hold] = useHolding(at === "in" && choices.hold, choices.key);
  // Before following a route, which lets the microphone through.
  const off = muted || (choices.hold && !holding);
  useEffect(() => {
    if (at === "in") line.current?.mute(off);
  }, [at, off]);
  const { behind } = choices;
  useEffect(() => {
    if (at === "in") line.current?.setLevels(levels, behind);
  }, [at, behind, levels]);

  const route = voice?.route;
  useEffect(() => {
    if (at === "in" && route) line.current?.follow(route);
  }, [at, route]);

  const showing = useCallback((on: boolean) => connection.voice({ camera: { on } }), [connection]);
  const camera = useCamera(
    line,
    at === "in" && route?.camera !== undefined,
    choices.blur === true,
    showing,
  );

  const captions = useCaptions(connection, line, at === "in" ? route : undefined, choices);

  // The server forgets who's in voice if it restarts, or if this device was away for a while. The line itself
  // carries on, so it only has to be told again.
  const forgotten = at === "in" && link === "open" && voice !== undefined && !route;
  useEffect(() => {
    if (!forgotten) return;
    void connection.joinVoice().then((answer) => {
      if (!("refused" in answer) || answer.refused === "unavailable") return;
      stop(answer.refused === "not-here" ? "unavailable" : answer.refused);
    });
  }, [connection, forgotten, stop]);

  // Leaving the room leaves its voice.
  useEffect(
    () => () => {
      time.current += 1;
      line.current?.close();
      line.current = undefined;
    },
    [connection],
  );

  return {
    at,
    problem,
    muted,
    silent,
    talking,
    join: useCallback(() => void join(), [join]),
    leave: useCallback(() => {
      connection.voice("leave");
      stop();
    }, [connection, stop]),
    mute: setMuted,
    holding,
    hold,
    camera,
    captions,
    pictures,
  };
}
