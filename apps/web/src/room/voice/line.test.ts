import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { VoiceRoute } from "../generated/protocol";
import { SETTLES, VoiceLine, type Picture } from "./line";

/** What the line did, in order: which microphone gate moved, and who may have which track. */
const { did, rooms } = vi.hoisted(() => ({ did: [] as string[], rooms: [] as FakeRoom[] }));

type Heard = (...args: unknown[]) => void;
interface Permission {
  participantIdentity: string;
  allowedTrackSids: string[];
}
interface Publication {
  trackName: string;
  isSubscribed?: boolean;
  videoTrack?: { attach: Heard; detach: Heard };
  isDesired: boolean;
  setSubscribed: (on: boolean) => void;
  audioTrack: { setVolume: (volume: number) => void };
  volume?: number;
}
interface FakeRoom {
  heard: Map<string, Heard>;
  remoteParticipants: Map<string, { trackPublications: Map<string, Publication> }>;
}

vi.mock("livekit-client", () => {
  class Room {
    heard = new Map<string, Heard>();
    remoteParticipants: FakeRoom["remoteParticipants"] = new Map();
    localParticipant = {
      setTrackSubscriptionPermissions: (_all: boolean, who: Permission[]) =>
        did.push(
          `allow ${who.map((p) => `${p.participantIdentity}:${p.allowedTrackSids.join("+")}`).join(" ") || "nobody"}`,
        ),
      unpublishTrack: () => {
        did.push("unpublish");
        return Promise.resolve();
      },
      publishTrack: (_track: unknown, { name }: { name: string }) => {
        did.push(`publish ${name}`);
        this.heard.get("published")?.({ trackName: name, trackSid: `${name}-1` });
        return Promise.resolve();
      },
    };
    constructor() {
      rooms.push(this);
    }
    on(event: string, heard: Heard) {
      this.heard.set(event, heard);
      return this;
    }
    connect() {
      did.push("connect");
      return Promise.resolve();
    }
    disconnect() {
      did.push("disconnect");
      return Promise.resolve();
    }
  }
  return {
    Room,
    RoomEvent: {
      TrackPublished: "track",
      TrackSubscribed: "subscribed",
      TrackUnsubscribed: "unsubscribed",
      LocalTrackPublished: "published",
      Reconnected: "reconnected",
      ActiveSpeakersChanged: "speakers",
      Disconnected: "disconnected",
    },
    DisconnectReason: { DUPLICATE_IDENTITY: 2 },
    VideoPreset: vi.fn(),
    Track: {
      Kind: { Video: "video" },
      Source: {
        Microphone: "microphone",
        ScreenShareAudio: "screen_share_audio",
        Camera: "camera",
      },
    },
  };
});

/** A sound graph whose gates say when they open and shut. The first made is the square's. */
class FakeSound {
  state = "running";
  gates = 0;
  createMediaStreamSource() {
    return { connect: <T>(to: T) => to };
  }
  createMediaStreamDestination() {
    return { stream: { getAudioTracks: () => [{}] } };
  }
  createGain() {
    const name = this.gates++ === 0 ? "square" : "private";
    let value = 1;
    return {
      gain: {
        get value() {
          return value;
        },
        set value(to: number) {
          if (to !== value) did.push(`${to === 0 ? "shut" : "open"} ${name}`);
          value = to;
        },
      },
      connect: <T>(to: T) => to,
    };
  }
  close() {
    this.state = "closed";
    return Promise.resolve();
  }
}

const stopped = vi.fn();
const microphone = { getTracks: () => [{ stop: stopped }] } as unknown as MediaStream;
const events = { onTalking: vi.fn(), onDropped: vi.fn(), onPictures: vi.fn() };
const open = () => VoiceLine.open({ url: "ws://voice", token: "t" }, microphone, events);
const route = (change: Partial<VoiceRoute>): VoiceRoute => ({
  mic: "square",
  square: [1, 2],
  private: [],
  from_square: [1, 2],
  from_private: [],
  ...change,
});
const room = () => {
  const [last] = rooms.slice(-1);
  if (!last) throw new Error("no room");
  return last;
};
/** Someone else in voice, with both their tracks. */
function enter(id: number) {
  const publication = (trackName: string): Publication => {
    const made: Publication = {
      trackName,
      isDesired: false,
      setSubscribed: (on) => (made.isDesired = on),
      audioTrack: { setVolume: (volume) => (made.volume = volume) },
    };
    return made;
  };
  const [square, secret] = [publication("square"), publication("private")];
  const trackPublications = new Map([
    ["square", square],
    ["private", secret],
  ]);
  room().remoteParticipants.set(String(id), { trackPublications });
  room().heard.get("track")?.();
  return { square, secret };
}

