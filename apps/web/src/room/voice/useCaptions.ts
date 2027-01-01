import { useCallback, useEffect, useRef, useState, type RefObject } from "react";
import type { RoomConnection } from "../connection";
import type { PersonId, VoiceRoute } from "../generated/protocol";
import type { VoiceChoices } from "./choices";
import type { VoiceLine } from "./line";
import { canCaption, listen, prepare } from "./speech";

/** The least time between sending more of a phrase, in milliseconds. */
const BETWEEN = 700;

/** The longest phrase the server passes on, in characters. */
const LONGEST = 500;

export interface OwnCaptions {
  /** Whether this browser can make them on this device. */
  can: boolean;
  /** What became of asking it to. */
  at: "off" | "preparing" | "on" | "failed";
  /** Starts making them, from a press, as the browser may have to download a language. */
  make: () => void;
}

/** Makes captions of what this person says, and asks for everyone else's, while they're in voice and have chosen to. */
export function useCaptions(
  connection: RoomConnection,
  line: RefObject<VoiceLine | undefined>,
  route: VoiceRoute | undefined,
  { captions, reads, silent }: VoiceChoices,
): OwnCaptions {
  const [at, setAt] = useState<OwnCaptions["at"]>("off");
  const wanted = captions === true && silent !== true;
  const here = route !== undefined;

  const make = useCallback(() => {
    setAt("preparing");
    void prepare().then((ready) => setAt(ready ? "on" : "failed"));
  }, []);
  // They chose it before, so it starts with voice.
  const starts = here && wanted && at === "off";
  useEffect(() => {
    if (!starts) return;
    let left = false;
    void prepare().then((ready) => {
      if (!left) setAt(ready ? "on" : "failed");
    });
    return () => {
      left = true;
    };
  }, [starts]);

  const makes = here && wanted && at === "on";
  useEffect(() => {
    if (!makes) return;
    connection.voice({ captions: { make: true } });
    return () => connection.voice({ captions: { make: false } });
  }, [connection, makes]);
  const reading = here && reads === true;
  useEffect(() => {
    if (!reading) return;
    connection.voice({ captions: { read: true } });
    return () => connection.voice({ captions: { read: false } });
  }, [connection, reading]);

  const phrase = useRef(0);
  const table = useRef<PersonId[]>([]);
  useEffect(() => {
    table.current = route?.square ?? [];
  }, [route]);
  const mic = route?.mic ?? "off";
  // Whom they talk to in private. When that changes, what was being said is dropped rather than sent to others.
  const company = mic === "private" ? JSON.stringify(route?.private ?? []) : "";
  useEffect(() => {
    if (!makes || mic === "off") return;
    // The track that's sent, so what they say with their microphone off isn't heard here either.
    const track = line.current?.sends(mic);
    if (!track) return;
    phrase.current += 1;
    let last = 0;
    return listen(
      track,
      (words, over) => {
        const now = Date.now();
        if (!over && now - last < BETWEEN) return;
        last = now;
        const to = mic === "private" ? (JSON.parse(company) as PersonId[]) : table.current;
        connection.voice({
          captions: {
            say: { phrase: phrase.current, words: words.slice(-LONGEST), over, mic, to },
          },
        });
        if (over) phrase.current += 1;
      },
      () => setAt("failed"),
    );
  }, [company, connection, line, makes, mic]);

  return { can: canCaption(), at: wanted ? at : "off", make };
}
