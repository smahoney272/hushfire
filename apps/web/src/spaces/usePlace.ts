import { useCallback, useEffect, useRef, useState } from "react";
import type { Answer } from "./api";
import type { Part, SpaceNews } from "./News";

/** Makes a change in a part of the page and shows the place as it is then. Returns whether it was made. */
export type Change = (
  at: Part,
  asked: () => Promise<Answer<unknown>>,
  said: string,
) => Promise<boolean>;

/** A space or a group as the server has it, and changing it. `fetchIt` has to stay the same. */
export function usePlace<T>(fetchIt: () => Promise<Answer<T>>) {
  const [view, setView] = useState<Answer<T>>();
  const [news, setNews] = useState<SpaceNews>();
  const busy = useRef(false);
  const load = useCallback(() => {
    void fetchIt().then(setView);
  }, [fetchIt]);
  useEffect(load, [load]);

  /** Asks for one thing at a time, and says why if it's refused. */
  const ask = async (at: Part, asked: () => Promise<Answer<unknown>>, then: () => unknown) => {
    if (busy.current) return false;
    busy.current = true;
    setNews(undefined);
    const answer = await asked();
    if (answer.ok) await then();
    else setNews({ at, problem: answer.reason });
    busy.current = false;
    return answer.ok;
  };
  const change: Change = (at, asked, said) =>
    ask(at, asked, async () => {
      setView(await fetchIt());
      setNews({ at, done: said });
    });
  return { view, news, load, change, ask };
}
