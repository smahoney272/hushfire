import { useCallback, useEffect, useState } from "react";
import type { VoiceLine } from "./line";

/** Why someone's camera isn't on, having asked for it. */
export type CameraProblem = "camera" | "blur";

/** This person's camera in a room's voice. */
export interface OwnCamera {
  /** What others are sent now, to show them. */
  picture: MediaStream | undefined;
  /** Why it couldn't be used. */
  failed: CameraProblem | undefined;
  turn: (on: boolean) => void;
}

const look = () =>
  navigator.mediaDevices.getUserMedia({
    video: {
      facingMode: "user",
      width: { ideal: 640 },
      height: { ideal: 480 },
      frameRate: { ideal: 20, max: 24 },
    },
  });
const stop = (stream: MediaStream) => {
  for (const track of stream.getTracks()) track.stop();
};

/** What's sent of a camera, and how to stop it all. */
interface Sent {
  stream: MediaStream;
  stop: () => void;
}

/** Turns the camera on, blurred if they want that. */
async function open(blurred: boolean, onLost: () => void): Promise<Sent | CameraProblem> {
  let camera: MediaStream;
  try {
    camera = await look();
  } catch {
    return "camera";
  }
  if (!blurred) return { stream: camera, stop: () => stop(camera) };
  try {
    const { blur } = await import("./blur");
    const made = await blur(camera, onLost);
    return {
      stream: made.stream,
      stop: () => {
        made.stop();
        stop(camera);
      },
    };
  } catch {
    stop(camera);
    return "blur";
  }
}

/**
 * Keeps this person's camera on while the server says it sends, and off otherwise, so that its light is out while it
 * sleeps. If they want it blurred and it can't be, it's turned off.
 */
export function useCamera(
  line: { readonly current: VoiceLine | undefined },
  sends: boolean,
  blurred: boolean,
  tell: (on: boolean) => void,
): OwnCamera {
  const [picture, setPicture] = useState<MediaStream>();
  const [failed, setFailed] = useState<CameraProblem>();

  useEffect(() => {
    if (!sends) return;
    let over = false;
    let unsend: (() => void) | undefined;
    let sent: Sent | undefined;
    const fail = (why: CameraProblem) => {
      if (over) return;
      setFailed(why);
      tell(false);
    };
    void open(blurred, () => fail("blur")).then((opened) => {
      if (typeof opened === "string") {
        fail(opened);
        return;
      }
      if (over) {
        opened.stop();
        return;
      }
      sent = opened;
      const [track] = opened.stream.getVideoTracks();
      if (track) unsend = line.current?.send(track);
      setPicture(opened.stream);
    });
    return () => {
      over = true;
      unsend?.();
      sent?.stop();
      setPicture(undefined);
    };
  }, [blurred, line, sends, tell]);

  const turn = useCallback(
    (on: boolean) => {
      setFailed(undefined);
      if (!on) {
        tell(false);
        return;
      }
      // Asks the browser first, so nobody is told it's on when it can't be. It's turned on again once the server says so.
      look().then(
        (stream) => {
          stop(stream);
          tell(true);
        },
        () => setFailed("camera"),
      );
    },
    [tell],
  );
  return { picture, failed, turn };
}
