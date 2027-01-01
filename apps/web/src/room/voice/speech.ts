/**
 * Turning this person's speech into words, on their own device and nowhere else (ADR 0169). A browser that can only do it by
 * sending their voice to somebody's server isn't asked to.
 */

/** What of the browser's speech recognition is used here. TypeScript doesn't know of it yet. */
interface Recogniser {
  lang: string;
  continuous: boolean;
  interimResults: boolean;
  processLocally: boolean;
  onresult: ((event: { resultIndex: number; results: ArrayLike<Heard> }) => void) | null;
  onerror: ((event: { error: string }) => void) | null;
  onend: (() => void) | null;
  start: (track: MediaStreamTrack) => void;
  abort: () => void;
}
interface Heard extends ArrayLike<{ transcript: string }> {
  isFinal: boolean;
}
interface OnDevice {
  langs: string[];
  processLocally: true;
}
interface Recognisers {
  new (): Recogniser;
  prototype: Recogniser;
  available?: (options: OnDevice) => Promise<string>;
  install?: (options: OnDevice) => Promise<boolean>;
}

/** Errors that starting again puts right. */
const passing = ["no-speech", "aborted"];

/** How long to wait before starting again, in milliseconds. */
const AGAIN = 300;

/** After how many silences it waits no longer than it did before. */
const TRIES = 3;

/** The browser's recognition, if it has any that can be kept to this device. */
function recognisers(): Recognisers | undefined {
  const { SpeechRecognition: found } = window as { SpeechRecognition?: Recognisers };
  return found?.available && found.install && "processLocally" in found.prototype
    ? found
    : undefined;
}

/** Whether this browser might make captions on this device. */
export const canCaption = () => recognisers() !== undefined;

/** The language to listen for, with its region, which recognition needs. */
function language(): string {
  const own = navigator.languages.find((tag) => tag.includes("-"));
  return own ?? "en-US";
}

/** Gets the browser ready to listen, which can download its language. Says whether it is. */
export async function prepare(): Promise<boolean> {
  const found = recognisers();
  const options: OnDevice = { langs: [language()], processLocally: true };
  try {
    if ((await found?.available?.(options)) === "available") return true;
    return (await found?.install?.(options)) === true;
  } catch {
    return false;
  }
}

/** What's heard: a phrase so far, and whether that's all of it. */
export type OnWords = (words: string, over: boolean) => void;

/**
 * Listens to a track until what it gives back is called, after which nothing more is said of it. `onFailed` is called if it
 * can't go on.
 */
export function listen(
  track: MediaStreamTrack,
  onWords: OnWords,
  onFailed: () => void,
): () => void {
  const Found = recognisers();
  if (!Found) {
    onFailed();
    return () => undefined;
  }
  const recogniser = new Found();
  recogniser.lang = language();
  recogniser.continuous = true;
  recogniser.interimResults = true;
  recogniser.processLocally = true;
  let over = false;
  let tries = 0;
  let again: ReturnType<typeof setTimeout> | undefined;
  const stop = () => {
    over = true;
    clearTimeout(again);
    recogniser.onresult = recogniser.onerror = recogniser.onend = null;
    recogniser.abort();
  };
  const fail = () => {
    stop();
    onFailed();
  };
  const start = () => {
    try {
      recogniser.start(track);
    } catch {
      fail();
    }
  };
  recogniser.onresult = ({ resultIndex, results }) => {
    tries = 0;
    for (const heard of Array.from(results).slice(resultIndex)) {
      const words = heard[0]?.transcript.trim();
      if (words) onWords(words, heard.isFinal);
    }
  };
  recogniser.onerror = ({ error }) => {
    if (!passing.includes(error)) fail();
  };
  // It stops by itself after a silence.
  recogniser.onend = () => {
    if (over) return;
    tries += 1;
    again = setTimeout(start, AGAIN * Math.min(tries, TRIES) ** 2);
  };
  start();
  return stop;
}
