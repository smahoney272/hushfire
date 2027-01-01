import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

/** How loud someone has to be to be heard, from 0 to 1. */
const LOUD = 0.02;
/** Talking is seldom louder than this, so the meter is full there. */
const FULL = 0.3;
/** How often to look, in milliseconds. */
const EVERY = 100;

/** How loud a moment of sound is, from 0 to 1. */
export function loudness(samples: Float32Array): number {
  let sum = 0;
  for (const sample of samples) sum += sample * sample;
  return samples.length === 0 ? 0 : Math.sqrt(sum / samples.length);
}

/** Listens to a microphone until it's stopped. What it hears goes nowhere. */
async function listenTo(onLevel: (level: number) => void): Promise<() => void> {
  const microphone = await navigator.mediaDevices.getUserMedia({ audio: true });
  const sound = new AudioContext();
  const analyser = sound.createAnalyser();
  sound.createMediaStreamSource(microphone).connect(analyser);
  const samples = new Float32Array(analyser.fftSize);
  const timer = setInterval(() => {
    analyser.getFloatTimeDomainData(samples);
    onLevel(loudness(samples));
  }, EVERY);
  return () => {
    clearInterval(timer);
    for (const track of microphone.getTracks()) track.stop();
    void sound.close();
  };
}

/** Lets someone see that their microphone works before they join, with nobody listening. */
export function MicrophoneTest() {
  const { t } = useTranslation();
  const id = useId();
  const [at, setAt] = useState<"off" | "asking" | "on" | "refused">("off");
  const [level, setLevel] = useState(0);
  const [heard, setHeard] = useState(false);
  const stops = useRef<() => void>(undefined);
  // Which try it is, so one they gave up on is let go when it's answered.
  const time = useRef(0);
  const stop = () => {
    time.current += 1;
    stops.current?.();
    stops.current = undefined;
  };
  useEffect(() => stop, []);
  const start = async () => {
    const mine = ++time.current;
    setAt("asking");
    setHeard(false);
    setLevel(0);
    try {
      const listening = await listenTo((now) => {
        setLevel(now);
        if (now >= LOUD) setHeard(true);
      });
      if (time.current !== mine) {
        listening();
        return;
      }
      stops.current = listening;
      setAt("on");
    } catch {
      if (time.current === mine) setAt("refused");
    }
  };
  const on = at === "on" || at === "asking";
  return (
    <div>
      <div className="board__buttons">
        <Button
          onClick={() => {
            if (on) {
              stop();
              setAt("off");
            } else void start();
          }}
        >
          {t(on ? "voice.test.stop" : "voice.test.start")}
        </Button>
      </div>
      {at === "on" ? (
        <p>
          <label htmlFor={`${id}-level`}>{t("voice.test.level")}</label>{" "}
          <meter
            id={`${id}-level`}
            min={0}
            max={1}
            value={Math.min(1, level / FULL)}
            className="voice__level"
          />
        </p>
      ) : null}
      <div role="status">
        {at === "on" ? <p>{t(heard ? "voice.test.heard" : "voice.test.quiet")}</p> : null}
        {at === "refused" ? (
          <p className="board__problem">{t("voice.problem.microphone")}</p>
        ) : null}
      </div>
    </div>
  );
}
