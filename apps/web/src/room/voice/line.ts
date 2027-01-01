/**
 * This device's line to a room's voice, through LiveKit (ADR 0106).
 *
 * Everyone has two tracks from the start: one for the square and one for private talk. Following a route moves the
 * microphone from one to the other, says who may have each, and listens to whoever this person hears. LiveKit
 * refuses a track to anyone who isn't named here, whatever their app asks for.
 *
 * A camera is a third track, for the square alone (ADR 0157). It's there only while it's on and awake.
 */
import type { RemoteTrackPublication, Room } from "livekit-client";
import type { PersonId, VoicePass, VoiceRoute } from "../generated/protocol";
import { usual, volumeOf, type Levels } from "./choices";

const square = "square";
const privately = "private";
const camera = "camera";

/**
 * How long the microphone stays off once the voice server has been told that someone may not have a track any more, in
 * milliseconds, so the start of a sentence can't reach them.
 */
export const SETTLES = 300;

/** Someone's camera, to put on the page. */
export interface Picture {
  person: PersonId;
  /** Plays it in an element, and gives back what takes it out again. How large the element is decides how much is fetched. */
  play: (element: HTMLVideoElement) => () => void;
}

/** What a line tells whoever opened it. */
export interface LineEvents {
  /** Whose cameras there are to see now. */
  onPictures: (pictures: Picture[]) => void;
  /** Who this person can hear talking now, themselves among them. */
  onTalking: (people: PersonId[]) => void;
  /** The line dropped and can't be mended, or this person came into voice `elsewhere`. */
  onDropped: (elsewhere: boolean) => void;
}

/** One of this person's two tracks: the microphone goes to it only while its gate is open. */
interface Track {
  gate: GainNode;
  /** What the gate lets through. */
  sent: MediaStreamTrack;
  sid: string;
}

export class VoiceLine {
  readonly #room: Room;
  readonly #sound: AudioContext;
  readonly #microphone: MediaStream | undefined;
  readonly #tracks = new Map<string, Track>();
  /** What the server said last, and what this device has done about it. */
  #wanted: VoiceRoute | undefined;
  #following: VoiceRoute | undefined;
  #busy = false;
  #muted = false;
  #closed = false;
  #levels: Levels = { volumes: {}, muted: [], hidden: [] };
  /** What the voice server calls this person's camera, while it's on. */
  #camera: string | undefined;
  /** Turning the camera on and off, one at a time. */
  #turning: Promise<unknown> = Promise.resolve();
  readonly #onPictures: LineEvents["onPictures"];
  #behind = usual.behind;

  private constructor(
    room: Room,
    sound: AudioContext,
    microphone: MediaStream | undefined,
    onPictures: LineEvents["onPictures"],
  ) {
    this.#onPictures = onPictures;
    this.#room = room;
    this.#sound = sound;
    this.#microphone = microphone;
  }

