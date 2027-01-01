import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { canCaption, listen, prepare } from "./speech";

/** A browser's recognition, which hears what the test says. */
class FakeRecogniser {
  static all: FakeRecogniser[] = [];
  static available = vi.fn(() => Promise.resolve("available"));
  static install = vi.fn(() => Promise.resolve(true));
  lang = "";
  continuous = false;
  interimResults = false;
  onresult: ((event: unknown) => void) | null = null;
  onerror: ((event: { error: string }) => void) | null = null;
  onend: (() => void) | null = null;
  start = vi.fn();
  abort = vi.fn();
  #local = false;
  get processLocally() {
    return this.#local;
  }
  set processLocally(local: boolean) {
    this.#local = local;
  }
  constructor() {
    FakeRecogniser.all.push(this);
  }
  says(transcript: string, isFinal: boolean) {
    this.onresult?.({ resultIndex: 0, results: [Object.assign([{ transcript }], { isFinal })] });
  }
}

const track = {} as MediaStreamTrack;
const only = () => {
  const [recogniser] = FakeRecogniser.all;
  if (!recogniser) throw new Error("nothing listens");
  return recogniser;
};

describe("turning speech into words", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    FakeRecogniser.all = [];
    vi.stubGlobal("SpeechRecognition", FakeRecogniser);
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
    vi.clearAllMocks();
  });

  it("isn't done by a browser that can't keep it to this device", async () => {
    expect(canCaption()).toBe(true);
    vi.stubGlobal("SpeechRecognition", vi.fn());
    expect(canCaption()).toBe(false);
    expect(await prepare()).toBe(false);
    const failed = vi.fn();
    listen(track, vi.fn(), failed);
    expect(failed).toHaveBeenCalledOnce();
  });

  it("installs a language that isn't there, and says when it can't", async () => {
    expect(await prepare()).toBe(true);
    expect(FakeRecogniser.install).not.toHaveBeenCalled();
    FakeRecogniser.available.mockResolvedValue("downloadable");
    expect(await prepare()).toBe(true);
    expect(FakeRecogniser.install).toHaveBeenCalledWith({
      langs: [expect.stringContaining("-")],
      processLocally: true,
    });
    FakeRecogniser.install.mockRejectedValueOnce(new Error("no press"));
    expect(await prepare()).toBe(false);
  });

  it("listens on this device to the track it's given, and starts again after a silence", () => {
    const words = vi.fn();
    const stop = listen(track, words, vi.fn());
    expect(only().processLocally).toBe(true);
    expect(only().start).toHaveBeenCalledWith(track);
    only().says(" I think ", false);
    only().says("I think it's Ben.", true);
    expect(words.mock.calls).toEqual([
      ["I think", false],
      ["I think it's Ben.", true],
    ]);
    only().onerror?.({ error: "no-speech" });
    only().onend?.();
    vi.advanceTimersByTime(5000);
    expect(only().start).toHaveBeenCalledTimes(2);

    // Nothing it was still working on comes after it's stopped.
    const { onresult } = only();
    stop();
    expect(onresult).not.toBeNull();
    expect(only().onresult).toBeNull();
    expect(only().abort).toHaveBeenCalledOnce();
    vi.advanceTimersByTime(5000);
    expect(only().start).toHaveBeenCalledTimes(2);
  });

  it("says when it can't go on", () => {
    const failed = vi.fn();
    listen(track, vi.fn(), failed);
    only().onerror?.({ error: "service-not-allowed" });
    expect(failed).toHaveBeenCalledOnce();
    expect(only().abort).toHaveBeenCalledOnce();
  });
});