describe("a line to voice", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("AudioContext", FakeSound);
    did.length = 0;
    vi.clearAllMocks();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("lets nobody have a track before anything is sent, and sends nothing until told where to", async () => {
    const line = await open();
    expect(did.slice(0, 2)).toEqual(["allow nobody", "connect"]);
    expect(did.filter((d) => d.startsWith("open"))).toEqual([]);
    expect(did.filter((d) => d.startsWith("allow")).every((d) => d === "allow nobody")).toBe(true);
    line.follow(route({}));
    await vi.advanceTimersByTimeAsync(0);
    expect(did.slice(-2)).toEqual(["allow 1:square-1 2:square-1", "open square"]);
    line.close();
    expect(stopped).toHaveBeenCalledOnce();
    expect(events.onDropped).not.toHaveBeenCalled();
  });

  it("shuts the microphone, says who's lost it, and waits, before anyone is spoken to again", async () => {
    const line = await open();
    line.follow(route({ mic: "private", square: [], private: [1, 2] }));
    await vi.advanceTimersByTimeAsync(0);
    did.length = 0;
    line.follow(route({ mic: "private", square: [], private: [1] }));
    await vi.advanceTimersByTimeAsync(SETTLES - 1);
    expect(did).toEqual(["shut private", "allow 1:private-1"]);
    await vi.advanceTimersByTimeAsync(1);
    expect(did.at(-1)).toBe("open private");
  });

  it("follows only the latest of several changes, and stays off while muted", async () => {
    const line = await open();
    line.follow(route({}));
    await vi.advanceTimersByTimeAsync(0);
    did.length = 0;
    line.follow(route({ mic: "private", square: [], private: [2] }));
    line.follow(route({ mic: "off", square: [] }));
    line.follow(route({ mic: "private", square: [], private: [1] }));
    line.mute(true);
    await vi.advanceTimersByTimeAsync(SETTLES * 3);
    expect(did.filter((d) => d.startsWith("open"))).toEqual([]);
    expect(did).not.toContain("allow 2:private-1 1:private-1");
    line.mute(false);
    expect(did.at(-1)).toBe("open private");
    expect(did.filter((d) => d.startsWith("allow")).at(-1)).toBe("allow 1:private-1");
  });

  it("says who may have a track again when it has a new name after a break", async () => {
    const line = await open();
    line.follow(route({}));
    await vi.advanceTimersByTimeAsync(0);
    room().heard.get("published")?.({ trackName: "square", trackSid: "square-2" });
    expect(did.at(-1)).toBe("allow 1:square-2 2:square-2");
  });

  it("listens to whoever it's told to and nobody else, with the square quieter behind a private talk", async () => {
    const line = await open();
    const ana = enter(1);
    const lee = enter(9);
    expect(ana.square.isDesired).toBe(false);
    line.follow(route({ from_private: [1], from_square: [1], mic: "private" }));
    expect([ana.square.isDesired, ana.secret.isDesired]).toEqual([true, true]);
    expect(ana.square.volume).toBeLessThan(0.5);
    expect(ana.secret.volume).toBe(1);
    expect([lee.square.isDesired, lee.secret.isDesired]).toEqual([false, false]);
    line.follow(route({ from_square: [] }));
    expect([ana.square.isDesired, ana.secret.isDesired]).toEqual([false, false]);
    expect(ana.square.volume).toBe(1);
  });

  it("plays each person as loud as they're set, without the voice server knowing", async () => {
    const line = await open();
    const ana = enter(1);
    line.follow(route({ from_private: [1], from_square: [1], mic: "private" }));
    await vi.advanceTimersByTimeAsync(0);
    did.length = 0;
    line.setLevels({ volumes: { 1: 1.5 }, muted: [], hidden: [] }, 0.5);
    expect([ana.square.volume, ana.secret.volume]).toEqual([0.75, 1.5]);
    line.setLevels({ volumes: { 1: 1.5 }, muted: [1], hidden: [] }, 0.5);
    expect([ana.square.volume, ana.secret.volume]).toEqual([0, 0]);
    // Still listened to: stopping would tell their app.
    expect([ana.square.isDesired, ana.secret.isDesired]).toEqual([true, true]);
    expect(did).toEqual([]);
  });

  it("sends a camera only to those who see the square, and takes it back", async () => {
    const line = await open();
    line.follow(route({ camera: "square", mic: "off", square: [1, 2], private: [3] }));
    await vi.advanceTimersByTimeAsync(0);
    did.length = 0;
    const unsend = line.send({} as MediaStreamTrack);
    await vi.advanceTimersByTimeAsync(0);
    expect(did).toEqual([
      "publish camera",
      "allow 1:square-1+camera-1 2:square-1+camera-1 3:private-1",
    ]);
    unsend();
    await vi.advanceTimersByTimeAsync(0);
    expect(did.at(-1)).toBe("unpublish");
    // One that's taken back before it's sent never is.
    did.length = 0;
    line.send({} as MediaStreamTrack)();
    await vi.advanceTimersByTimeAsync(0);
    expect(did).toEqual([]);
  });

  it("lets nobody have a camera the server says is asleep", async () => {
    const line = await open();
    line.follow(route({ camera: "square" }));
    line.send({} as MediaStreamTrack);
    await vi.advanceTimersByTimeAsync(0);
    line.follow(route({}));
    await vi.advanceTimersByTimeAsync(0);
    expect(did.filter((d) => d.startsWith("allow")).at(-1)).toBe("allow 1:square-1 2:square-1");
  });

  it("lets only those in the side room have a camera that's for them", async () => {
    const line = await open();
    line.follow(route({ camera: "square" }));
    line.send({} as MediaStreamTrack);
    await vi.advanceTimersByTimeAsync(0);
    did.length = 0;
    line.follow(route({ camera: "private", mic: "private", private: [2] }));
    await vi.advanceTimersByTimeAsync(0);
    const allowed = did.filter((d) => d.startsWith("allow"));
    expect(allowed.length).toBeGreaterThan(0);
    for (const allow of allowed) {
      expect(allow).toMatch(/2:\S*camera/);
      expect(allow).not.toMatch(/1:\S*camera/);
    }
  });

  it("shows the cameras it's told to, but for any hidden on this device", async () => {
    const line = await open();
    enter(1);
    const [attach, detach] = [vi.fn(), vi.fn()];
    const theirs: Publication = {
      trackName: "camera",
      isDesired: false,
      setSubscribed: (on) => (theirs.isDesired = on),
      audioTrack: { setVolume: vi.fn() },
      videoTrack: { attach, detach },
    };
    room().remoteParticipants.get("1")?.trackPublications.set("camera", theirs);
    line.follow(route({}));
    expect(theirs.isDesired).toBe(false);
    line.follow(route({ from_cameras: [1] }));
    expect(theirs.isDesired).toBe(true);
    theirs.isSubscribed = true;
    room().heard.get("subscribed")?.({ kind: "video" });
    const [[picture]] = events.onPictures.mock.lastCall as [[Picture]];
    expect(picture.person).toBe(1);
    // The same one while it's the same track, so it isn't stopped and started as others come and go.
    room().heard.get("subscribed")?.({ kind: "video" });
    expect(events.onPictures.mock.lastCall).toEqual([[picture]]);
    expect((events.onPictures.mock.lastCall as [Picture[]])[0][0]).toBe(picture);
    const element = {} as HTMLVideoElement;
    picture.play(element)();
    expect([attach.mock.lastCall, detach.mock.lastCall]).toEqual([[element], [element]]);
    line.setLevels({ volumes: {}, muted: [], hidden: [1] }, 1);
    expect(theirs.isDesired).toBe(false);
  });

  it("says when it drops, and when it's because they joined on another device", async () => {
    await open();
    room().heard.get("disconnected")?.(2);
    expect(events.onDropped).toHaveBeenLastCalledWith(true);
    room().heard.get("disconnected")?.(undefined);
    expect(events.onDropped).toHaveBeenLastCalledWith(false);
  });
});
