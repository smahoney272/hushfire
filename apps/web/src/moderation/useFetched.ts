import { useCallback, useEffect, useState } from "react";
import type { Answer } from "./api";
import type { ModerationRefused } from "./generated/protocol";

/** Something asked of the server when a screen opens. */
export interface Fetched<T> {
  /** What it answered, once it has. */
  value: T | undefined;
  /** Why it couldn't. */
  problem: ModerationRefused | undefined;
  /** Shows a newer answer, such as what changing it returned. */
  put: (value: T) => void;
  /** Asks again. */
  reload: () => Promise<void>;
}

/** Asks with `ask`, which must stay the same between renders, and keeps the answer. */
export function useFetched<T>(ask: () => Promise<Answer<T>>): Fetched<T> {
  const [value, put] = useState<T>();
  const [problem, setProblem] = useState<ModerationRefused>();
  const take = useCallback((answer: Answer<T>) => {
    if (answer.ok) put(answer.value);
    setProblem(answer.ok ? undefined : answer.reason);
  }, []);
  const reload = useCallback(async () => take(await ask()), [ask, take]);
  useEffect(() => {
    let live = true;
    void ask().then((answer) => {
      if (live) take(answer);
    });
    return () => {
      live = false;
    };
  }, [ask, take]);
  return { value, problem, put, reload };
}