  /** Comes into a room's voice. Nobody hears this person until there's a route to follow. */
  static async open(
    { url, token }: VoicePass,
    microphone: MediaStream | undefined,
    { onTalking, onDropped, onPictures }: LineEvents,
  ): Promise<VoiceLine> {
    const { DisconnectReason, Room, RoomEvent, Track: Kind } = await import("livekit-client");
    const sound = new AudioContext();
    // An iPhone ignores how loud a page asks for a sound to be, unless it's mixed this way.
    // Pictures are fetched as large as they're shown, and sent only as large as someone fetches them.
    const room = new Room({
      webAudioMix: { audioContext: sound },
      adaptiveStream: true,
      dynacast: true,
    });
    const line = new VoiceLine(room, sound, microphone, onPictures);
    room
      .on(RoomEvent.TrackPublished, line.#listen)
      .on(RoomEvent.TrackSubscribed, (track) => {
        if (track.kind === Kind.Kind.Video) line.#show();
        else track.attach();
        line.#listen();
      })
      .on(RoomEvent.TrackUnsubscribed, (track) => {
        track.detach();
        line.#show();
      })
      // A connection that's made again sends its tracks again, under other names.
      .on(RoomEvent.LocalTrackPublished, ({ trackName, trackSid }) => {
        if (trackName === camera) {
          line.#camera = trackSid;
          line.#allow();
        }
        const track = line.#tracks.get(trackName);
        if (!track) return;
        track.sid = trackSid;
        line.#allow();
      })
      .on(RoomEvent.Reconnected, line.#listen)
      .on(RoomEvent.ActiveSpeakersChanged, (people) =>
        onTalking(people.map(({ identity }) => Number(identity))),
      )
      .on(RoomEvent.Disconnected, (reason) => {
        if (!line.#closed) onDropped(reason === DisconnectReason.DUPLICATE_IDENTITY);
      });
    try {
      // Before anything is sent, so there's never a moment when anyone could have a track.
      room.localParticipant.setTrackSubscriptionPermissions(false, []);
      await room.connect(url, token, { autoSubscribe: false });
      const source = microphone && sound.createMediaStreamSource(microphone);
      for (const [name, kind] of [
        [square, Kind.Source.Microphone],
        [privately, Kind.Source.ScreenShareAudio],
      ] as const) {
        const gate = sound.createGain();
        gate.gain.value = 0;
        const out = sound.createMediaStreamDestination();
        source?.connect(gate);
        gate.connect(out);
        const [sent] = out.stream.getAudioTracks();
        if (!sent) throw new Error("no sound to send");
        line.#tracks.set(name, { gate, sent, sid: "" });
        // Near silence when nothing goes to it, and the same for both, so having them says nothing.
        await room.localParticipant.publishTrack(sent, {
          name,
          source: kind,
          dtx: true,
          red: false,
        });
      }
    } catch (error) {
      line.close();
      throw error;
    }
    return line;
  }

  /** Does what the server says, from now on. */
  readonly follow = (route: VoiceRoute) => {
    this.#wanted = route;
    this.#listen();
    if (!this.#busy) void this.#settle();
  };

  /** What this device sends on a track: this person's voice while it goes there, and otherwise silence. */
  readonly sends = (mic: "square" | "private"): MediaStreamTrack | undefined =>
    this.#tracks.get(mic === "private" ? privately : square)?.sent;

  /** Turns this person's microphone off, or on again. */
  readonly mute = (muted: boolean) => {
    this.#muted = muted;
    this.#open();
  };

  /**
   * Sets how loud each person is, and the square behind a private talk. It's done on this device alone, so nobody can
   * tell that they've been turned down.
   */
  readonly setLevels = (levels: Levels, behind: number) => {
    this.#levels = levels;
    this.#behind = behind;
    this.#listen();
  };

  /** Sends this person's camera to those who see the square, until what it gives back is called. */
  readonly send = (picture: MediaStreamTrack): (() => void) => {
    let over = false;
    let sent = false;
    this.#turning = this.#turning.then(async () => {
      if (over || this.#closed) return;
      const { Track: Kind, VideoPreset } = await import("livekit-client");
      await this.#room.localParticipant.publishTrack(picture, {
        name: camera,
        source: Kind.Source.Camera,
        videoCodec: "vp8",
        // A large picture for whoever has pinned them, and a small one for everyone else.
        simulcast: true,
        videoEncoding: { maxBitrate: 400_000, maxFramerate: 20 },
        videoSimulcastLayers: [new VideoPreset(160, 120, 70_000, 12)],
      });
      sent = true;
    });
    this.#turning = this.#turning.catch(() => undefined);
    return () => {
      over = true;
      this.#turning = this.#turning
        .then(async () => {
          this.#camera = undefined;
          if (sent && !this.#closed) await this.#room.localParticipant.unpublishTrack(picture);
        })
        .catch(() => undefined);
    };
  };

  readonly close = () => {
    this.#closed = true;
    for (const track of this.#microphone?.getTracks() ?? []) track.stop();
    void this.#room.disconnect();
    if (this.#sound.state !== "closed") void this.#sound.close();
  };

  /** Follows the latest route, and any that comes while it does. */
  async #settle() {
    this.#busy = true;
    while (this.#wanted && this.#wanted !== this.#following && !this.#closed) {
      const [from, to] = [this.#following, this.#wanted];
      const loses = from !== undefined && losesSomeone(from, to);
      if (loses || from?.mic !== to.mic) this.#shut();
      this.#following = to;
      this.#allow();
      if (loses) await new Promise((done) => setTimeout(done, SETTLES));
    }
    this.#busy = false;
    this.#open();
  }

  #shut() {
    for (const { gate } of this.#tracks.values()) gate.gain.value = 0;
  }

  /** Lets the microphone through to the track it goes to, once everything before it has settled. */
  #open() {
    this.#shut();
    const mic = this.#following?.mic;
    if (this.#busy || this.#muted || mic === undefined || mic === "off") return;
    const track = this.#tracks.get(mic === "private" ? privately : square);
    if (track) track.gate.gain.value = 1;
  }

  /** Tells the voice server who may have each track. Anyone it isn't told of may have neither. */
  readonly #allow = () => {
    const route = this.#following;
    const who = new Map<PersonId, string[]>();
    for (const [name, people] of [
      [square, route?.square],
      [privately, route?.private],
    ] as const) {
      const sid = this.#tracks.get(name)?.sid;
      if (!sid) continue;
      for (const person of people ?? []) who.set(person, [...(who.get(person) ?? []), sid]);
    }
    if (this.#camera !== undefined && route?.camera) {
      for (const person of route.camera === "square" ? route.square : route.private) {
        who.set(person, [...(who.get(person) ?? []), this.#camera]);
      }
    }
    this.#room.localParticipant.setTrackSubscriptionPermissions(
      false,
      [...who].map(([person, allowedTrackSids]) => ({
        participantIdentity: String(person),
        allowAll: false,
        allowedTrackSids,
      })),
    );
  };

  readonly #show = () => this.#onPictures(picturesIn(this.#room));

  /** Listens to whoever the latest route says and shows whoever's camera it does, and nobody else's. */
  readonly #listen = () => {
    const route = this.#wanted;
    const behind = route?.mic === "private" || (route?.from_private.length ?? 0) > 0;
    for (const [identity, person] of this.#room.remoteParticipants) {
      const id = Number(identity);
      for (const publication of person.trackPublications.values()) {
        const { trackName } = publication;
        if (trackName === camera) {
          const seen = route?.from_cameras?.includes(id) && !this.#levels.hidden.includes(id);
          hear(publication, seen ?? false, 0);
          continue;
        }
        const from =
          trackName === square
            ? route?.from_square
            : trackName === privately
              ? route?.from_private
              : undefined;
        const volume = volumeOf(this.#levels, id);
        const quieter = trackName === square && behind ? this.#behind : 1;
        hear(publication, from?.includes(id) ?? false, volume * quieter);
      }
    }
  };
}

/** The picture made for each track, so one that hasn't changed goes on playing where it is. */
const made = new WeakMap<object, Picture>();

/** Says whose cameras there are to see. */
function picturesIn(room: Room): Picture[] {
  return [...room.remoteParticipants].flatMap(([identity, person]) =>
    [...person.trackPublications.values()].flatMap(({ trackName, videoTrack, isSubscribed }) => {
      if (trackName !== camera || !videoTrack || !isSubscribed) return [];
      const known = made.get(videoTrack);
      if (known) return [known];
      const play = (element: HTMLVideoElement) => {
        videoTrack.attach(element);
        return () => void videoTrack.detach(element);
      };
      const picture = { person: Number(identity), play };
      made.set(videoTrack, picture);
      return [picture];
    }),
  );
}

function hear(publication: RemoteTrackPublication, wanted: boolean, volume: number) {
  if (publication.isDesired !== wanted) publication.setSubscribed(wanted);
  const { audioTrack } = publication;
  if (audioTrack && "setVolume" in audioTrack) audioTrack.setVolume(volume);
}

/** Whether anyone who may have a track now may not once a new route is followed. */
function losesSomeone(from: VoiceRoute, to: VoiceRoute): boolean {
  const lost = (before: PersonId[], after: PersonId[]) => before.some((p) => !after.includes(p));
  return lost(from.square, to.square) || lost(from.private, to.private);
}
